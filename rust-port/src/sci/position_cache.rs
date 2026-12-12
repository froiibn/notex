// Rust port of Scintilla's PositionCache.h and PositionCache.cxx: classes for caching
// layout information (line layouts, screen lines, the layout cache, special character
// representations, the break finder and the text measurement cache).
// Copyright 1998-2009 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// Differences that follow from Rust:
// - The original writes a line layout's widths through a `const` pointer from several
//   threads at once (`SetValue`, `PositionsFor`). Each width here is an atomic cell,
//   read and written with relaxed ordering, so the same sharing is sound.
// - Layouts are shared as `Arc<Mutex<LineLayout>>` (`std::shared_ptr<LineLayout>`).
// - The break finder reads the selection through `BreakFinderSelection`, which the
//   view's selection implements; `SelectionSegment` intersection follows Selection.cxx.
// - Reads the original makes beyond its buffers (undefined behaviour) read 0 and such
//   writes are dropped; slices handed to the document stop at the end of the buffer.
// - The measurement cache always locks; `needs_locking` is kept for the original's
//   signature. Its hash follows the standard library the original would be built
//   with (`PositionCacheHash`): the slot an entry lands in is part of the observable
//   cache behaviour.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use super::character_type::{is_break_space, signed};
use super::dbcs::is_dbcs_valid_single_byte;
use super::document::{discard_last_combined_character, Document, EncodingFamily, ForwardRange, Range, CP_UTF8};
use super::geometry::{ColourRGBA, Interval, Point, XYPosition};
use super::scintilla_types::{flag_set, CaretStyle, LineCache, RepresentationAppearance, TabDrawMode, Wrap};
use super::surface::{Font, IScreenLine, Surface};
use super::uni_conversion::{utf8_draw_bytes, utf8_is_ascii};
use super::view_style::ViewStyle;
use super::{Line, Position, INVALID_POSITION};

/// A point in document space. Uses double for sufficient resolution in large
/// (>20,000,000 line) documents.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PointDocument {
    pub x: f64,
    pub y: f64,
}

impl PointDocument {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

impl From<Point> for PointDocument {
    fn from(pt: Point) -> Self {
        Self { x: pt.x, y: pt.y }
    }
}

/// There are two points for some positions and this enumeration can choose between
/// the end of the first line or subline and the start of the next line or subline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PointEnd(pub i32);

#[allow(non_upper_case_globals, reason = "the constants keep the original enumerator names")]
impl PointEnd {
    pub const start: Self = Self(0x0);
    pub const lineEnd: Self = Self(0x1);
    pub const subLineEnd: Self = Self(0x2);
    pub const endEither: Self = Self(0x3);
}

#[derive(Default, Clone)]
pub struct BidiData {
    pub styles_fonts: Vec<Option<Arc<dyn Font>>>,
    pub width_reprs: Vec<XYPosition>,
}

impl std::fmt::Debug for BidiData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BidiData").field("styles_fonts", &self.styles_fonts.len()).field("width_reprs", &self.width_reprs).finish()
    }
}

impl BidiData {
    pub fn resize(&mut self, max_line_length: usize) {
        self.styles_fonts.resize(max_line_length + 1, None);
        self.width_reprs.resize(max_line_length + 1, 0.0);
    }
}

/// `XWidth`.
pub type XWidth = f32;

/// One width or position of a line layout, shared between measuring threads.
#[derive(Debug, Default)]
pub struct XWidthCell(AtomicU32);

impl XWidthCell {
    pub fn get(&self) -> XWidth {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }

    pub fn set(&self, width: XWidth) {
        self.0.store(width.to_bits(), Ordering::Relaxed);
    }
}

/// A protocol for providing tab stops without exposing all of EditView.
pub trait TabStopProvider {
    fn next_tabstop_pos(&self, line: Line, x: XYPosition, tab_width: XYPosition) -> XYPosition;
}

/// `nextafterf`.
fn nextafterf(x: f32, y: f32) -> f32 {
    if x.is_nan() || y.is_nan() {
        return x + y;
    }
    if x == y {
        return y;
    }
    if x == 0.0 {
        let smallest = f32::from_bits(1);
        return if y > 0.0 { smallest } else { -smallest };
    }
    let bits = x.to_bits();
    let away_from_zero = (y > x) == (x > 0.0);
    f32::from_bits(if away_from_zero { bits + 1 } else { bits - 1 })
}

/// This struct has two phases with different meanings for the positions. During
/// measuring, it holds the width of each byte. Then each is converted into positions
/// offset from the expected value for its index assuming consistent character widths.
/// This allows using 32-bit values over huge lines without overflowing precision.
#[derive(Debug, Default)]
pub struct XPositions {
    positions: Box<[XWidthCell]>,
    character_width_mean: XYPosition,
}

impl XPositions {
    fn set_size(&mut self, size: usize) {
        self.positions = (0..size).map(|_| XWidthCell::default()).collect();
    }

    fn clear(&self, size: usize) {
        for cell in self.positions.iter().take(size) {
            cell.set(0.0);
        }
    }

    fn set_width_mean(&mut self, character_width_mean: XYPosition) {
        self.character_width_mean = character_width_mean;
    }

    fn get_value(&self, index: Position) -> XWidth {
        usize::try_from(index).ok().and_then(|index| self.positions.get(index)).map_or(0.0, XWidthCell::get)
    }

    fn set_position(&self, index: i32, position: XYPosition) {
        // When position is an integer, inaccuracy in the scaling then reverse scaling may produce
        // a value that is close to but just below the original integer.
        // Some text drawing APIs, like Win32 GDI will truncate which is a significant difference.
        // If this will occur, force the scaled value to the nearest float above.
        let expected = self.character_width_mean * f64::from(index);
        let scaled = (position - expected) as XWidth;
        let scaled_back = f64::from(scaled) + expected;
        let value = if (position > scaled_back) && (position.floor() > scaled_back.floor()) {
            // Nudge scaled larger
            nextafterf(scaled, scaled + 1.0)
        } else {
            scaled
        };
        self.set_value(index, value);
    }

    /// Not logically const but required for use by BreakFinder.
    pub fn set_value(&self, index: i32, width: XWidth) {
        if let Some(cell) = usize::try_from(index).ok().and_then(|index| self.positions.get(index)) {
            cell.set(width);
        }
    }

    /// The cells from `index` on (`PositionsFor`).
    pub fn positions_for(&self, index: i32) -> &[XWidthCell] {
        usize::try_from(index).ok().and_then(|index| self.positions.get(index..)).unwrap_or(&[])
    }

    pub fn get_position(&self, index: Position) -> XYPosition {
        f64::from(self.get_value(index)) + (self.character_width_mean * index as XYPosition)
    }

    pub fn get_width(&self, end: Position, start: Position) -> XYPosition {
        self.get_position(end) - self.get_position(start)
    }

    pub fn span(&self, start: i32, end: i32) -> Interval {
        Interval::new(self.get_position(start as Position), self.get_position(end as Position))
    }

    pub fn span_byte(&self, index: i32) -> Interval {
        self.span(index, index.wrapping_add(1))
    }
}

/// `LineLayout::ValidLevel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ValidLevel {
    Invalid,
    CheckTextAndStyle,
    Positions,
    Lines,
}

/// `LineLayout::Scope`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    VisibleOnly,
    IncludeEnd,
}

