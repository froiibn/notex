// Rust port of the line layout of Scintilla's EditView.cxx: measuring the characters of
// a line on one or several threads, wrapping it and describing it for platforms that lay
// out bidirectional text.
// Copyright 1998-2014 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::{EditView, ModelView, TabStops};
use crate::sci::character_type::{is_lower_case, is_space_or_tab, is_upper_case, signed};
use crate::sci::document::{Document, ForwardRange, CP_UTF8};
use crate::sci::edit_model::EditModel;
use crate::sci::geometry::{cpp_max, cpp_min, trunc_i32, XYPosition};
use crate::sci::position_cache::{
    byte, byte_slice, BreakFinder, BreakFor, IPositionCache, LineLayout, Representation, SharedLineLayout, SingleByteWidths, SpecialRepresentations,
    TextSegment, ValidLevel, XWidth, BYTE_VALUES, LENGTH_START_SUBDIVISION,
};
use crate::sci::scintilla_types::{flag_set, EdgeVisualStyle, RepresentationAppearance, Supports, TabDrawMode, WrapIndentMode, WrapVisualFlag};
use crate::sci::style::CaseForce;
use crate::sci::surface::{Surface, ThreadSafeMeasure};
use crate::sci::uni_conversion::utf8_draw_bytes;
use crate::sci::view_style::{ViewStyle, STYLE_CONTROL_CHAR};
use crate::sci::{Line, Position};

/// One more layout thread is used for each of these many bytes of a line.
pub const BYTES_PER_LAYOUT_THREAD: i32 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum SinglesState {
    #[default]
    Invalid,
    Valid,
    Impossible,
}

/// The widths of the control characters that are shown as their representation, so long
/// lines of them need no segments.
#[derive(Debug, Clone)]
pub(super) struct Singles {
    state: SinglesState,
    widths: SingleByteWidths,
}

impl Default for Singles {
    fn default() -> Self {
        Self { state: SinglesState::Invalid, widths: [0.0; BYTE_VALUES] }
    }
}

/// What a line layout reads from the model.
#[derive(Clone, Copy)]
pub struct LayoutSource<'a> {
    pdoc: &'a Document,
    reprs: &'a SpecialRepresentations,
}

// SAFETY: the document is not `Sync` because of its watchers, lexer and view states,
// which hold `Rc`s and pointers. Line layout, the only user of these private fields,
// reads just the text, styles, line starts and settings: plain data without interior
// mutability, which the borrow keeps unchanged.
unsafe impl Send for LayoutSource<'_> {}
// SAFETY: as above.
unsafe impl Sync for LayoutSource<'_> {}

impl<'a> LayoutSource<'a> {
    pub fn new(model: &'a EditModel) -> Self {
        Self { pdoc: model.pdoc(), reprs: &model.reprs }
    }

    pub fn line_length(&self, line: Line) -> Position {
        self.pdoc.line_length(line)
    }
}

/// How a layout measures text.
pub enum Measurer<'a> {
    /// With the surface itself, which may provide measuring for more threads.
    Surface(&'a mut dyn Surface),
    /// From one of several threads that each lay out lines (the original's
    /// `callerMultiThreaded`), so the line itself is measured on this thread.
    Shared(&'a dyn ThreadSafeMeasure),
}

impl Measurer<'_> {
    fn measure_widths(&mut self, cache: &dyn IPositionCache, vstyle: &ViewStyle, style_number: u32, unicode: bool, text: &[u8], positions: &mut [XYPosition]) {
        match self {
            Self::Surface(surface) => cache.measure_widths(*surface, vstyle, style_number, unicode, text, positions, false),
            Self::Shared(measure) => cache.measure_widths_shared(*measure, vstyle, style_number, unicode, text, positions),
        }
    }
}

/// The last position of a measured text, 0 for the empty text whose width the original
/// reads from before its buffer.
fn last_position(positions: &[XYPosition], length: usize) -> XWidth {
    length.checked_sub(1).and_then(|last| positions.get(last)).copied().unwrap_or(0.0) as XWidth
}

