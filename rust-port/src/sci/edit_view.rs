// Rust port of Scintilla's EditView.h and EditView.cxx: the appearance of the main text
// area of the editor window.
// Copyright 1998-2014 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// The original is split here by topic: this file holds the view state, tab stops and
// pixmaps; `layout` measures, wraps and lays out lines; `hit_test` maps between
// positions and points; `styled_text` holds the styled text helpers shared with the
// margin; `line_drawing`, `text_drawing`, `annotations`, `indicators` and `carets` draw
// one screen line; `paint` draws the window and `print` a page.
//
// Differences that follow from Rust rather than from behaviour:
// - `const EditModel &` is `ModelView`, the model together with its viewport, which are
//   virtual functions of the original's model. Functions through which the document may
//   be styled take `&mut EditModel`, where the original writes through a pointer.
// - What the drawing functions share (model, style, layout, line, rectangle ...) is one
//   `LineDraw` value instead of a dozen arguments to each.
// - Layout threads need shared access: `LineLayouter` is the part of the view that lays
//   out lines, with the single byte widths behind a lock, and several threads measure
//   through `ThreadSafeMeasure` instead of through the surface.
// - Null pointers the original would dereference (a missing pixmap, a platform without
//   screen line layouts, a control character whose representation was removed) skip the
//   drawing or fall back to the layout without them.
// - Conversions of real numbers outside the integer range give `i32::MIN`, as the x64
//   code of the original does.

mod annotations;
mod carets;
mod hit_test;
mod indicators;
mod layout;
mod line_drawing;
mod paint;
mod print;
mod styled_text;
mod text_drawing;

use std::ops::Deref;
use std::sync::Mutex;

use super::edit_model::{EditModel, EditModelViewport};
use super::geometry::{cpp_max, cpp_min, trunc_i32, PRectangle, Stroke, XYPosition};
use super::margin_view::DrawWrapMarkerFn;
use super::per_line::LineTabstops;
use super::position_cache::{create_position_cache, IPositionCache, LineLayoutCache, TabStopProvider, POSITION_CACHE_DEFAULT_SIZE};
use super::scintilla_types::{LineCache, PhasesDraw, PrintOption, Wrap};
use super::surface::Surface;
use super::view_style::{ViewStyle, STYLE_BRACE_LIGHT, STYLE_INDENT_GUIDE};
use super::Line;

#[allow(unused_imports, reason = "the view layer's API, not used by the product yet")]
pub use layout::{LayoutSource, LineLayouter, Measurer, BYTES_PER_LAYOUT_THREAD};
#[allow(unused_imports, reason = "the view layer's API, not used by the product yet")]
pub use print::{CharacterRangeFull, PrintPage, Rectangle};
#[allow(unused_imports, reason = "the view layer's API, not used by the product yet")]
pub use styled_text::{draw_styled_text, draw_text_no_clip_phase, valid_styled_text, widest_line_width};

pub(super) use line_drawing::marks_set;

use layout::Singles;

/// How a page is printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrintParameters {
    pub magnification: i32,
    pub colour_mode: PrintOption,
    pub wrap_state: Wrap,
}

impl Default for PrintParameters {
    fn default() -> Self {
        Self { magnification: 0, colour_mode: PrintOption::Normal, wrap_state: Wrap::Word }
    }
}

/// The view may be drawn in separate phases.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DrawPhase(pub i32);

impl DrawPhase {
    pub const NONE: Self = Self(0x0);
    pub const BACK: Self = Self(0x1);
    pub const INDICATORS_BACK: Self = Self(0x2);
    pub const TEXT: Self = Self(0x4);
    pub const INDENTATION_GUIDES: Self = Self(0x8);
    pub const INDICATORS_FORE: Self = Self(0x10);
    pub const SELECTION_TRANSLUCENT: Self = Self(0x20);
    pub const LINE_TRANSLUCENT: Self = Self(0x40);
    pub const FOLD_LINES: Self = Self(0x80);
    pub const CARETS: Self = Self(0x100);
    pub const ALL: Self = Self(0x1FF);

    /// `FlagSet`.
    pub const fn has(self, phase: Self) -> bool {
        self.0 & phase.0 != 0
    }

    const fn without(self, phase: Self) -> Self {
        Self(self.0 & !phase.0)
    }

    const fn next(self) -> Self {
        Self(self.0 * 2)
    }
}

/// A platform's replacement for drawing a tab character.
pub type DrawTabArrowFn = fn(surface: &mut dyn Surface, rc_tab: PRectangle, ymid: i32, vs_draw: &ViewStyle, stroke: Stroke);