#[derive(Debug)]
pub struct LineLayout {
    pub xpositions: XPositions,
    line_starts: Option<Vec<i32>>,
    /// Drawing is only performed for `max_line_length` characters on each line.
    line_number: Line,
    pub max_line_length: i32,
    pub num_chars_in_line: i32,
    pub num_chars_before_eol: i32,
    pub validity: ValidLevel,
    pub x_highlight_guide: i32,
    pub highlight_column: bool,
    pub contains_caret: bool,
    pub brace_previous_styles: [u8; 2],
    pub edge_column: i32,
    pub chars: Vec<u8>,
    pub styles: Vec<u8>,

    pub bidi_data: Option<Box<BidiData>>,

    // Wrapped line support
    pub width_line: i32,
    pub lines: i32,
    /// In pixels
    pub wrap_indent: XYPosition,
}

impl std::ops::Deref for LineLayout {
    type Target = XPositions;
    fn deref(&self) -> &XPositions {
        &self.xpositions
    }
}

/// Reads a byte the way the original reads its unchecked buffers.
fn byte(buffer: &[u8], index: Position) -> u8 {
    usize::try_from(index).ok().and_then(|index| buffer.get(index)).copied().unwrap_or(0)
}

fn byte_slice(buffer: &[u8], start: Position, length: Position) -> &[u8] {
    let start = usize::try_from(start).unwrap_or(0).min(buffer.len());
    let length = usize::try_from(length).unwrap_or(0);
    &buffer[start..start.saturating_add(length).min(buffer.len())]
}

impl LineLayout {
    pub const WRAP_WIDTH_INFINITE: i32 = 0x7ffffff;

    pub fn new(line_number: Line, max_line_length: i32) -> Self {
        let mut ll = Self {
            xpositions: XPositions::default(),
            line_starts: None,
            line_number,
            max_line_length: -1,
            num_chars_in_line: 0,
            num_chars_before_eol: 0,
            validity: ValidLevel::Invalid,
            x_highlight_guide: 0,
            highlight_column: false,
            contains_caret: false,
            brace_previous_styles: [0; 2],
            edge_column: 0,
            chars: Vec::new(),
            styles: Vec::new(),
            bidi_data: None,
            width_line: Self::WRAP_WIDTH_INFINITE,
            lines: 1,
            wrap_indent: 0.0,
        };
        ll.resize(max_line_length);
        ll
    }

    pub fn resize(&mut self, max_line_length: i32) {
        if max_line_length > self.max_line_length {
            let line_allocation = max_line_length as usize + 1;
            self.chars = vec![0; line_allocation];
            self.styles = vec![0; line_allocation];
            // Extra position allocated as sometimes the Windows
            // GetTextExtentExPoint API writes an extra element.
            self.xpositions.set_size(line_allocation + 1);
            self.line_starts = None;
            self.bidi_data = None;
            self.max_line_length = max_line_length;
        }
    }

    pub fn re_set(&mut self, line_number: Line, max_line_length: Position) {
        self.line_number = line_number;
        self.resize(max_line_length as i32);
        self.lines = 0;
        self.invalidate(ValidLevel::Invalid);
    }

    pub fn ensure_bidi_data(&mut self) {
        if self.bidi_data.is_none() {
            let mut bidi_data = Box::<BidiData>::default();
            bidi_data.resize(usize::try_from(self.max_line_length).unwrap_or(0));
            self.bidi_data = Some(bidi_data);
        }
    }

    pub fn clear_positions(&self) {
        self.xpositions.clear(usize::try_from(self.max_line_length.wrapping_add(2)).unwrap_or(0));
    }

    pub fn invalidate(&mut self, validity: ValidLevel) {
        self.validity = self.validity.min(validity);
    }

    pub fn line_number(&self) -> Line {
        self.line_number
    }

    pub fn can_hold(&self, line_doc: Line, line_length: i32) -> bool {
        (self.line_number == line_doc) && (line_length <= self.max_line_length)
    }

    fn line_start_at(&self, line: i32) -> i32 {
        self.line_starts.as_ref().and_then(|starts| usize::try_from(line).ok().and_then(|line| starts.get(line))).copied().unwrap_or(0)
    }

    pub fn line_start(&self, line: i32) -> i32 {
        if line <= 0 {
            0
        } else if (line >= self.lines) || self.line_starts.is_none() {
            self.num_chars_in_line
        } else {
            self.line_start_at(line)
        }
    }

    pub fn line_length(&self, line: i32) -> i32 {
        if self.line_starts.is_none() {
            self.num_chars_in_line
        } else if line >= self.lines - 1 {
            self.num_chars_in_line.wrapping_sub(self.line_start_at(line))
        } else {
            self.line_start_at(line + 1).wrapping_sub(self.line_start_at(line))
        }
    }

    pub fn line_last_visible(&self, line: i32, scope: Scope) -> i32 {
        if line < 0 {
            0
        } else if (line >= self.lines - 1) || self.line_starts.is_none() {
            if scope == Scope::VisibleOnly { self.num_chars_before_eol } else { self.num_chars_in_line }
        } else {
            self.line_start_at(line + 1)
        }
    }

    pub fn sub_line_range(&self, sub_line: i32, scope: Scope) -> Range {
        Range::new(self.line_start(sub_line) as Position, self.line_last_visible(sub_line, scope) as Position)
    }

    pub fn in_line(&self, offset: i32, line: i32) -> bool {
        ((offset >= self.line_start(line)) && (offset < self.line_start(line.wrapping_add(1))))
            || ((offset == self.num_chars_in_line) && (line == (self.lines - 1)))
    }

    pub fn sub_line_from_position(&self, mut pos_in_line: i32, pe: PointEnd) -> i32 {
        if self.lines <= 1 || (pos_in_line >= self.num_chars_before_eol) {
            return self.lines - 1;
        }

        // Return subline not start of next for PointEnd::subLineEnd
        pos_in_line -= if flag_set(pe.0, PointEnd::subLineEnd.0) { 1 } else { 0 };
        let mut line = 1;
        while line < self.lines {
            if self.line_start_at(line) > pos_in_line {
                break;
            }
            line += 1;
        }

        line - 1
    }

    pub fn add_line_start(&mut self, start: Position) {
        self.lines += 1;
        let len_line_starts = self.line_starts.as_ref().map_or(0, Vec::len);
        if self.lines as usize >= len_line_starts {
            let new_max_lines = (self.lines as usize * 2) + 4;
            let mut new_line_starts = vec![0; new_max_lines];
            if let Some(old) = &self.line_starts {
                new_line_starts[..old.len()].copy_from_slice(old);
            }
            self.line_starts = Some(new_line_starts);
        }
        if let Some(starts) = &mut self.line_starts {
            starts[self.lines as usize] = start as i32;
        }
    }

    fn set_style(&mut self, offset: Position, style: u8) {
        if let Some(slot) = usize::try_from(offset).ok().and_then(|offset| self.styles.get_mut(offset)) {
            *slot = style;
        }
    }

    pub fn set_braces_highlight(&mut self, range_line: ForwardRange, braces: [Position; 2], braces_match_style: u8, x_highlight: i32, ignore_style: bool) {
        if !ignore_style && range_line.contains_character(braces[0]) {
            let brace_offset = braces[0] - range_line.first();
            self.brace_previous_styles[0] = byte(&self.styles, brace_offset);
            self.set_style(brace_offset, braces_match_style);
        }
        if !ignore_style && range_line.contains_character(braces[1]) {
            let brace_offset = braces[1] - range_line.first();
            self.brace_previous_styles[1] = byte(&self.styles, brace_offset);
            self.set_style(brace_offset, braces_match_style);
        }
        if (braces[0] >= range_line.first() && braces[1] <= range_line.last()) || (braces[1] >= range_line.first() && braces[0] <= range_line.last()) {
            self.x_highlight_guide = x_highlight;
        }
    }