/// The width of a representation, whose text is UTF-8, including the blob around it.
fn representation_width(measurer: &mut Measurer<'_>, cache: &dyn IPositionCache, vstyle: &ViewStyle, repr: &Representation, positions: &mut [XYPosition]) -> XWidth {
    measurer.measure_widths(cache, vstyle, STYLE_CONTROL_CHAR as u32, true, &repr.string_rep, positions);
    let mut width = last_position(positions, repr.string_rep.len());
    if flag_set(repr.appearance.0, RepresentationAppearance::Blob.0) {
        width += vstyle.ctrl_char_padding as XWidth;
    }
    width
}

/// Return the document character with case transformed as indicated by `case_force`.
/// `ch_previous` is needed for camel casing. This only affects ASCII characters and is
/// provided for languages with case-insensitive ASCII keywords where the user wishes to
/// view keywords in a preferred case.
fn apply_case_force(case_force: CaseForce, ch_doc: u8, ch_previous: u8) -> u8 {
    const fn is_upper_or_lower_case(ch: u8) -> bool {
        is_upper_case(signed(ch)) || is_lower_case(signed(ch))
    }
    match case_force {
        CaseForce::Mixed => ch_doc,
        CaseForce::Lower => ch_doc.to_ascii_lowercase(),
        CaseForce::Upper => ch_doc.to_ascii_uppercase(),
        // Camel, and what an application sets that is none of these
        _ => {
            if is_upper_or_lower_case(ch_doc) && !is_upper_or_lower_case(ch_previous) {
                ch_doc.to_ascii_uppercase()
            } else {
                ch_doc.to_ascii_lowercase()
            }
        }
    }
}

/// The measurements of one line, done segment by segment by any number of threads.
struct SegmentLayout<'a> {
    cache: &'a dyn IPositionCache,
    vstyle: &'a ViewStyle,
    ll: &'a LineLayout,
    segments: &'a [TextSegment<'a>],
    next_index: AtomicUsize,
    text_unicode: bool,
}

impl SegmentLayout<'_> {
    /// Measures segments until none is left.
    fn run(&self, mut measurer: Measurer<'_>) {
        let mut positions_measured = [0.0; LENGTH_START_SUBDIVISION as usize];
        while let Some(ts) = self.segments.get(self.next_index.fetch_add(1, Ordering::AcqRel)) {
            self.layout_segment(ts, &mut measurer, &mut positions_measured);
        }
    }

    fn layout_segment(&self, ts: &TextSegment<'_>, measurer: &mut Measurer<'_>, positions_measured: &mut [XYPosition]) {
        let (ll, vstyle) = (self.ll, self.vstyle);
        let start = ts.start as Position;
        let style_segment = u32::from(byte(&ll.styles, start));
        let style = &vstyle.styles[style_segment as usize];
        // The first byte holds the width of the whole segment, the others nothing.
        let set_single_width = |width: XWidth| {
            for offset in 0..ts.length.max(1) {
                ll.set_value(ts.start + offset, if offset == 0 { width } else { 0.0 });
            }
        };
        if style.visible {
            if let Some(representation) = ts.representation {
                let mut width: XWidth = 0.0;
                // Tab is a special case of representation, taking a variable amount of space
                // which will be filled in later.
                if byte(&ll.chars, start) != b'\t' || vstyle.tab_draw_mode == TabDrawMode::ControlChar {
                    width = vstyle.control_char_width as XWidth;
                    if width <= 0.0 {
                        width = representation_width(measurer, self.cache, vstyle, representation, positions_measured);
                    }
                }
                set_single_width(width);
            } else if ts.length == 1 && byte(&ll.chars, start) == b' ' {
                // Over half the segments are single characters and of these about half are space characters.
                ll.set_value(ts.start, style.measurements.space_width as XWidth);
            } else {
                let text = byte_slice(&ll.chars, start, ts.length as Position);
                measurer.measure_widths(self.cache, vstyle, style_segment, self.text_unicode, text, positions_measured);
                let mut previous = 0.0;
                for (offset, &position) in (0..ts.length).zip(positions_measured.iter()) {
                    ll.set_value(ts.start + offset, (position - previous) as XWidth);
                    previous = position;
                }
            }
        } else {
            // The invisible representation is UTF-8.
            let text = style.invisible_representation_text();
            if !text.is_empty() {
                measurer.measure_widths(self.cache, vstyle, style_segment, true, text, positions_measured);
                set_single_width(last_position(positions_measured, text.len()));
            }
        }
    }
}