/// The model and where the window is over it.
#[derive(Clone, Copy)]
pub struct ModelView<'a> {
    pub model: &'a EditModel,
    pub viewport: &'a dyn EditModelViewport,
}

impl<'a> ModelView<'a> {
    pub fn new(model: &'a EditModel, viewport: &'a dyn EditModelViewport) -> Self {
        Self { model, viewport }
    }
}

impl Deref for ModelView<'_> {
    type Target = EditModel;
    fn deref(&self) -> &EditModel {
        self.model
    }
}

/// Tab stops: those set for a line, then the regular ones.
#[derive(Clone, Copy)]
pub(super) struct TabStops<'a> {
    explicit: Option<&'a LineTabstops>,
    tab_width_minimum_pixels: i32,
}

impl TabStopProvider for TabStops<'_> {
    fn next_tabstop_pos(&self, line: Line, x: XYPosition, tab_width: XYPosition) -> XYPosition {
        let x_after = x + f64::from(self.tab_width_minimum_pixels);
        let next = self.explicit.map_or(0, |tabstops| tabstops.next_tabstop(line, trunc_i32(x_after)));
        if next > 0 {
            return f64::from(next);
        }
        f64::from(trunc_i32(x_after / tab_width).wrapping_add(1)) * tab_width
    }
}

/// `EditView` draws the main text area.
pub struct EditView {
    pub print_parameters: PrintParameters,
    ld_tabstops: Option<Box<LineTabstops>>,
    pub tab_width_minimum_pixels: i32,

    /// Used by the curses platform.
    pub draw_overstrike_caret: bool,

    /// In buffered mode, graphics operations are drawn to a pixmap and then copied to
    /// the screen. This avoids flashing but is about 30% slower.
    pub buffered_draw: bool,
    /// With two phases, drawing is performed first for the background and then for the
    /// foreground. This avoids chopping off characters that overlap the next run. With
    /// multiple phases each phase draws one feature over the whole drawing area, instead
    /// of within one line. This allows text to overlap from one line to the next.
    pub phases_draw: PhasesDraw,

    pub line_width_max_seen: i32,

    pub additional_carets_blink: bool,
    pub additional_carets_visible: bool,

    pub ime_caret_block_override: bool,

    pub pixmap_line: Option<Box<dyn Surface>>,
    pub pixmap_indent_guide: Option<Box<dyn Surface>>,
    pub pixmap_indent_guide_highlight: Option<Box<dyn Surface>>,

    singles: Mutex<Singles>,

    pub llc: LineLayoutCache,
    pub pos_cache: Box<dyn IPositionCache>,

    max_layout_threads: u32,

    /// Draw arrow heads this many pixels above/below line midpoint.
    pub tab_arrow_height: i32,
    /// Some platforms, notably curses, do not support the native drawing of tab
    /// characters and wrap markers. Allow those platforms to override it.
    pub custom_draw_tab_arrow: Option<DrawTabArrowFn>,
    pub custom_draw_wrap_marker: Option<DrawWrapMarkerFn>,
}

impl Default for EditView {
    fn default() -> Self {
        Self::new()
    }
}

impl TabStopProvider for EditView {
    fn next_tabstop_pos(&self, line: Line, x: XYPosition, tab_width: XYPosition) -> XYPosition {
        self.tab_stops().next_tabstop_pos(line, x, tab_width)
    }
}

impl EditView {
    pub fn new() -> Self {
        let mut llc = LineLayoutCache::new();
        llc.set_level(LineCache::Caret);
        let pos_cache = create_position_cache();
        pos_cache.set_size(POSITION_CACHE_DEFAULT_SIZE);
        Self {
            print_parameters: PrintParameters::default(),
            ld_tabstops: None,
            // Needed for calculating tab stops for fractional proportional fonts
            tab_width_minimum_pixels: 2,
            draw_overstrike_caret: true,
            buffered_draw: true,
            phases_draw: PhasesDraw::Two,
            line_width_max_seen: 0,
            additional_carets_blink: true,
            additional_carets_visible: true,
            ime_caret_block_override: false,
            pixmap_line: None,
            pixmap_indent_guide: None,
            pixmap_indent_guide_highlight: None,
            singles: Mutex::new(Singles::default()),
            llc,
            pos_cache,
            max_layout_threads: 1,
            tab_arrow_height: 4,
            custom_draw_tab_arrow: None,
            custom_draw_wrap_marker: None,
        }
    }