    pub fn restore_braces_highlight(&mut self, range_line: ForwardRange, braces: [Position; 2], ignore_style: bool) {
        if !ignore_style && range_line.contains_character(braces[0]) {
            let brace_offset = braces[0] - range_line.first();
            self.set_style(brace_offset, self.brace_previous_styles[0]);
        }
        if !ignore_style && range_line.contains_character(braces[1]) {
            let brace_offset = braces[1] - range_line.first();
            self.set_style(brace_offset, self.brace_previous_styles[1]);
        }
        self.x_highlight_guide = 0;
    }

    pub fn find_before(&self, x: XYPosition, range: Range) -> i32 {
        let mut lower = range.start;
        let mut upper = range.end;
        loop {
            // Round high
            let middle = (upper + lower + 1) / 2;
            let pos_middle = self.get_position(middle);
            if x < pos_middle {
                upper = middle - 1;
            } else {
                lower = middle;
            }
            if lower >= upper {
                break;
            }
        }
        lower as i32
    }

    pub fn find_position_from_x(&self, x: XYPosition, range: Range, char_position: bool) -> i32 {
        let mut pos = self.find_before(x, range);
        while (pos as Position) < range.end {
            if char_position {
                if x < self.get_position(pos as Position + 1) {
                    return pos;
                }
            } else if x < ((self.get_position(pos as Position) + self.get_position(pos as Position + 1)) / 2.0) {
                return pos;
            }
            pos += 1;
        }
        range.end as i32
    }

    pub fn point_from_position(&self, pos_in_line: i32, line_height: i32, pe: PointEnd) -> Point {
        let mut pt = Point::default();
        for sub_line in 0..self.lines {
            let range_sub_line = self.sub_line_range(sub_line, Scope::VisibleOnly);
            if pos_in_line as Position >= range_sub_line.start {
                pt.y = f64::from(sub_line.wrapping_mul(line_height));
                if pos_in_line as Position <= range_sub_line.end {
                    pt.x = self.get_width(pos_in_line as Position, range_sub_line.start);
                    if range_sub_line.start != 0 {
                        // Wrapped lines may be indented
                        pt.x += self.wrap_indent;
                    }
                    if flag_set(pe.0, PointEnd::subLineEnd.0) {
                        // Return end of first subline not start of next
                        break;
                    }
                } else if flag_set(pe.0, PointEnd::lineEnd.0) && (sub_line == (self.lines - 1)) {
                    pt.x = self.get_width(self.num_chars_in_line as Position, range_sub_line.start);
                    if range_sub_line.start != 0 {
                        // Wrapped lines may be indented
                        pt.x += self.wrap_indent;
                    }
                }
            } else {
                break;
            }
        }
        pt
    }

    /// For positions inside line return value from positions.
    /// For positions after line return last position + 1.0.
    pub fn x_in_line(&self, index: Position) -> XYPosition {
        if index <= self.num_chars_in_line as Position {
            return self.get_position(index);
        }
        self.get_position(self.num_chars_in_line as Position) + 1.0
    }

    pub fn end_line_style(&self) -> i32 {
        i32::from(byte(&self.styles, (self.num_chars_before_eol - 1).max(0) as Position))
    }

    pub fn last_style(&self) -> i32 {
        i32::from(byte(&self.styles, self.num_chars_in_line as Position))
    }

    pub fn wrap_line(&mut self, pdoc: &Document, pos_line_start: Position, wrap_state: Wrap, wrap_width: XYPosition) {
        // Document wants document positions but simpler to work in line positions
        // so take care of adding and subtracting line start in a closure.
        let character_boundary = |i: Position, move_dir: i32| -> Position { pdoc.next_position(i + pos_line_start, move_dir) - pos_line_start };
        self.lines = 0;
        // Calculate line start positions based upon width.
        let mut last_line_start: Position = 0;
        let mut start_offset = wrap_width;
        let mut p: Position = 0;
        let num_chars_in_line = self.num_chars_in_line as Position;
        while p < num_chars_in_line {
            while p < num_chars_in_line && self.get_position(p + 1) < start_offset {
                p += 1;
            }
            if p < num_chars_in_line {
                // backtrack to find lastGoodBreak
                let mut last_good_break = p;
                // Try moving to start of last character
                if p > 0 {
                    last_good_break = pdoc.move_position_outside_char(p + pos_line_start, -1, true) - pos_line_start;
                }
                let mut found_break = false;
                if wrap_state != Wrap::Char {
                    let mut pos = last_good_break;
                    while pos > last_line_start {
                        // style boundary and space
                        if wrap_state != Wrap::WhiteSpace && (byte(&self.styles, pos - 1) != byte(&self.styles, pos)) {
                            break;
                        }
                        if is_break_space(signed(byte(&self.chars, pos - 1))) && !is_break_space(signed(byte(&self.chars, pos))) {
                            break;
                        }
                        pos = character_boundary(pos, -1);
                    }
                    if pos > last_line_start {
                        last_good_break = pos;
                        found_break = true;
                    }
                }
                if !found_break {
                    if CP_UTF8 == pdoc.dbcs_code_page {
                        // Go back before a base character, commonly a letter as modifiers are after the letter they modify
                        let after_wrap = character_boundary(last_good_break, 1);
                        let mut sv_without_last = byte_slice(&self.chars, last_line_start, after_wrap - last_line_start);
                        if discard_last_combined_character(&mut sv_without_last) && !sv_without_last.is_empty() {
                            last_good_break = last_line_start + sv_without_last.len() as Position;
                        }
                    }
                    if last_good_break == last_line_start {
                        // Ensure at least one character on line.
                        last_good_break = character_boundary(last_good_break, 1);
                    }
                }
                self.add_line_start(last_good_break);
                last_line_start = last_good_break;
                start_offset = self.get_position(last_line_start);
                // take into account the space for start wrap mark and indent
                start_offset += wrap_width - self.wrap_indent;
                p = last_line_start + 1;
            }
        }
        self.lines += 1;
    }

    pub fn calculate_positions(&mut self, line: Line, tsp: &dyn TabStopProvider, vstyle: &ViewStyle) {
        let mut width_accurate: XYPosition = 0.0;
        // Calculate accurate width of whole line
        for i in 0..self.num_chars_in_line {
            let width_char = self.get_value(i as Position);
            width_accurate += f64::from(width_char);
            if byte(&self.chars, i as Position) == b'\t' && vstyle.tab_draw_mode != TabDrawMode::ControlChar {
                width_accurate = tsp.next_tabstop_pos(line, width_accurate, vstyle.tab_width);
            }
        }
        let count = if self.num_chars_in_line != 0 { self.num_chars_in_line } else { 1 };
        self.xpositions.set_width_mean(width_accurate / f64::from(count));

        // Accumulate absolute positions from widths and expand tabs
        let mut x_position: XYPosition = 0.0;
        for i in 0..self.num_chars_in_line {
            let width_char = self.get_value(i as Position);
            self.set_position(i, x_position);
            x_position += f64::from(width_char);
            if byte(&self.chars, i as Position) == b'\t' && vstyle.tab_draw_mode != TabDrawMode::ControlChar {
                x_position = tsp.next_tabstop_pos(line, x_position, vstyle.tab_width);
            }
        }
        self.set_position(self.num_chars_in_line, x_position);

        let last = self.num_chars_before_eol as Position - 1;
        let last_seg_italics = (self.num_chars_before_eol > 0)
            && (byte(&self.chars, last) != b' ')
            && vstyle.styles.get(usize::from(byte(&self.styles, last))).is_some_and(|style| style.spec.italic);

        // Small hack to make lines that end with italics not cut off the edge of the last character
        if last_seg_italics {
            self.set_position(self.num_chars_in_line, x_position + f64::from(vstyle.last_seg_italics_offset));
        }
    }
}