/// The part of the view that lays out lines. Threads that each lay out lines share one.
pub struct LineLayouter<'a> {
    tab_stops: TabStops<'a>,
    singles: &'a Mutex<Singles>,
    pos_cache: &'a dyn IPositionCache,
    max_layout_threads: u32,
}

impl LineLayouter<'_> {
    fn lock_singles(&self) -> MutexGuard<'_, Singles> {
        self.singles.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn calculate_singles(&self, source: LayoutSource<'_>, measurer: &mut Measurer<'_>, vstyle: &ViewStyle) {
        let mut singles = self.lock_singles();
        if singles.state != SinglesState::Invalid {
            return;
        }
        singles.widths.fill(0.0);

        // Check that there are no problems such as some invisible styles since that would be zero width.
        // May be more cases that invalidate the use of a simple lookup.
        if vstyle.styles.iter().any(|style| !style.visible) {
            singles.state = SinglesState::Impossible;
            return;
        }

        let mut rep_width = [0.0; Representation::MAX_LENGTH + 1];
        // Just the low control characters except tab for now but may want to include tab and del
        for ch in (0..b' ').filter(|&ch| ch != b'\t') {
            if let Some(repr) = source.reprs.get_representation(&[ch]) {
                singles.widths[usize::from(ch)] = representation_width(measurer, self.pos_cache, vstyle, repr, &mut rep_width);
            }
        }
        singles.state = SinglesState::Valid;
    }

    /// Fill in the `LineLayout` data for the given line.
    /// Copy the line and its styles from the document into local arrays.
    /// Also determine the x position at which each character starts.
    pub fn layout_line(&self, source: LayoutSource<'_>, mut measurer: Measurer<'_>, vstyle: &ViewStyle, ll: &mut LineLayout, width: i32) {
        let pdoc = source.pdoc;
        let line = ll.line_number();
        let pos_line_start = pdoc.line_start(line);
        let pos_line_end = cpp_min(pdoc.line_start(line + 1), pos_line_start + ll.max_line_length as Position);
        // Hard to cope when too narrow, so just assume there is space
        const MINIMUM_WIDTH: i32 = 20;
        let mut width = cpp_max(width, MINIMUM_WIDTH);

        if ll.validity == ValidLevel::CheckTextAndStyle {
            ll.validity = if is_layout_current(pdoc, vstyle, ll, pos_line_start, pos_line_end) {
                if ll.width_line != width { ValidLevel::Positions } else { ValidLevel::Lines }
            } else {
                ValidLevel::Invalid
            };
        }
        if ll.validity == ValidLevel::Invalid {
            self.measure_line(source, &mut measurer, vstyle, ll, pos_line_start, pos_line_end);
            ll.validity = ValidLevel::Positions;
        }
        if (ll.validity == ValidLevel::Positions) || (ll.width_line != width) {
            ll.width_line = width;
            if width == LineLayout::WRAP_WIDTH_INFINITE || f64::from(width) > ll.get_position(ll.num_chars_in_line as Position) {
                // Simple common case where line does not need wrapping.
                ll.lines = 1;
            } else {
                if flag_set(vstyle.wrap.visual_flags.0, WrapVisualFlag::End.0) {
                    width = width.wrapping_sub(trunc_i32(vstyle.ave_char_width)); // take into account the space for end wrap mark
                }
                ll.wrap_indent = wrap_indent(pdoc, vstyle, ll, width);
                ll.wrap_line(pdoc, pos_line_start, vstyle.wrap.state, f64::from(width));
            }
            ll.validity = ValidLevel::Lines;
        }
    }

    /// Copies the text and styles of the line and finds the position of each character.
    fn measure_line(&self, source: LayoutSource<'_>, measurer: &mut Measurer<'_>, vstyle: &ViewStyle, ll: &mut LineLayout, pos_line_start: Position, pos_line_end: Position) {
        let pdoc = source.pdoc;
        let line = ll.line_number();
        ll.width_line = LineLayout::WRAP_WIDTH_INFINITE;
        ll.lines = 1;
        if vstyle.edge_state == EdgeVisualStyle::Background {
            let mut edge_position = pdoc.find_column(line, vstyle.the_edge.column as Position);
            if edge_position >= pos_line_start {
                edge_position -= pos_line_start;
            }
            ll.edge_column = edge_position as i32;
        } else {
            ll.edge_column = -1;
        }

        // Fill base line layout
        let line_length = (pos_line_end - pos_line_start) as i32;
        let length = usize::try_from(line_length).unwrap_or(0);
        pdoc.get_char_range(&mut ll.chars[..length], pos_line_start);
        pdoc.get_style_range(&mut ll.styles[..length], pos_line_start);
        let num_chars_before_eol = (pdoc.line_end(line) - pos_line_start) as i32;
        let num_chars_in_line = if vstyle.view_eol { line_length } else { num_chars_before_eol };
        let style_byte_last = length.checked_sub(1).map_or(0, |last| ll.styles[last]);
        if vstyle.some_styles_force_case {
            let mut ch_previous = 0;
            for char_in_line in 0..length {
                let ch_doc = ll.chars[char_in_line];
                ll.chars[char_in_line] = apply_case_force(vstyle.styles[usize::from(ll.styles[char_in_line])].case_force, ch_doc, ch_previous);
                ch_previous = ch_doc;
            }
        }
        ll.x_highlight_guide = 0;
        // Extra element at the end of the line to hold end x position and act as
        // a terminator. Also triggers processing in the loops as this is a control character
        let last = usize::try_from(num_chars_in_line).unwrap_or(0).min(ll.chars.len() - 1);
        ll.chars[last] = 0;
        ll.styles[last] = style_byte_last; // For eolFilled

        // Layout the line, determining the position of each character,
        // with an extra element at the end for the end of the line.
        ll.clear_positions();

        const MIN_LENGTH_OPTIMIZE_SINGLE: i32 = 2000;
        if num_chars_in_line > MIN_LENGTH_OPTIMIZE_SINGLE {
            self.calculate_singles(source, measurer, vstyle);
        }

        self.measure_segments(source, measurer, vstyle, ll, num_chars_in_line, pos_line_start);

        ll.num_chars_in_line = num_chars_in_line;
        ll.num_chars_before_eol = num_chars_before_eol;

        // Accumulate absolute positions from relative positions within segments and expand tabs
        ll.calculate_positions(line, &self.tab_stops, vstyle);
    }

    fn measure_segments(&self, source: LayoutSource<'_>, measurer: &mut Measurer<'_>, vstyle: &ViewStyle, ll: &LineLayout, num_chars_in_line: i32, pos_line_start: Position) {
        let mut segments = Vec::new();
        let line_range = ForwardRange::new(0, num_chars_in_line as Position);
        let mut bf_layout = BreakFinder::new(ll, None, line_range, pos_line_start, 0.0, BreakFor::Text, source.pdoc, source.reprs, vstyle);
        let singles = {
            let singles = self.lock_singles();
            (singles.state == SinglesState::Valid).then(|| singles.widths)
        };
        while bf_layout.more() {
            if !singles.as_ref().is_some_and(|widths| bf_layout.set_next_single_byte_width(widths)) {
                segments.push(bf_layout.next());
            }
        }
        if segments.is_empty() {
            return;
        }

        let layout = SegmentLayout {
            cache: self.pos_cache,
            vstyle,
            ll,
            segments: &segments,
            next_index: AtomicUsize::new(0),
            text_unicode: CP_UTF8 == source.pdoc.dbcs_code_page,
        };
        match measurer {
            Measurer::Shared(measure) => layout.run(Measurer::Shared(*measure)),
            Measurer::Surface(surface) => {
                let threads = layout_threads(segments.len(), num_chars_in_line, self.max_layout_threads);
                let thread_safe = surface.supports_feature(Supports::ThreadSafeMeasureWidths) != 0;
                match surface.thread_safe_measure() {
                    // If only 1 thread needed then use the main thread, else spin up multiple
                    Some(measure) if threads > 1 && thread_safe => run_threads(threads, &|| layout.run(Measurer::Shared(measure))),
                    _ => layout.run(Measurer::Surface(*surface)),
                }
            }
        }
    }
}

