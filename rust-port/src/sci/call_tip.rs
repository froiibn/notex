// Rust port of Scintilla's CallTip.h and CallTip.cxx: displaying call tips.
// Copyright 1998-2001 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// Differences from the original:
// - The window is passed in and shared (`Rc<dyn Window>`); the platform assigns the
//   system window it creates. `wDraw` is left out: the Win32 platform only ever sets it.
// - Sums and products of pixel counts wrap when they overflow an `int`, where the
//   original has undefined behaviour.

use std::rc::Rc;
use std::sync::Arc;

use super::geometry::{clamp, lround, side, trunc_i32, ColourRGBA, Edge, Fill, FillStroke, PRectangle, Point, XYPosition, BLACK, WHITE};
use super::platform_window::Window;
use super::surface::{Font, Surface};
use super::Position;

/// Grey on white.
const COLOUR_TEXT_AND_ARROW: ColourRGBA = ColourRGBA::rgb(0x80, 0x80, 0x80);
const COLOUR_BACKGROUND: ColourRGBA = WHITE;
const SILVER: ColourRGBA = ColourRGBA::rgb(0xc0, 0xc0, 0xc0);

/// A range of bytes of the tip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Chunk {
    pub(crate) start: usize,
    pub(crate) end: usize,
}

/// A call tip: its text, its settings and where its arrows were last drawn.
pub struct CallTip {
    /// Character offset to start and end of highlighted text.
    pub(crate) highlight: Chunk,
    pub(crate) val: Vec<u8>,
    font: Option<Arc<dyn Font>>,
    /// Rectangle of last up angle in the tip.
    pub(crate) rect_up: PRectangle,
    /// Rectangle of last down arrow in the tip.
    pub(crate) rect_down: PRectangle,
    /// Vertical line spacing.
    pub(crate) line_height: i32,
    /// The alignment point of the call tip.
    pub(crate) offset_main: i32,
    /// Tab size in pixels, <=0 no TAB expand.
    pub(crate) tab_size: i32,
    /// If true, StyleCallTip should be used.
    use_style_call_tip: bool,
    /// If true, display calltip above text.
    pub(crate) above: bool,

    pub w_call_tip: Rc<dyn Window>,
    pub in_call_tip_mode: bool,
    pub pos_start_call_tip: Position,
    pub colour_bg: ColourRGBA,
    pub colour_un_sel: ColourRGBA,
    pub colour_sel: ColourRGBA,
    pub colour_shade: ColourRGBA,
    pub colour_light: ColourRGBA,
    pub code_page: i32,
    /// What the last click hit: 1 for an up arrow, 2 for a down arrow, otherwise 0.
    pub click_place: i32,

    /// Text inset in x from calltip border.
    pub inset_x: i32,
    pub width_arrow: i32,
    /// Extra line for border and an empty line at top and bottom.
    pub border_height: i32,
    /// Pixel offset up or down of the calltip with respect to the line.
    pub vertical_offset: i32,
}

/// Although this test includes 0, we should never see a \0 character.
const fn is_arrow_character(ch: u8) -> bool {
    ch <= 2
}

fn draw_arrow(surface: &mut dyn Surface, rc: PRectangle, up_arrow: bool, colour_bg: ColourRGBA, colour_un_sel: ColourRGBA) {
    surface.fill_rectangle(rc, Fill::new(colour_bg));
    let rc_client_inner = clamp(rc.inset(1.0), Edge::Right, rc.right - 2.0);
    surface.fill_rectangle(rc_client_inner, Fill::new(colour_un_sel));

    let width = rc_client_inner.width().floor();
    let half_width = (width / 2.0).floor() - 1.0;
    let quarter_width = (half_width / 2.0).floor();
    let centre_x = rc_client_inner.left + width / 2.0;
    let centre_y = ((rc_client_inner.top + rc_client_inner.bottom) / 2.0).floor();

    let pts = if up_arrow {
        [
            Point::new(centre_x - half_width, centre_y + quarter_width + 0.5),
            Point::new(centre_x + half_width, centre_y + quarter_width + 0.5),
            Point::new(centre_x, centre_y - half_width + quarter_width + 0.5),
        ]
    } else {
        [
            Point::new(centre_x - half_width, centre_y - quarter_width + 0.5),
            Point::new(centre_x + half_width, centre_y - quarter_width + 0.5),
            Point::new(centre_x, centre_y + half_width - quarter_width + 0.5),
        ]
    };
    surface.polygon(&pts, FillStroke::both(colour_bg, 1.0));
}