/// The part of a line layout shown on one screen line, for platforms that lay out
/// bidirectional text.
pub struct ScreenLine<'a> {
    pub ll: &'a LineLayout,
    pub start: usize,
    pub len: usize,
    pub width: XYPosition,
    pub height: XYPosition,
    pub ctrl_char_padding: i32,
    pub tab_width: XYPosition,
    pub tab_width_minimum_pixels: i32,
}

impl<'a> ScreenLine<'a> {
    pub fn new(ll: &'a LineLayout, sub_line: i32, vs: &ViewStyle, width: XYPosition, tab_width_minimum_pixels: i32) -> Self {
        Self {
            ll,
            start: ll.line_start(sub_line) as usize,
            len: ll.line_length(sub_line) as usize,
            width,
            height: f64::from(vs.line_height as f32),
            ctrl_char_padding: vs.ctrl_char_padding,
            tab_width: vs.tab_width,
            tab_width_minimum_pixels,
        }
    }
}

impl IScreenLine for ScreenLine<'_> {
    fn text(&self) -> &[u8] {
        let start = self.start.min(self.ll.chars.len());
        &self.ll.chars[start..self.start.saturating_add(self.len).min(self.ll.chars.len())]
    }

    fn length(&self) -> usize {
        self.len
    }

    fn representation_count(&self) -> usize {
        self.ll.bidi_data.as_ref().map_or(0, |bidi| bidi.width_reprs.iter().skip(self.start).take(self.len).filter(|&&w| w > 0.0).count())
    }

    fn width(&self) -> XYPosition {
        self.width
    }

    fn height(&self) -> XYPosition {
        self.height
    }

    fn tab_width(&self) -> XYPosition {
        self.tab_width
    }

    fn tab_width_minimum_pixels(&self) -> XYPosition {
        f64::from(self.tab_width_minimum_pixels)
    }

    fn font_of_position(&self, position: usize) -> Option<&dyn Font> {
        self.ll.bidi_data.as_ref().and_then(|bidi| bidi.styles_fonts.get(self.start + position)).and_then(|font| font.as_deref())
    }

    fn representation_width(&self, position: usize) -> XYPosition {
        self.ll.bidi_data.as_ref().and_then(|bidi| bidi.width_reprs.get(self.start + position)).copied().unwrap_or(0.0)
    }

    fn tab_position_after(&self, x_position: XYPosition) -> XYPosition {
        (((x_position + self.tab_width_minimum_pixels()) / self.tab_width()).floor() + 1.0) * self.tab_width()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignificantLines {
    pub line_caret: Line,
    pub line_top: Line,
    pub lines_on_screen: Line,
    pub level: LineCache,
}

impl SignificantLines {
    pub fn line_may_cache(&self, line: Line) -> bool {
        match self.level {
            LineCache::None => false,
            LineCache::Caret => line == self.line_caret,
            LineCache::Page => {
                ((line - self.line_caret).abs() < self.lines_on_screen) || ((line >= self.line_top) && (line <= (self.line_top + self.lines_on_screen)))
            }
            _ => true,
        }
    }
}

/// `std::shared_ptr<LineLayout>`.
pub type SharedLineLayout = Arc<Mutex<LineLayout>>;

fn lock(ll: &SharedLineLayout) -> std::sync::MutexGuard<'_, LineLayout> {
    ll.lock().unwrap_or_else(PoisonError::into_inner)
}

const fn align_up(value: usize, alignment: usize) -> usize {
    ((value.wrapping_sub(1) / alignment) + 1).wrapping_mul(alignment)
}

const ALIGNMENT_LLC: usize = 20;

#[derive(Debug)]
pub struct LineLayoutCache {
    level: LineCache,
    cache: Vec<Option<SharedLineLayout>>,
    max_validity: ValidLevel,
    style_clock: i32,
}

impl Default for LineLayoutCache {
    fn default() -> Self {
        Self::new()
    }
}

impl LineLayoutCache {
    pub fn new() -> Self {
        Self { level: LineCache::None, cache: Vec::new(), max_validity: ValidLevel::Invalid, style_clock: -1 }
    }

    fn entry_for_line(&self, line: Line) -> usize {
        match self.level {
            LineCache::None | LineCache::Caret => 0,
            LineCache::Page => 1 + ((line as usize) % (self.cache.len().wrapping_sub(1))),
            LineCache::Document => line as usize,
            _ => 0,
        }
    }

    fn line_of(entry: &Option<SharedLineLayout>) -> Option<Line> {
        entry.as_ref().map(|ll| lock(ll).line_number())
    }

    fn allocate_for_level(&mut self, lines_on_screen: Line, lines_in_doc: Line) {
        let mut length_for_level = 0;
        if self.level == LineCache::Caret {
            length_for_level = 1;
        } else if self.level == LineCache::Page {
            length_for_level = align_up((lines_on_screen + 1) as usize, ALIGNMENT_LLC);
        } else if self.level == LineCache::Document {
            length_for_level = align_up(lines_in_doc as usize, ALIGNMENT_LLC);
        }

        if length_for_level != self.cache.len() {
            self.max_validity = ValidLevel::Lines;
            self.cache.resize(length_for_level, None);
            // Cache::none -> no entries
            // Cache::caret -> 1 entry can take any line
            // Cache::document -> entry per line so each line in correct entry after resize
            if self.level == LineCache::Page {
                // Cache::page -> locates lines in particular entries which may be incorrect after
                // a resize so move them to correct entries.
                let mut i = 1;
                while i < self.cache.len() {
                    let mut increment = 1;
                    if let Some(line) = Self::line_of(&self.cache[i]) {
                        let pos_for_line = self.entry_for_line(line);
                        if pos_for_line != i {
                            if let Some(line_there) = Self::line_of(&self.cache[pos_for_line]) {
                                if self.entry_for_line(line_there) == pos_for_line {
                                    // [posForLine] already holds line that is in correct place
                                    // This line has nowhere to go so reset it.
                                    self.cache[i] = None;
                                } else {
                                    self.cache.swap(i, pos_for_line);
                                    increment = 0;
                                    // Don't increment as newly swapped in value may have to move
                                }
                            } else {
                                self.cache[pos_for_line] = self.cache[i].take();
                            }
                        }
                    }
                    i += increment;
                }
            }
        }
    }

    pub fn deallocate(&mut self) {
        self.max_validity = ValidLevel::Invalid;
        self.cache.clear();
    }

    pub fn invalidate(&mut self, validity: ValidLevel) {
        if self.max_validity > validity {
            self.max_validity = validity;
            for ll in self.cache.iter().flatten() {
                lock(ll).invalidate(validity);
            }
        }
    }

    pub fn set_level(&mut self, level: LineCache) {
        if self.level != level {
            self.level = level;
            self.max_validity = ValidLevel::Invalid;
            self.cache.clear();
        }
    }