/// The number of threads that measure a line where the platform can measure on several.
fn layout_threads(segments: usize, num_chars_in_line: i32, max_layout_threads: u32) -> usize {
    let threads_for_length = cpp_max(1, num_chars_in_line / BYTES_PER_LAYOUT_THREAD) as usize;
    segments.min(threads_for_length).min(max_layout_threads as usize)
}

/// `RunThreads`: run a function over multiple threads, which have all finished when it
/// returns. Where the system has no more threads this thread does the work.
fn run_threads(threads: usize, function: &(dyn Fn() + Sync)) {
    std::thread::scope(|scope| {
        for _ in 0..threads {
            if std::thread::Builder::new().spawn_scoped(scope, function).is_err() {
                function();
            }
        }
    });
}

/// Whether a layout whose styles may have changed still shows the same characters and
/// styles as the document.
fn is_layout_current(pdoc: &Document, vstyle: &ViewStyle, ll: &LineLayout, pos_line_start: Position, pos_line_end: Position) -> bool {
    let line_length = if vstyle.view_eol { pos_line_end } else { pdoc.line_end(ll.line_number()) } - pos_line_start;
    if line_length != ll.num_chars_in_line as Position {
        return false;
    }
    let mut ch_previous = 0;
    for num_chars_in_line in 0..line_length {
        let char_in_doc = num_chars_in_line + pos_line_start;
        let ch_doc = pdoc.char_at(char_in_doc);
        let style_byte = pdoc.style_at(char_in_doc);
        if byte(&ll.styles, num_chars_in_line) != style_byte
            || byte(&ll.chars, num_chars_in_line) != apply_case_force(vstyle.styles[usize::from(style_byte)].case_force, ch_doc, ch_previous)
        {
            return false;
        }
        ch_previous = ch_doc;
    }
    let style_byte_last = if pos_line_end > pos_line_start { pdoc.style_at(pos_line_end - 1) } else { 0 };
    byte(&ll.styles, line_length) == style_byte_last // For eolFilled
}