impl CallTip {
    pub fn new(w_call_tip: Rc<dyn Window>) -> Self {
        Self {
            highlight: Chunk::default(),
            val: Vec::new(),
            font: None,
            rect_up: PRectangle::default(),
            rect_down: PRectangle::default(),
            line_height: 1,
            offset_main: 0,
            tab_size: 0,
            use_style_call_tip: false, // for backwards compatibility
            above: false,
            w_call_tip,
            in_call_tip_mode: false,
            pos_start_call_tip: 0,
            colour_bg: COLOUR_BACKGROUND,
            colour_un_sel: COLOUR_TEXT_AND_ARROW,
            colour_sel: ColourRGBA::rgb(0, 0, 0x80),
            colour_shade: BLACK,
            colour_light: SILVER,
            code_page: 0,
            click_place: 0,
            inset_x: 5,
            width_arrow: 14,
            border_height: 2,
            vertical_offset: 1,
        }
    }

    /// We ignore tabs unless a tab width has been set.
    fn is_tab_character(&self, ch: u8) -> bool {
        self.tab_size > 0 && ch == b'\t'
    }

    /// The position of the next tab. Only used when a tab width has been set.
    fn next_tab_pos(&self, x: i32) -> i32 {
        let x = x.wrapping_sub(self.inset_x); // position relative to text
        let x = x.wrapping_add(self.tab_size) / self.tab_size; // tab "number"
        self.tab_size.wrapping_mul(x).wrapping_add(self.inset_x) // position of next tab
    }

    /// Draw a section of the call tip that does not include \n in one colour.
    /// The text may include tabs or arrow characters.
    #[expect(clippy::too_many_arguments, reason = "the original signature")]
    fn draw_chunk(&mut self, surface: &mut dyn Surface, mut x: i32, sv: &[u8], ytext: i32, mut rc_client: PRectangle, as_highlight: bool, draw: bool) -> i32 {
        // Divide the text into sections that are all text, or that are
        // single arrows or single tab characters (if tabSize > 0).
        let mut remaining = sv;
        while let Some(&first) = remaining.first() {
            let special = |ch: u8| is_arrow_character(ch) || self.is_tab_character(ch);
            let length = if special(first) { 1 } else { remaining.iter().position(|&ch| special(ch)).unwrap_or(remaining.len()) };
            let (seg_text, rest) = remaining.split_at(length);
            remaining = rest;
            let x_end;
            if is_arrow_character(first) {
                x_end = x.wrapping_add(self.width_arrow);
                let up_arrow = first == 1;
                rc_client.left = XYPosition::from(x);
                rc_client.right = XYPosition::from(x_end);
                if draw {
                    draw_arrow(surface, rc_client, up_arrow, self.colour_bg, self.colour_un_sel);
                }
                self.offset_main = x_end;
                if up_arrow {
                    self.rect_up = rc_client;
                } else {
                    self.rect_down = rc_client;
                }
            } else if self.is_tab_character(first) {
                x_end = self.next_tab_pos(x);
            } else {
                x_end = x.wrapping_add(lround(surface.width_text(self.font.as_deref(), seg_text)));
                if draw {
                    rc_client.left = XYPosition::from(x);
                    rc_client.right = XYPosition::from(x_end);
                    let fore = if as_highlight { self.colour_sel } else { self.colour_un_sel };
                    surface.draw_text_transparent(rc_client, self.font.as_deref(), XYPosition::from(ytext), seg_text, fore);
                }
            }
            x = x_end;
        }
        x
    }