    pub fn get_level(&self) -> LineCache {
        self.level
    }

    /// The entries, for inspection.
    pub fn entries(&self) -> &[Option<SharedLineLayout>] {
        &self.cache
    }

    pub fn retrieve(&mut self, line_number: Line, line_caret: Line, max_chars: i32, style_clock: i32, lines_on_screen: Line, lines_in_doc: Line) -> SharedLineLayout {
        self.allocate_for_level(lines_on_screen, lines_in_doc);
        if self.style_clock != style_clock {
            self.invalidate(ValidLevel::CheckTextAndStyle);
            self.style_clock = style_clock;
        }
        self.max_validity = ValidLevel::Lines;
        let mut pos = 0;
        if self.level == LineCache::Page {
            // If first entry is this line then just reuse it.
            if Self::line_of(&self.cache[0]) != Some(line_number) {
                let pos_for_line = self.entry_for_line(line_number);
                if line_number == line_caret {
                    // Use position 0 for caret line.
                    if let Some(line0) = Self::line_of(&self.cache[0]) {
                        // Another line is currently in [0] so move it out to its normal position.
                        // Since it was recently the caret line its likely to be needed soon.
                        let pos_new_for_entry0 = self.entry_for_line(line0);
                        if pos_for_line == pos_new_for_entry0 {
                            self.cache.swap(0, pos_new_for_entry0);
                        } else {
                            self.cache[pos_new_for_entry0] = self.cache[0].take();
                        }
                    }
                    if Self::line_of(&self.cache[pos_for_line]) == Some(line_number) {
                        // Caret line is currently somewhere else so move it to [0].
                        self.cache[0] = self.cache[pos_for_line].take();
                    }
                } else {
                    pos = pos_for_line;
                }
            }
        } else if self.level == LineCache::Document {
            pos = line_number as usize;
        }

        if pos < self.cache.len() {
            let reuse = self.cache[pos].as_ref().is_some_and(|ll| lock(ll).can_hold(line_number, max_chars));
            if !reuse {
                self.cache[pos] = Some(Arc::new(Mutex::new(LineLayout::new(line_number, max_chars))));
            }
            if let Some(ll) = &self.cache[pos] {
                return ll.clone();
            }
        }

        // Only reach here for level == Cache::none
        Arc::new(Mutex::new(LineLayout::new(line_number, max_chars)))
    }
}

/// How a character is shown instead of its glyph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Representation {
    pub string_rep: Vec<u8>,
    pub appearance: RepresentationAppearance,
    pub colour: ColourRGBA,
}

impl Default for Representation {
    fn default() -> Self {
        Self::new(b"", RepresentationAppearance::Blob)
    }
}

impl Representation {
    pub const MAX_LENGTH: usize = 200;

    pub fn new(value: &[u8], appearance: RepresentationAppearance) -> Self {
        Self { string_rep: value.to_vec(), appearance, colour: ColourRGBA::default() }
    }
}

pub const BYTE_VALUES: usize = 0x100;

pub type MapRepresentation = BTreeMap<u32, Representation>;

/// Simply pack the (maximum 4) character bytes into an int.
fn key_from_string(char_bytes: &[u8]) -> u32 {
    const BYTE_MULTIPLIER: u32 = 0x100;
    let mut k: u32 = 0;
    for &uc in char_bytes {
        k = k.wrapping_mul(BYTE_MULTIPLIER).wrapping_add(u32::from(uc));
    }
    k
}

const REPRESENTATION_KEY_CR_LF: u32 = 0x0D0A;

const REPS_C0: [&str; 32] = [
    "NUL", "SOH", "STX", "ETX", "EOT", "ENQ", "ACK", "BEL", "BS", "HT", "LF", "VT", "FF", "CR", "SO", "SI", "DLE", "DC1", "DC2", "DC3", "DC4", "NAK", "SYN",
    "ETB", "CAN", "EM", "SUB", "ESC", "FS", "GS", "RS", "US",
];

const REPS_C1: [&str; 32] = [
    "PAD", "HOP", "BPH", "NBH", "IND", "NEL", "SSA", "ESA", "HTS", "HTJ", "VTS", "PLD", "PLU", "RI", "SS2", "SS3", "DCS", "PU1", "PU2", "STS", "CCH", "MW",
    "SPA", "EPA", "SOS", "SGCI", "SCI", "CSI", "ST", "OSC", "PM", "APC",
];

/// `ControlCharacterString`.
pub fn control_character_string(ch: u8) -> &'static str {
    REPS_C0.get(usize::from(ch)).copied().unwrap_or("BAD")
}

/// `Hexits`: "x" followed by the two upper case hexadecimal digits of `ch`.
pub fn hexits(ch: i32) -> [u8; 3] {
    const HEX_DIVISOR: i32 = 0x10;
    const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
    [b'x', DIGITS[(ch / HEX_DIVISOR) as usize & 0xF], DIGITS[(ch % HEX_DIVISOR) as usize & 0xF]]
}

#[derive(Debug, Clone)]
pub struct SpecialRepresentations {
    map_reprs: MapRepresentation,
    start_byte_has_reprs: [u16; BYTE_VALUES],
    max_key: u32,
    crlf: bool,
}

impl Default for SpecialRepresentations {
    fn default() -> Self {
        Self { map_reprs: MapRepresentation::new(), start_byte_has_reprs: [0; BYTE_VALUES], max_key: 0, crlf: false }
    }
}

impl SpecialRepresentations {
    pub fn set_representation(&mut self, char_bytes: &[u8], value: &[u8]) {
        if (char_bytes.len() <= 4) && (value.len() <= Representation::MAX_LENGTH) {
            let key = key_from_string(char_bytes);
            let inserted = self.map_reprs.insert(key, Representation::new(value, RepresentationAppearance::Blob)).is_none();
            if inserted {
                // New entry so increment for first byte
                let uc_start = char_bytes.first().copied().unwrap_or(0);
                self.start_byte_has_reprs[usize::from(uc_start)] = self.start_byte_has_reprs[usize::from(uc_start)].wrapping_add(1);
                self.max_key = key.max(self.max_key);
                if key == REPRESENTATION_KEY_CR_LF {
                    self.crlf = true;
                }
            }
        }
    }

    pub fn set_representation_appearance(&mut self, char_bytes: &[u8], appearance: RepresentationAppearance) {
        if char_bytes.len() <= 4 {
            let key = key_from_string(char_bytes);
            // Not present so fail
            if let Some(repr) = self.map_reprs.get_mut(&key) {
                repr.appearance = appearance;
            }
        }
    }

    pub fn set_representation_colour(&mut self, char_bytes: &[u8], colour: ColourRGBA) {
        if char_bytes.len() <= 4 {
            let key = key_from_string(char_bytes);
            // Not present so fail
            if let Some(repr) = self.map_reprs.get_mut(&key) {
                repr.appearance = RepresentationAppearance(repr.appearance.0 | RepresentationAppearance::Colour.0);
                repr.colour = colour;
            }
        }
    }

    pub fn clear_representation(&mut self, char_bytes: &[u8]) {
        if char_bytes.len() <= 4 {
            let key = key_from_string(char_bytes);
            if self.map_reprs.remove(&key).is_some() {
                let uc_start = usize::from(char_bytes.first().copied().unwrap_or(0));
                self.start_byte_has_reprs[uc_start] = self.start_byte_has_reprs[uc_start].wrapping_sub(1);
                if key == self.max_key && self.start_byte_has_reprs[uc_start] == 0 {
                    self.max_key = self.map_reprs.keys().next_back().copied().unwrap_or(0);
                }
                if key == REPRESENTATION_KEY_CR_LF {
                    self.crlf = false;
                }
            }
        }
    }