/// The indentation of the sub lines after the first.
fn wrap_indent(pdoc: &Document, vstyle: &ViewStyle, ll: &LineLayout, width: i32) -> XYPosition {
    // This will be added to initial indent of line
    let wrap_add_indent = match vstyle.wrap.indent_mode {
        WrapIndentMode::Fixed => f64::from(vstyle.wrap.visual_start_indent) * vstyle.ave_char_width,
        WrapIndentMode::Indent => f64::from(pdoc.indent_size()) * vstyle.space_width,
        WrapIndentMode::DeepIndent => f64::from(pdoc.indent_size().wrapping_mul(2)) * vstyle.space_width,
        // No additional indent for WrapIndentMode::Same
        _ => 0.0,
    };
    let mut wrap_indent = wrap_add_indent;
    if vstyle.wrap.indent_mode != WrapIndentMode::Fixed
        && let Some(i) = (0..ll.num_chars_in_line as Position).find(|&i| !is_space_or_tab(signed(byte(&ll.chars, i))))
    {
        wrap_indent += ll.get_position(i); // Add line indent
    }
    // Check for text width minimum
    if wrap_indent > f64::from(width.wrapping_sub(trunc_i32(vstyle.ave_char_width).wrapping_mul(15))) {
        wrap_indent = wrap_add_indent;
    }
    // Check for wrapIndent minimum
    if flag_set(vstyle.wrap.visual_flags.0, WrapVisualFlag::Start.0) && (wrap_indent < vstyle.ave_char_width) {
        wrap_indent = vstyle.ave_char_width; // Indent to show start visual
    }
    wrap_indent
}