    /// Draw or, without `draw`, only measure the text. Returns the right edge of the
    /// widest line.
    fn paint_contents(&mut self, surface_window: &mut dyn Surface, draw: bool) -> i32 {
        let rc_client_pos = self.w_call_tip.get_client_position();
        let mut rc_client = PRectangle::new(1.0, 1.0, rc_client_pos.width() - 1.0, rc_client_pos.height() - 1.0);

        // To make a nice small call tip window, it is only sized to fit most normal characters without accents
        let font = self.font.as_deref();
        let ascent = trunc_i32((surface_window.ascent(font) - surface_window.internal_leading(font)).round());

        // For each line...
        // Draw the definition in three parts: before highlight, highlighted, after highlight
        let mut ytext = ascent.wrapping_add(2);
        rc_client.bottom = XYPosition::from(ytext) + surface_window.descent(font) + 1.0;
        let val = std::mem::take(&mut self.val);
        let mut max_width = 0;
        let mut line_start = 0;
        let mut remaining = val.as_slice();
        while !remaining.is_empty() {
            let chunk_val = &remaining[..remaining.iter().position(|&ch| ch == b'\n').unwrap_or(remaining.len())];
            remaining = remaining.get(chunk_val.len() + 1..).unwrap_or_default(); // Skip \n
            let line_end = line_start + chunk_val.len();
            let start = self.highlight.start.clamp(line_start, line_end) - line_start;
            let end = self.highlight.end.clamp(line_start, line_end) - line_start;

            rc_client.top = XYPosition::from(ytext.wrapping_sub(ascent).wrapping_sub(1));

            let mut x = self.inset_x; // start each line at this inset
            for (text, as_highlight) in [(&chunk_val[..start], false), (&chunk_val[start..end], true), (&chunk_val[end..], false)] {
                x = self.draw_chunk(surface_window, x, text, ytext, rc_client, as_highlight, draw);
            }

            ytext = ytext.wrapping_add(self.line_height);
            rc_client.bottom += XYPosition::from(self.line_height);
            max_width = max_width.max(x);
            line_start = line_end + 1;
        }
        self.val = val;
        max_width
    }

    pub fn paint_ct(&mut self, surface_window: &mut dyn Surface) {
        if self.val.is_empty() {
            return;
        }
        let rc_client_pos = self.w_call_tip.get_client_position();
        let rc_client_size = PRectangle::new(0.0, 0.0, rc_client_pos.width(), rc_client_pos.height());
        let rc_client = PRectangle::new(1.0, 1.0, rc_client_size.right - 1.0, rc_client_size.bottom - 1.0);

        surface_window.fill_rectangle(rc_client, Fill::new(self.colour_bg));

        self.offset_main = self.inset_x; // initial alignment assuming no arrows
        self.paint_contents(surface_window, true);

        // Draw a raised border around the edges of the window
        const BORDER: XYPosition = 1.0;
        surface_window.fill_rectangle(side(rc_client_size, Edge::Left, BORDER), Fill::new(self.colour_light));
        surface_window.fill_rectangle(side(rc_client_size, Edge::Right, BORDER), Fill::new(self.colour_shade));
        surface_window.fill_rectangle(side(rc_client_size, Edge::Bottom, BORDER), Fill::new(self.colour_shade));
        surface_window.fill_rectangle(side(rc_client_size, Edge::Top, BORDER), Fill::new(self.colour_light));
    }

    pub fn mouse_click(&mut self, pt: Point) {
        self.click_place = 0;
        if self.rect_up.contains(pt) {
            self.click_place = 1;
        }
        if self.rect_down.contains(pt) {
            self.click_place = 2;
        }
    }