    pub fn get_representation(&self, char_bytes: &[u8]) -> Option<&Representation> {
        let key = key_from_string(char_bytes);
        if key > self.max_key {
            return None;
        }
        self.map_reprs.get(&key)
    }

    pub fn representation_from_character(&self, char_bytes: &[u8]) -> Option<&Representation> {
        if char_bytes.len() <= 4 {
            let uc_start = char_bytes.first().copied().unwrap_or(0);
            if self.start_byte_has_reprs[usize::from(uc_start)] == 0 {
                return None;
            }
            return self.get_representation(char_bytes);
        }
        None
    }

    pub fn contains_cr_lf(&self) -> bool {
        self.crlf
    }

    pub fn may_contain(&self, ch: u8) -> bool {
        self.start_byte_has_reprs[usize::from(ch)] != 0
    }

    /// The representations, for inspection.
    pub fn map(&self) -> &MapRepresentation {
        &self.map_reprs
    }

    pub fn max_key(&self) -> u32 {
        self.max_key
    }

    pub fn clear(&mut self) {
        self.map_reprs.clear();
        self.start_byte_has_reprs = [0; BYTE_VALUES];
        self.max_key = 0;
        self.crlf = false;
    }

    pub fn set_default_representations(&mut self, dbcs_code_page: i32) {
        self.clear();

        // C0 control set
        for (j, rep) in REPS_C0.iter().enumerate() {
            self.set_representation(&[j as u8], rep.as_bytes());
        }
        self.set_representation(b"\x7f", b"DEL");

        // C1 control set
        // As well as Unicode mode, ISO-8859-1 should use these
        if CP_UTF8 == dbcs_code_page {
            for (j, rep) in REPS_C1.iter().enumerate() {
                self.set_representation(&[0xc2, 0x80 + j as u8], rep.as_bytes());
            }
            self.set_representation(b"\xe2\x80\xa8", b"LS");
            self.set_representation(b"\xe2\x80\xa9", b"PS");
        }

        // Invalid as single bytes in multi-byte encodings
        if dbcs_code_page != 0 {
            const DBCS_MIN: i32 = 0x80;
            const DBCS_MAX: i32 = 0xFF;
            for k in DBCS_MIN..=DBCS_MAX {
                if (CP_UTF8 == dbcs_code_page) || !is_dbcs_valid_single_byte(dbcs_code_page, k) {
                    self.set_representation(&[k as u8], &hexits(k));
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TextSegment<'a> {
    pub start: i32,
    pub length: i32,
    pub representation: Option<&'a Representation>,
}

impl<'a> TextSegment<'a> {
    pub const fn new(start: i32, length: i32, representation: Option<&'a Representation>) -> Self {
        Self { start, length, representation }
    }

    pub const fn end(&self) -> i32 {
        self.start + self.length
    }
}

/// `SingleByteWidths`.
pub type SingleByteWidths = [XWidth; BYTE_VALUES];

/// If a whole run is longer than lengthStartSubdivision then subdivide into smaller
/// runs at spaces or punctuation.
pub const LENGTH_START_SUBDIVISION: i32 = 300;

/// `Selection::SelectionPosition` as the break finder sees it: ordered by position, then
/// virtual space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SelectionPosition {
    pub position: Position,
    pub virtual_space: Position,
}

impl Default for SelectionPosition {
    fn default() -> Self {
        Self { position: INVALID_POSITION, virtual_space: 0 }
    }
}

impl SelectionPosition {
    pub const fn new(position: Position, virtual_space: Position) -> Self {
        Self { position, virtual_space: if virtual_space < 0 { 0 } else { virtual_space } }
    }
}

/// One selection range as the break finder sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SelectionRangeView {
    pub caret: SelectionPosition,
    pub anchor: SelectionPosition,
}

impl SelectionRangeView {
    pub fn empty(&self) -> bool {
        self.anchor == self.caret
    }
}

/// What the break finder needs from the view's selection.
pub trait BreakFinderSelection {
    fn count(&self) -> usize;
    fn range(&self, r: usize) -> SelectionRangeView;
    fn range_main(&self) -> SelectionRangeView;
}

/// Ordered range (`SelectionSegment`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct SelectionSegment {
    start: SelectionPosition,
    end: SelectionPosition,
}

impl SelectionSegment {
    fn new(a: SelectionPosition, b: SelectionPosition) -> Self {
        if a < b { Self { start: a, end: b } } else { Self { start: b, end: a } }
    }

    fn empty(&self) -> bool {
        self.start == self.end
    }

    /// `SelectionRange::Intersect`.
    fn intersect(range: SelectionRangeView, check: SelectionSegment) -> SelectionSegment {
        let in_order = SelectionSegment::new(range.caret, range.anchor);
        if (in_order.start > check.end) || (in_order.end < check.start) {
            // Nothing in common, not even touching so return empty *invalid* segment
            return SelectionSegment::default();
        }
        SelectionSegment { start: check.start.max(in_order.start), end: check.end.min(in_order.end) }
    }
}

/// `BreakFinder::BreakFor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BreakFor(pub i32);

#[allow(non_upper_case_globals, reason = "the constants keep the original enumerator names")]
impl BreakFor {
    pub const Text: Self = Self(0);
    pub const Selection: Self = Self(1);
    pub const Foreground: Self = Self(2);
    pub const ForegroundAndSelection: Self = Self(3);
}

/// Breaks a line of text into shorter runs at sensible places.
pub struct BreakFinder<'a> {
    ll: &'a LineLayout,
    line_range: ForwardRange,
    next_break: i32,
    sel_and_edge: Vec<i32>,
    sae_current_pos: u32,
    sae_next: i32,
    sub_break: i32,
    pdoc: &'a Document,
    encoding_family: EncodingFamily,
    preprs: &'a SpecialRepresentations,
}

impl<'a> BreakFinder<'a> {
    /// Try to make each subdivided run lengthEachSubdivision or shorter.
    pub const LENGTH_EACH_SUBDIVISION: i32 = 100;

    fn insert(&mut self, val: Position) {
        let pos_in_line = val as i32;
        if pos_in_line > self.next_break {
            let it = self.sel_and_edge.partition_point(|&value| value < pos_in_line);
            if it == self.sel_and_edge.len() {
                self.sel_and_edge.push(pos_in_line);
            } else if self.sel_and_edge[it] != pos_in_line {
                self.sel_and_edge.insert(it, pos_in_line);
            }
        }
    }