/// Fill the `LineLayout` bidirectional data fields according to each char style.
pub(super) fn update_bidi_data(model: &EditModel, vstyle: &ViewStyle, ll: &mut LineLayout) {
    if !(model.bidirectional_enabled() && ll.num_chars_in_line >= 0) {
        ll.bidi_data = None;
        return;
    }
    ll.ensure_bidi_data();
    let Some(mut bidi_data) = ll.bidi_data.take() else {
        return;
    };
    let num_chars = ll.num_chars_in_line as usize;
    for (font, &style) in bidi_data.styles_fonts.iter_mut().zip(&ll.styles[..num_chars]) {
        *font = vstyle.styles[usize::from(style)].font.clone();
    }
    bidi_data.styles_fonts[num_chars] = None;

    let mut chars_in_line = 0;
    while chars_in_line < num_chars {
        let rest = &ll.chars[chars_in_line..num_chars];
        let char_width = utf8_draw_bytes(rest).clamp(1, rest.len());
        let repr = model.reprs.representation_from_character(&rest[..char_width]);
        bidi_data.width_reprs[chars_in_line..chars_in_line + char_width].fill(0.0);
        if repr.is_some() && (rest[0] != b'\t' || vstyle.tab_draw_mode == TabDrawMode::ControlChar) {
            bidi_data.width_reprs[chars_in_line] = ll.get_width((chars_in_line + char_width) as Position, chars_in_line as Position);
        }
        chars_in_line += char_width;
    }
    bidi_data.width_reprs[num_chars] = 0.0;
    ll.bidi_data = Some(bidi_data);
}

/// Locks a layout for use. The cache locks its entries when it looks for a line, so do
/// not keep the guard while another line is retrieved.
pub(super) fn lock(ll: &SharedLineLayout) -> MutexGuard<'_, LineLayout> {
    ll.lock().unwrap_or_else(PoisonError::into_inner)
}

impl EditView {
    pub fn invalidate_singles(&mut self) {
        self.singles.get_mut().unwrap_or_else(PoisonError::into_inner).state = SinglesState::Invalid;
    }

    /// `CalculateSingles`.
    pub fn calculate_singles(&self, model: &EditModel, surface: &mut dyn Surface, vstyle: &ViewStyle) {
        self.line_layouter().calculate_singles(LayoutSource::new(model), &mut Measurer::Surface(surface), vstyle);
    }

    pub fn retrieve_line_layout(&mut self, line_number: Line, model: &ModelView<'_>) -> SharedLineLayout {
        let pdoc = model.pdoc();
        let pos_line_start = pdoc.line_start(line_number);
        let pos_line_end = pdoc.line_start(line_number + 1);
        let line_caret = pdoc.sci_line_from_position(model.sel.main_caret());
        self.llc.retrieve(line_number, line_caret, (pos_line_end - pos_line_start) as i32, pdoc.get_style_clock(), model.viewport.lines_on_screen() + 1, pdoc.lines_total())
    }

    /// The part of the view that threads laying out lines share.
    pub fn line_layouter(&self) -> LineLayouter<'_> {
        LineLayouter { tab_stops: self.tab_stops(), singles: &self.singles, pos_cache: &*self.pos_cache, max_layout_threads: self.max_layout_threads }
    }

    /// Fill in the `LineLayout` data for the given line, on this thread or, for a long
    /// line, on several.
    pub fn layout_line(&self, model: &EditModel, surface: &mut dyn Surface, vstyle: &ViewStyle, ll: &mut LineLayout, width: i32) {
        self.line_layouter().layout_line(LayoutSource::new(model), Measurer::Surface(surface), vstyle, ll, width);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn threads_follow_the_length_of_the_line() {
        // One thread for each 1000 bytes, at least one.
        assert_eq!(layout_threads(50, 999, 16), 1);
        assert_eq!(layout_threads(50, 1999, 16), 1);
        assert_eq!(layout_threads(50, 2000, 16), 2);
        assert_eq!(layout_threads(50, 100_000, 16), 16);
        // Never more than segments or the limit of the view.
        assert_eq!(layout_threads(3, 100_000, 16), 3);
        assert_eq!(layout_threads(50, 100_000, 1), 1);
    }

    #[test]
    fn case_is_forced_for_ascii_letters_only() {
        let forced = |case_force, text: &[u8]| {
            let mut previous = 0;
            text.iter()
                .map(|&ch| {
                    let result = apply_case_force(case_force, ch, previous);
                    previous = ch;
                    result
                })
                .collect::<Vec<u8>>()
        };
        assert_eq!(forced(CaseForce::Mixed, b"eNd If\xe9"), b"eNd If\xe9");
        assert_eq!(forced(CaseForce::Upper, b"eNd If\xe9"), b"END IF\xe9");
        assert_eq!(forced(CaseForce::Lower, b"eNd If\xe9"), b"end if\xe9");
        assert_eq!(forced(CaseForce::Camel, b"eND iF_gO\xe9a"), b"End If_Go\xe9A");
    }
}