    /// Sets the phases and returns whether that requires a redraw.
    fn change_phases(&mut self, phases_draw: PhasesDraw) -> bool {
        let redraw = self.phases_draw != phases_draw;
        self.phases_draw = phases_draw;
        redraw
    }

    pub fn set_two_phase_draw(&mut self, two_phase_draw: bool) -> bool {
        self.change_phases(if two_phase_draw { PhasesDraw::Two } else { PhasesDraw::One })
    }

    pub fn set_phases_draw(&mut self, phases: i32) -> bool {
        self.change_phases(PhasesDraw(phases))
    }

    pub fn lines_overlap(&self) -> bool {
        self.phases_draw == PhasesDraw::Multiple
    }

    /// Between 1 and the number of processors.
    pub fn set_layout_threads(&mut self, threads: u32) {
        let processors = std::thread::available_parallelism().map_or(1, |count| u32::try_from(count.get()).unwrap_or(u32::MAX));
        self.max_layout_threads = threads.clamp(1, processors);
    }

    pub fn get_layout_threads(&self) -> u32 {
        self.max_layout_threads
    }

    fn tab_stops(&self) -> TabStops<'_> {
        TabStops { explicit: self.ld_tabstops.as_deref(), tab_width_minimum_pixels: self.tab_width_minimum_pixels }
    }

    pub fn clear_all_tabstops(&mut self) {
        self.ld_tabstops = None;
    }

    pub fn clear_tabstops(&mut self, line: Line) -> bool {
        self.ld_tabstops.as_mut().is_some_and(|tabstops| tabstops.clear_tabstops(line))
    }

    pub fn add_tabstop(&mut self, line: Line, x: i32) -> bool {
        self.ld_tabstops.get_or_insert_with(|| Box::new(LineTabstops::new())).add_tabstop(line, x)
    }

    pub fn get_next_tabstop(&self, line: Line, x: i32) -> i32 {
        self.ld_tabstops.as_ref().map_or(0, |tabstops| tabstops.next_tabstop(line, x))
    }

    pub fn lines_added_or_removed(&mut self, line_of_pos: Line, lines_added: Line) {
        use super::cell_buffer::PerLine;
        if let Some(tabstops) = &mut self.ld_tabstops {
            if lines_added > 0 {
                for line in line_of_pos..line_of_pos + lines_added {
                    tabstops.insert_line(line);
                }
            } else {
                for line in (line_of_pos..line_of_pos - lines_added).rev() {
                    tabstops.remove_line(line);
                }
            }
        }
    }

    pub fn drop_graphics(&mut self) {
        self.pixmap_line = None;
        self.pixmap_indent_guide = None;
        self.pixmap_indent_guide_highlight = None;
        self.invalidate_singles();
    }

    pub fn refresh_pix_maps(&mut self, surface_window: &mut dyn Surface, vs_draw: &ViewStyle) {
        if self.pixmap_indent_guide.is_some() && self.pixmap_indent_guide_highlight.is_some() {
            return;
        }
        // 1 extra pixel in height so can handle odd/even positions and so produce a continuous line
        let mut indent_guide = surface_window.allocate_pix_map(1, vs_draw.line_height + 1);
        let mut indent_guide_highlight = surface_window.allocate_pix_map(1, vs_draw.line_height + 1);
        let rc_ig = PRectangle::from_ints(0, 0, 1, vs_draw.line_height);
        indent_guide.fill_rectangle(rc_ig, vs_draw.styles[STYLE_INDENT_GUIDE].back.into());
        indent_guide_highlight.fill_rectangle(rc_ig, vs_draw.styles[STYLE_BRACE_LIGHT].back.into());
        for stripe in (1..vs_draw.line_height + 1).step_by(2) {
            let rc_pixel = PRectangle::from_ints(0, stripe, 1, stripe + 1);
            indent_guide.fill_rectangle(rc_pixel, vs_draw.styles[STYLE_INDENT_GUIDE].fore.into());
            indent_guide_highlight.fill_rectangle(rc_pixel, vs_draw.styles[STYLE_BRACE_LIGHT].fore.into());
        }
        indent_guide.flush_drawing();
        indent_guide_highlight.flush_drawing();
        self.pixmap_indent_guide = Some(indent_guide);
        self.pixmap_indent_guide_highlight = Some(indent_guide_highlight);
    }

    fn update_max_width(&mut self, width: XYPosition) {
        let capped_width = cpp_min(width, f64::from(i32::MAX));
        self.line_width_max_seen = cpp_max(self.line_width_max_seen, trunc_i32(capped_width));
    }
}