    #[allow(clippy::too_many_arguments, reason = "mirrors the original constructor")]
    pub fn new(
        ll: &'a LineLayout,
        psel: Option<&dyn BreakFinderSelection>,
        line_range: ForwardRange,
        pos_line_start: Position,
        x_start: XYPosition,
        break_for: BreakFor,
        pdoc: &'a Document,
        preprs: &'a SpecialRepresentations,
        pvs_draw: &ViewStyle,
    ) -> Self {
        let mut bf = Self {
            ll,
            line_range,
            next_break: line_range.first() as i32,
            sel_and_edge: Vec::new(),
            sae_current_pos: 0,
            sae_next: 0,
            sub_break: -1,
            pdoc,
            encoding_family: pdoc.code_page_family(),
            preprs,
        };

        // Search for first visible break
        // First find the first visible character
        if x_start > 0.0 {
            bf.next_break = ll.find_before(x_start, line_range.to_range());
        }
        // Now back to a style break
        while (bf.next_break as Position > line_range.first())
            && (byte(&ll.styles, bf.next_break as Position) == byte(&ll.styles, bf.next_break as Position - 1))
        {
            bf.next_break -= 1;
        }

        if flag_set(break_for.0, BreakFor::Selection.0)
            && let Some(psel) = psel
        {
            let segment_line = SelectionSegment::new(SelectionPosition::new(pos_line_start, 0), SelectionPosition::new(pos_line_start + line_range.last(), 0));
            for r in 0..psel.count() {
                let portion = SelectionSegment::intersect(psel.range(r), segment_line);
                if !portion.empty() {
                    bf.insert(portion.start.position - pos_line_start);
                    bf.insert(portion.end.position - pos_line_start);
                }
            }
            // On the curses platform, the terminal is drawing its own caret, so add breaks around the
            // caret in the main selection in order to help prevent the selection from being drawn in
            // the caret's cell.
            let main = psel.range_main();
            if flag_set(pvs_draw.caret.style.0, CaretStyle::Curses.0) && !main.empty() {
                let caret_pos = main.caret.position;
                let anchor_pos = main.anchor.position;
                if caret_pos < anchor_pos {
                    let next_pos = pdoc.move_position_outside_char(caret_pos + 1, 1, true);
                    bf.insert(next_pos - pos_line_start);
                } else if caret_pos > anchor_pos && pvs_draw.draw_caret_inside_selection(false, false) {
                    let prev_pos = pdoc.move_position_outside_char(caret_pos - 1, -1, true);
                    if prev_pos > anchor_pos {
                        bf.insert(prev_pos - pos_line_start);
                    }
                }
            }
        }
        if flag_set(break_for.0, BreakFor::Foreground.0) && pvs_draw.indicators_set_fore {
            for deco in pdoc.decorations.view() {
                let overrides = usize::try_from(deco.indicator()).ok().and_then(|indicator| pvs_draw.indicators.get(indicator)).is_some_and(|indicator| indicator.overrides_text_fore());
                if overrides {
                    let mut start_pos = deco.end_run(pos_line_start);
                    while start_pos < (pos_line_start + line_range.last()) {
                        bf.insert(start_pos - pos_line_start);
                        start_pos = deco.end_run(start_pos);
                    }
                }
            }
        }
        bf.insert(ll.edge_column as Position);
        bf.insert(line_range.last());
        bf.sae_next = bf.sel_and_edge.first().copied().unwrap_or(-1);
        bf
    }

    pub fn next(&mut self) -> TextSegment<'a> {
        let ll = self.ll;
        let last = self.line_range.last() as i32;
        if self.sub_break < 0 {
            let prev = self.next_break;
            let mut repr: Option<&'a Representation> = None;
            while self.next_break < last {
                let mut char_width: i32 = 1;
                let chars = byte_slice(&ll.chars, self.next_break as Position, (last - self.next_break) as Position);
                let ch = chars.first().copied().unwrap_or(0);
                // All bytes of character in same style?
                let mut character_style_consistent = true;
                if !utf8_is_ascii(ch) && self.encoding_family != EncodingFamily::EightBit {
                    if self.encoding_family == EncodingFamily::Unicode {
                        char_width = utf8_draw_bytes(chars) as i32;
                    } else {
                        char_width = self.pdoc.dbcs_draw_bytes(chars);
                    }
                    for trail in 1..char_width {
                        if byte(&ll.styles, self.next_break as Position) != byte(&ll.styles, (self.next_break + trail) as Position) {
                            character_style_consistent = false;
                        }
                    }
                }
                if !character_style_consistent {
                    if self.next_break == prev {
                        // Show first character representation bytes since it has inconsistent styles.
                        char_width = 1;
                    } else {
                        // Return segment before nextBreak but allow to be split up if too long
                        // If not split up, next call will hit the above 'charWidth = 1;' and display bytes.
                        break;
                    }
                }
                repr = None;
                if self.preprs.may_contain(ch) {
                    // Special case \r\n line ends if there is a representation
                    if ch == b'\r' && self.preprs.contains_cr_lf() && byte(&ll.chars, self.next_break as Position + 1) == b'\n' {
                        char_width = 2;
                    }
                    repr = self.preprs.get_representation(byte_slice(&ll.chars, self.next_break as Position, char_width as Position));
                }
                if ((self.next_break > 0) && (byte(&ll.styles, self.next_break as Position) != byte(&ll.styles, self.next_break as Position - 1)))
                    || repr.is_some()
                    || (self.next_break == self.sae_next)
                {
                    while (self.next_break >= self.sae_next) && (self.sae_next < last) {
                        self.sae_current_pos += 1;
                        self.sae_next = self.sel_and_edge.get(self.sae_current_pos as usize).copied().unwrap_or(last);
                    }
                    if (self.next_break > prev) || repr.is_some() {
                        // Have a segment to report
                        if self.next_break == prev {
                            self.next_break += char_width;
                        } else {
                            // Optimize -> should remember repr
                            repr = None;
                        }
                        break;
                    }
                }
                self.next_break += char_width;
            }

            let length_segment = self.next_break - prev;
            if length_segment < LENGTH_START_SUBDIVISION {
                return TextSegment::new(prev, length_segment, repr);
            }
            self.sub_break = prev;
        }

        // Splitting up a long run from prev to nextBreak in lots of approximately lengthEachSubdivision.
        let start_segment = self.sub_break;
        let remaining = self.next_break - start_segment;
        let mut length_segment = remaining;
        if length_segment > Self::LENGTH_EACH_SUBDIVISION {
            length_segment = self.pdoc.safe_segment(byte_slice(&ll.chars, start_segment as Position, Self::LENGTH_EACH_SUBDIVISION as Position)) as i32;
        }
        if length_segment < remaining {
            self.sub_break += length_segment;
        } else {
            self.sub_break = -1;
        }
        TextSegment::new(start_segment, length_segment, None)
    }

    pub fn more(&self) -> bool {
        (self.sub_break >= 0) || ((self.next_break as Position) < self.line_range.last())
    }

    /// If next byte is a low-ASCII control character with representation, set its width
    /// to the cached value and return true so no segment is added to the vector.
    pub fn set_next_single_byte_width(&mut self, singles: &SingleByteWidths) -> bool {
        let width_char = singles[usize::from(byte(&self.ll.chars, self.next_break as Position))];
        if (self.sub_break < 0) && (width_char > 0.0) {
            self.ll.set_value(self.next_break, width_char);
            self.next_break += 1;
            return true;
        }
        false
    }
}

pub const POSITION_CACHE_DEFAULT_SIZE: usize = 0x400;

/// The standard library hash the position cache imitates. The slot that holds an entry
/// depends on it, so it follows the toolchain the original would be compiled with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PositionCacheHash {
    /// libstdc++ (`_Hash_bytes` with seed 0xc70f6907, identity for integers).
    LibStdCxx,
    /// The Microsoft STL (FNV-1a over the bytes of the value).
    Msvc,
}

impl Default for PositionCacheHash {
    fn default() -> Self {
        if cfg!(target_env = "msvc") { Self::Msvc } else { Self::LibStdCxx }
    }
}

fn shift_mix(v: u64) -> u64 {
    v ^ (v >> 47)
}