    /// Setup the calltip and return a rectangle of the area required.
    #[expect(clippy::too_many_arguments, reason = "the original signature")]
    pub fn call_tip_start(
        &mut self,
        pos: Position,
        pt: Point,
        text_height: i32,
        defn: &[u8],
        code_page: i32,
        surface_measure: &mut dyn Surface,
        font: Option<Arc<dyn Font>>,
    ) -> PRectangle {
        self.click_place = 0;
        self.val = defn.to_vec();
        self.code_page = code_page;
        self.highlight = Chunk::default();
        self.in_call_tip_mode = true;
        self.pos_start_call_tip = pos;
        self.font = font;
        // Look for multiple lines in the text
        // Only support \n here - simply means container must avoid \r!
        let num_lines = 1 + self.val.iter().filter(|&&ch| ch == b'\n').count() as i32;
        self.rect_up = PRectangle::default();
        self.rect_down = PRectangle::default();
        self.offset_main = self.inset_x; // changed to right edge of any arrows
        self.line_height = lround(surface_measure.height(self.font.as_deref()));
        self.width_arrow = self.line_height.wrapping_mul(9) / 10;
        let width = self.paint_contents(surface_measure, false).wrapping_add(self.inset_x);

        // The returned
        // rectangle is aligned to the right edge of the last arrow encountered in
        // the tip text, else to the tip text left edge.
        let leading = trunc_i32(surface_measure.internal_leading(self.font.as_deref()));
        let height = self.line_height.wrapping_mul(num_lines).wrapping_sub(leading).wrapping_add(self.border_height.wrapping_mul(2));
        let (width, height, offset_main) = (XYPosition::from(width), XYPosition::from(height), XYPosition::from(self.offset_main));
        let (vertical_offset, text_height) = (XYPosition::from(self.vertical_offset), XYPosition::from(text_height));
        let (left, right) = (pt.x - offset_main, pt.x + width - offset_main);
        if self.above {
            PRectangle::new(left, pt.y - vertical_offset - height, right, pt.y - vertical_offset)
        } else {
            PRectangle::new(left, pt.y + vertical_offset + text_height, right, pt.y + vertical_offset + text_height + height)
        }
    }

    /// The tip is over. Returns its window, if there is one, for the caller to destroy:
    /// destroying a window runs window procedures, which may ask for this tip again.
    #[must_use]
    pub fn call_tip_cancel(&mut self) -> Option<Rc<dyn Window>> {
        self.in_call_tip_mode = false;
        self.w_call_tip.created().then(|| Rc::clone(&self.w_call_tip))
    }

    /// Set a range of characters to be displayed in a highlight style.
    /// Commonly used to highlight the current parameter.
    pub fn set_highlight(&mut self, start: usize, end: usize) {
        // Avoid flashing by checking something has really changed
        if start != self.highlight.start || end != self.highlight.end {
            self.highlight = Chunk { start, end: end.max(start) };
            if self.w_call_tip.created() {
                self.w_call_tip.invalidate_all();
            }
        }
    }

    /// Set the tab size in pixels for the call tip. 0 or -ve means no tab expand.
    /// This also enables the use of the StyleCallTip.
    pub fn set_tab_size(&mut self, tab_sz: i32) {
        self.tab_size = tab_sz;
        self.use_style_call_tip = true;
    }

    /// Set the calltip position, below the text by default or if above is false
    /// else above the text.
    pub fn set_position(&mut self, above_text: bool) {
        self.above = above_text;
    }

    /// Used to determine which STYLE_xxxx to use for call tip information.
    pub fn use_style_call_tip(&self) -> bool {
        self.use_style_call_tip
    }

    /// Modify foreground and background colours.
    pub fn set_fore_back(&mut self, fore: ColourRGBA, back: ColourRGBA) {
        self.colour_bg = back;
        self.colour_un_sel = fore;
    }
}

impl Drop for CallTip {
    fn drop(&mut self) {
        self.w_call_tip.destroy();
    }
}