/// libstdc++ `std::_Hash_bytes` for 64-bit `size_t`.
fn hash_bytes_libstdcxx(buf: &[u8], seed: u64) -> u64 {
    const MUL: u64 = (0xc6a4_a793_u64 << 32) + 0x5bd1_e995;
    let len = buf.len();
    let len_aligned = len & !0x7;
    let mut hash = seed ^ (len as u64).wrapping_mul(MUL);
    for chunk in buf[..len_aligned].as_chunks::<8>().0 {
        let load = u64::from_le_bytes(*chunk);
        let data = shift_mix(load.wrapping_mul(MUL)).wrapping_mul(MUL);
        hash ^= data;
        hash = hash.wrapping_mul(MUL);
    }
    if (len & 0x7) != 0 {
        let mut data: u64 = 0;
        for &byte in buf[len_aligned..].iter().rev() {
            data = (data << 8).wrapping_add(u64::from(byte));
        }
        hash ^= data;
        hash = hash.wrapping_mul(MUL);
    }
    hash = shift_mix(hash).wrapping_mul(MUL);
    shift_mix(hash)
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 14_695_981_039_346_656_037;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(1_099_511_628_211);
    }
    hash
}

#[derive(Debug, Clone, Default)]
struct PositionCacheEntry {
    style_number: u16,
    len: u16,
    clock: u16,
    unicode: bool,
    positions: Option<Vec<XYPosition>>,
    text: Vec<u8>,
}

impl PositionCacheEntry {
    fn set(&mut self, style_number: u32, unicode: bool, sv: &[u8], positions: &[XYPosition], clock: u16) {
        self.clear();
        self.style_number = style_number as u16;
        self.len = sv.len() as u16;
        self.clock = clock;
        self.unicode = unicode;
        let len = usize::from(self.len);
        self.positions = Some(positions[..len.min(positions.len())].to_vec());
        self.text = sv.to_vec();
    }

    fn clear(&mut self) {
        self.positions = None;
        self.text.clear();
        self.style_number = 0;
        self.len = 0;
        self.clock = 0;
    }

    fn retrieve(&self, style_number: u32, unicode: bool, sv: &[u8], positions: &mut [XYPosition]) -> bool {
        if (u32::from(self.style_number) == style_number) && (self.unicode == unicode) && (usize::from(self.len) == sv.len()) && (self.text.as_slice() == sv) {
            if let Some(stored) = &self.positions {
                for (target, &value) in positions.iter_mut().zip(stored.iter()) {
                    *target = value;
                }
            }
            return true;
        }
        false
    }

    fn hash(kind: PositionCacheHash, style_number: u32, unicode: bool, sv: &[u8]) -> u64 {
        let (h1, h2) = match kind {
            PositionCacheHash::LibStdCxx => (hash_bytes_libstdcxx(sv, 0xc70f_6907), u64::from(style_number)),
            PositionCacheHash::Msvc => (fnv1a(sv), fnv1a(&style_number.to_le_bytes())),
        };
        h1 ^ (h2 << 1) ^ u64::from(unicode)
    }

    fn newer_than(&self, other: &PositionCacheEntry) -> bool {
        self.clock > other.clock
    }

    fn reset_clock(&mut self) {
        if self.clock > 0 {
            self.clock = 1;
        }
    }
}

#[derive(Debug)]
struct PositionCacheState {
    pces: Vec<PositionCacheEntry>,
    clock: u16,
    all_clear: bool,
}

/// `IPositionCache`.
pub trait IPositionCache: Send + Sync {
    fn clear(&self);
    fn set_size(&self, size: usize);
    fn get_size(&self) -> usize;
    #[allow(clippy::too_many_arguments, reason = "mirrors the original interface")]
    fn measure_widths(&self, surface: &mut dyn Surface, vstyle: &ViewStyle, style_number: u32, unicode: bool, sv: &[u8], positions: &mut [XYPosition], needs_locking: bool);
}

/// Caches the measured widths of short strings.
#[derive(Debug)]
pub struct PositionCache {
    state: Mutex<PositionCacheState>,
    hash_kind: PositionCacheHash,
}

impl Default for PositionCache {
    fn default() -> Self {
        Self::with_hash(PositionCacheHash::default())
    }
}

impl PositionCache {
    pub fn with_hash(hash_kind: PositionCacheHash) -> Self {
        Self { state: Mutex::new(PositionCacheState { pces: vec![PositionCacheEntry::default(); POSITION_CACHE_DEFAULT_SIZE], clock: 1, all_clear: true }), hash_kind }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, PositionCacheState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl IPositionCache for PositionCache {
    fn clear(&self) {
        let mut state = self.state();
        if !state.all_clear {
            for pce in &mut state.pces {
                pce.clear();
            }
        }
        state.clock = 1;
        state.all_clear = true;
    }

    fn set_size(&self, size: usize) {
        self.clear();
        self.state().pces.resize(size, PositionCacheEntry::default());
    }

    fn get_size(&self) -> usize {
        self.state().pces.len()
    }

    fn measure_widths(&self, surface: &mut dyn Surface, vstyle: &ViewStyle, style_number: u32, unicode: bool, sv: &[u8], positions: &mut [XYPosition], _needs_locking: bool) {
        let style = vstyle.styles.get(style_number as usize);
        if let Some(style) = style
            && style.measurements.monospace_ascii
            && sv.iter().all(|&ch| (b' '..=b'~').contains(&ch))
        {
            let monospace_character_width = style.measurements.monospace_character_width;
            for (i, position) in positions.iter_mut().take(sv.len()).enumerate() {
                *position = monospace_character_width * (i + 1) as XYPosition;
            }
            return;
        }

        const MAX_CACHED_LENGTH: usize = 40;
        let mut probe = usize::MAX;
        let size = self.get_size();
        if size != 0 && (sv.len() < MAX_CACHED_LENGTH) {
            // Only store short strings in the cache so it doesn't churn with
            // long comments with only a single comment.

            // Two way associative: try two probe positions.
            let hash_value = PositionCacheEntry::hash(self.hash_kind, style_number, unicode, sv);
            probe = (hash_value % size as u64) as usize;
            let state = self.state();
            if state.pces[probe].retrieve(style_number, unicode, sv, positions) {
                return;
            }
            let probe2 = (hash_value.wrapping_mul(37) % size as u64) as usize;
            if state.pces[probe2].retrieve(style_number, unicode, sv, positions) {
                return;
            }
            // Not found. Choose the oldest of the two slots to replace
            if state.pces[probe].newer_than(&state.pces[probe2]) {
                probe = probe2;
            }
        }

        let font_style = style.and_then(|style| style.font_ref());
        if unicode {
            surface.measure_widths_utf8(font_style, sv, positions);
        } else {
            surface.measure_widths(font_style, sv, positions);
        }
        let mut state = self.state();
        if probe < state.pces.len() {
            // Store into cache
            state.clock = state.clock.wrapping_add(1);
            const CLOCK_MAX: u16 = 60_000;
            if state.clock > CLOCK_MAX {
                // Since there are only 16 bits for the clock, wrap it round and
                // reset all cache entries so none get stuck with a high clock.
                for pce in &mut state.pces {
                    pce.reset_clock();
                }
                state.clock = 2;
            }
            state.all_clear = false;
            let clock = state.clock;
            state.pces[probe].set(style_number, unicode, sv, positions, clock);
        }
    }
}

/// `CreatePositionCache`.
pub fn create_position_cache() -> Box<dyn IPositionCache> {
    Box::new(PositionCache::default())
}
