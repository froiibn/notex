// Rust port of the scrolling and caret display of Scintilla's Editor.cxx.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::{lend, CaretPolicies, CaretPolicySlop, DragDrop, Editor, PaintState, TickReason, TICKER_TOLERANCE_FRACTION};
use crate::sci::edit_view::ModelView;
use crate::sci::geometry::{trunc_i32, PRectangle, Point};
use crate::sci::scintilla_types::{CaretPolicy, Update};
use crate::sci::selection::{SelTypes, SelectionRange};
use crate::sci::{Line, Position};

/// Which directions to scroll in, and whether to keep the margin the policy asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XYScrollOptions {
    pub use_margin: bool,
    pub vertical: bool,
    pub horizontal: bool,
}

impl XYScrollOptions {
    pub const ALL: Self = Self { use_margin: true, vertical: true, horizontal: true };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XYScrollPosition {
    pub x_offset: i32,
    pub top_line: Line,
}

/// A caret policy taken apart.
struct Policy {
    slop: bool,
    strict: bool,
    jump: bool,
    even: bool,
}

impl From<CaretPolicySlop> for Policy {
    fn from(policy: CaretPolicySlop) -> Self {
        Self {
            slop: policy.policy.has(CaretPolicy::Slop),
            strict: policy.policy.has(CaretPolicy::Strict),
            jump: policy.policy.has(CaretPolicy::Jumps),
            even: policy.policy.has(CaretPolicy::Even),
        }
    }
}

impl Editor {
    pub fn scroll_to(&self, line: Line, move_thumb: bool) {
        let top_line_new = line.clamp(0, self.max_scroll_pos());
        if top_line_new == self.top_line.get() {
            return;
        }
        // Try to optimise small scrolls
        let lines_to_move = self.top_line.get() - top_line_new;
        let perform_blit = lines_to_move.abs() <= 10 && self.paint_state.get() == PaintState::NotPainting;
        self.will_redraw_all.set(!perform_blit);
        self.set_top_line(top_line_new);
        // Optimize by styling the view as this will invalidate any needed area
        // which could abort the initial paint if discovered later.
        self.style_area_bounded(self.get_client_rectangle(), true);
        // Perform redraw rather than scroll if many lines would be redrawn anyway.
        if perform_blit {
            self.scroll_text(lines_to_move);
        } else {
            self.redraw();
        }
        self.will_redraw_all.set(false);
        if move_thumb {
            self.set_vertical_scroll_pos();
        }
    }

    pub fn base_scroll_text(&self, _lines_to_move: Line) {
        self.redraw();
    }

    pub fn horizontal_scroll_to(&self, x_pos: i32) {
        let x_pos = x_pos.max(0);
        if !self.wrapping() && self.model().x_offset != x_pos {
            self.model_mut().x_offset = x_pos;
            self.container_needs_update(Update::HScroll);
            self.set_horizontal_scroll_pos();
            self.redraw_rect(self.get_client_rectangle());
        }
    }

    pub fn vertical_centre_caret(&self) {
        let line_display = {
            let model = self.model();
            let caret = if model.sel.is_rectangular() { model.sel.rectangular_copy().caret.position() } else { model.sel.main_caret() };
            model.pcs.display_from_doc(model.pdoc().sci_line_from_position(caret))
        };
        let new_top = (line_display - self.lines_on_screen() / 2).clamp(0, self.max_scroll_pos());
        if self.top_line.get() != new_top {
            self.set_top_line(new_top);
            self.set_vertical_scroll_pos();
            self.redraw_rect(self.get_client_rectangle());
        }
    }

    pub fn move_caret_inside_view(&self, ensure_visible: bool) {
        let rc_client = self.get_text_rectangle();
        let pt = self.point_main_caret();
        let line_height = self.vs().line_height;
        let y = if pt.y < rc_client.top {
            trunc_i32(rc_client.top)
        } else if pt.y + f64::from(line_height) - 1.0 > rc_client.bottom {
            let y_of_last_line_fully_displayed = rc_client.top as Line + (self.lines_on_screen() - 1) * line_height as Line;
            trunc_i32(rc_client.top + y_of_last_line_fully_displayed as f64)
        } else {
            return;
        };
        let pt_new = Point::from_ints(self.last_x_chosen.get().wrapping_sub(self.model().x_offset), y);
        let new_pos = self.s_position_from_location(pt_new, false, false, self.user_virtual_space());
        self.move_position_to(new_pos, SelTypes::None, ensure_visible);
    }

    pub fn display_from_position(&self, pos: Position) -> Line {
        let mut surface = self.create_measurement_surface();
        let model = self.model();
        self.view_mut().display_from_position(lend(&mut surface), &ModelView::new(&model, self), pos, &self.vs())
    }

    /// Ensure the caret is reasonably visible in context.
    ///
    /// If slop is set, we can define a slop value.
    /// This value defines an unwanted zone (UZ) where the caret is... unwanted.
    /// This zone is defined as a number of pixels near the vertical margins,
    /// and as a number of lines near the horizontal margins.
    /// By keeping the caret away from the edges, it is seen within its context,
    /// so it is likely that the identifier that the caret is on can be completely seen,
    /// and that the current line is seen with some of the lines following it which are
    /// often dependent on that line.
    ///
    /// If strict is set, the policy is enforced... strictly.
    /// The caret is centred on the display if slop is not set,
    /// and cannot go in the UZ if slop is set.
    ///
    /// If jumps is set, the display is moved more energetically
    /// so the caret can move in the same direction longer before the policy is applied again.
    /// '3UZ' notation is used to indicate three time the size of the UZ as a distance to the margin.
    ///
    /// If even is not set, instead of having symmetrical UZs,
    /// the left and bottom UZs are extended up to right and top UZs respectively.
    /// This way, we favour the displaying of useful information: the beginning of lines,
    /// where most code reside, and the lines after the caret, eg. the body of a function.
    ///
    /// | slop | strict | jumps | even | Caret can go to the margin | When reaching limit (caret going out of visibility or going into the UZ) display is... |
    /// |------|--------|-------|------|----------------------------|-------|
    /// | 0 | 0 | 0 | 0 | Yes | moved to put caret on top/on right |
    /// | 0 | 0 | 0 | 1 | Yes | moved by one position |
    /// | 0 | 0 | 1 | 0 | Yes | moved to put caret on top/on right |
    /// | 0 | 0 | 1 | 1 | Yes | centred on the caret |
    /// | 0 | 1 | - | 0 | Caret is always on top/on right of display | - |
    /// | 0 | 1 | - | 1 | No, caret is always centred | - |
    /// | 1 | 0 | 0 | 0 | Yes | moved to put caret out of the asymmetrical UZ |
    /// | 1 | 0 | 0 | 1 | Yes | moved to put caret out of the UZ |
    /// | 1 | 0 | 1 | 0 | Yes | moved to put caret at 3UZ of the top or right margin |
    /// | 1 | 0 | 1 | 1 | Yes | moved to put caret at 3UZ of the margin |
    /// | 1 | 1 | - | 0 | Caret is always at UZ of top/right margin | - |
    /// | 1 | 1 | 0 | 1 | No, kept out of UZ | moved by one position |
    /// | 1 | 1 | 1 | 1 | No, kept out of UZ | moved to put caret at 3UZ of the margin |
    pub fn xy_scroll_to_make_visible(&self, range: SelectionRange, options: XYScrollOptions, policies: CaretPolicies) -> XYScrollPosition {
        let rc_client = self.get_text_rectangle();
        let pt_origin = self.get_visible_origin_in_main();
        let pt = self.location_from_position(range.caret) + pt_origin;
        let pt_anchor = self.location_from_position(range.anchor) + pt_origin;

        let mut new_xy = XYScrollPosition { x_offset: self.model().x_offset, top_line: self.top_line.get() };
        if rc_client.empty() {
            return new_xy;
        }

        let bottom_caret = pt.y + f64::from(self.vs().line_height) - 1.0;
        if options.vertical && (pt.y < rc_client.top || bottom_caret >= rc_client.bottom || policies.y.policy.has(CaretPolicy::Strict)) {
            new_xy.top_line = self.top_line_to_make_visible(range, options.use_margin, policies.y);
        }
        if options.horizontal && !self.wrapping() {
            let anchor_x = (range.caret != range.anchor).then_some(pt_anchor.x);
            new_xy.x_offset = self.x_offset_to_make_visible(pt.x, anchor_x, rc_client, options.use_margin, policies.x);
        }
        new_xy
    }

    /// The vertical positioning of `xy_scroll_to_make_visible`.
    fn top_line_to_make_visible(&self, range: SelectionRange, use_margin: bool, policy_slop: CaretPolicySlop) -> Line {
        let top_line = self.top_line.get();
        let mut new_top_line = top_line;
        let line_caret = self.display_from_position(range.caret.position());
        let lines_on_screen = self.lines_on_screen();
        let half_screen = (lines_on_screen - 1).max(2) / 2;
        let policy = Policy::from(policy_slop);
        let slop = policy_slop.slop;
        // Jumps multiply before the number is widened, as an int
        let jump_slop = || slop.wrapping_mul(3) as Line;

        // It should be possible to scroll the window to show the caret,
        // but this fails to remove the caret on GTK+
        if policy.slop {
            // A margin is defined
            if policy.strict {
                let mut y_margin_top = 0;
                let mut y_margin_bottom = 0;
                // In drag mode, avoid moves
                // otherwise, a double click will select several lines.
                if use_margin {
                    // y_margin_top must equal to caretYSlop, with a minimum of 1 and
                    // a maximum of slightly less than half the height of the text area.
                    y_margin_top = (slop as Line).clamp(1, half_screen);
                    y_margin_bottom = if policy.even { y_margin_top } else { lines_on_screen - y_margin_top - 1 };
                }
                let mut y_move_top = y_margin_top;
                let y_move_bottom = if policy.even {
                    if policy.jump {
                        y_move_top = jump_slop().clamp(1, half_screen);
                    }
                    y_move_top
                } else {
                    lines_on_screen - y_move_top - 1
                };
                if line_caret < top_line + y_margin_top {
                    // Caret goes too high
                    new_top_line = line_caret - y_move_top;
                } else if line_caret > top_line + lines_on_screen - 1 - y_margin_bottom {
                    // Caret goes too low
                    new_top_line = line_caret - lines_on_screen + 1 + y_move_bottom;
                }
            } else {
                // Not strict
                let y_move_top = if policy.jump { jump_slop() } else { slop as Line }.clamp(1, half_screen);
                let y_move_bottom = if policy.even { y_move_top } else { lines_on_screen - y_move_top - 1 };
                if line_caret < top_line {
                    // Caret goes too high
                    new_top_line = line_caret - y_move_top;
                } else if line_caret > top_line + lines_on_screen - 1 {
                    // Caret goes too low
                    new_top_line = line_caret - lines_on_screen + 1 + y_move_bottom;
                }
            }
        } else if !policy.strict && !policy.jump {
            // No slop, minimal move
            if line_caret < top_line {
                // Caret goes too high
                new_top_line = line_caret;
            } else if line_caret > top_line + lines_on_screen - 1 {
                // Caret goes too low
                new_top_line = if policy.even { line_caret - lines_on_screen + 1 } else { line_caret };
            }
        } else {
            // Strict or going out of display: centre caret or put it on top of display
            new_top_line = if policy.even { line_caret - half_screen } else { line_caret };
        }
        if range.caret != range.anchor {
            let line_anchor = self.display_from_position(range.anchor.position());
            new_top_line = if line_anchor < line_caret {
                // Shift up to show anchor or as much of range as possible
                new_top_line.min(line_anchor).max(line_caret - self.lines_on_screen())
            } else {
                // Shift down to show anchor or as much of range as possible
                new_top_line.max(line_anchor - self.lines_on_screen()).min(line_caret)
            };
        }
        new_top_line.clamp(0, self.max_scroll_pos())
    }

    /// The horizontal positioning of `xy_scroll_to_make_visible`. `x` is the caret's.
    fn x_offset_to_make_visible(&self, x: f64, anchor_x: Option<f64>, rc_client: PRectangle, use_margin: bool, policy_slop: CaretPolicySlop) -> i32 {
        let x_offset = self.model().x_offset;
        let mut new_x_offset = x_offset;
        let width = trunc_i32(rc_client.width());
        let half_screen = width.wrapping_sub(4).max(4) / 2;
        let policy = Policy::from(policy_slop);
        let slop = policy_slop.slop;

        if policy.slop {
            // A margin is defined
            if policy.strict {
                // In drag mode, avoid moves unless very near of the margin
                // otherwise, a simple click will select text.
                let mut x_margin_left = 2;
                let mut x_margin_right = 2;
                if use_margin {
                    // x_margin must equal to caretXSlop, with a minimum of 2 and
                    // a maximum of slightly less than half the width of the text area.
                    x_margin_right = slop.clamp(2, half_screen);
                    x_margin_left = if policy.even { x_margin_right } else { width - x_margin_right - 4 };
                }
                // Jump is used only in even mode
                let jump = (policy.jump && policy.even).then(|| slop.wrapping_mul(3).clamp(1, half_screen));
                let left = rc_client.left + f64::from(x_margin_left);
                let right = rc_client.right - f64::from(x_margin_right);
                // Without a jump, move just enough to allow to display the caret
                if x < left {
                    // Caret is on the left of the display
                    new_x_offset -= jump.unwrap_or_else(|| trunc_i32(left - x));
                } else if x >= right {
                    // Caret is on the right of the display
                    new_x_offset += jump.unwrap_or_else(|| trunc_i32(x - right + 1.0));
                }
            } else {
                // Not strict
                let x_move_right = if policy.jump { slop.wrapping_mul(3) } else { slop }.clamp(1, half_screen);
                let x_move_left = if policy.even { x_move_right } else { width - x_move_right - 4 };
                if x < rc_client.left {
                    // Caret is on the left of the display
                    new_x_offset -= x_move_left;
                } else if x >= rc_client.right {
                    // Caret is on the right of the display
                    new_x_offset += x_move_right;
                }
            }
        } else if policy.strict || (policy.jump && (x < rc_client.left || x >= rc_client.right)) {
            // No slop, strict or going out of display: centre caret or put it on right
            new_x_offset = new_x_offset.wrapping_add(if policy.even {
                trunc_i32(x - rc_client.left - f64::from(half_screen))
            } else {
                trunc_i32(x - rc_client.right + 1.0)
            });
        } else if x < rc_client.left {
            // Move just enough to allow to display the caret, which is on the left of the display
            if policy.even {
                new_x_offset = new_x_offset.wrapping_sub(trunc_i32(rc_client.left - x));
            } else {
                new_x_offset = new_x_offset.wrapping_add(trunc_i32(x - rc_client.right)).wrapping_add(1);
            }
        } else if x >= rc_client.right {
            // Caret is on the right of the display
            new_x_offset = new_x_offset.wrapping_add(trunc_i32(x - rc_client.right)).wrapping_add(1);
        }
        // In case of a jump (find result) largely out of display, adjust the offset to display the caret
        let x_in_document = x + f64::from(x_offset);
        if x_in_document < rc_client.left + f64::from(new_x_offset) {
            new_x_offset = trunc_i32(x_in_document - rc_client.left).wrapping_sub(2);
        } else if x_in_document >= rc_client.right + f64::from(new_x_offset) {
            new_x_offset = trunc_i32(x_in_document - rc_client.right).wrapping_add(2);
            let vs = self.vs();
            if vs.is_block_caret_style() || self.view().ime_caret_block_override {
                // Ensure we can see a good portion of the block caret
                new_x_offset = new_x_offset.wrapping_add(trunc_i32(vs.ave_char_width));
            }
        }
        if let Some(anchor_x) = anchor_x {
            let anchor_in_document = anchor_x + f64::from(x_offset);
            if anchor_x < x {
                // Shift to left to show anchor or as much of range as possible
                let max_offset = trunc_i32(anchor_in_document - rc_client.left).wrapping_sub(1);
                let min_offset = trunc_i32(x_in_document - rc_client.right).wrapping_add(1);
                new_x_offset = new_x_offset.min(max_offset).max(min_offset);
            } else {
                // Shift to right to show anchor or as much of range as possible
                let min_offset = trunc_i32(anchor_in_document - rc_client.right).wrapping_add(1);
                let max_offset = trunc_i32(x_in_document - rc_client.left).wrapping_sub(1);
                new_x_offset = new_x_offset.max(min_offset).min(max_offset);
            }
        }
        new_x_offset.max(0)
    }

    pub fn set_xy_scroll(&self, new_xy: XYScrollPosition) {
        if new_xy.top_line == self.top_line.get() && new_xy.x_offset == self.model().x_offset {
            return;
        }
        if new_xy.top_line != self.top_line.get() {
            self.set_top_line(new_xy.top_line);
            self.set_vertical_scroll_pos();
        }
        if new_xy.x_offset != self.model().x_offset {
            self.model_mut().x_offset = new_xy.x_offset;
            self.container_needs_update(Update::HScroll);
            if new_xy.x_offset > 0 {
                let rc_text = self.get_text_rectangle();
                let x_offset = self.model().x_offset;
                if self.horizontal_scroll_bar_visible.get() && rc_text.width() + f64::from(x_offset) > f64::from(self.scroll_width.get()) {
                    self.scroll_width.set(x_offset.wrapping_add(trunc_i32(rc_text.width())));
                    self.set_scroll_bars();
                }
            }
            self.set_horizontal_scroll_pos();
        }
        self.redraw();
        self.update_system_caret();
    }

    pub fn scroll_range(&self, range: SelectionRange) {
        let new_xy = self.xy_scroll_to_make_visible(range, XYScrollOptions::ALL, self.caret_policies.get());
        self.set_xy_scroll(new_xy);
    }

    /// `EnsureCaretVisible` with its default arguments.
    pub fn ensure_caret_visible(&self) {
        self.ensure_caret_visible_with(XYScrollOptions::ALL);
    }

    pub fn ensure_caret_visible_with(&self, options: XYScrollOptions) {
        let pos_drag = self.model().pos_drag;
        let caret = if pos_drag.is_valid() { pos_drag } else { self.range_main().caret };
        let new_xy = self.xy_scroll_to_make_visible(SelectionRange::single(caret), options, self.caret_policies.get());
        self.set_xy_scroll(new_xy);
    }

    // The caret

    fn start_caret_ticker(&self) {
        let period = self.model().caret.period;
        if period > 0 {
            self.fine_ticker_start(TickReason::Caret, period, period / TICKER_TOLERANCE_FRACTION);
        }
    }

    pub fn show_caret_at_current_position(&self) {
        let has_focus = self.model().has_focus;
        {
            let caret = &mut self.model_mut().caret;
            caret.active = has_focus;
            caret.on = has_focus;
        }
        self.fine_ticker_cancel(TickReason::Caret);
        if has_focus {
            self.start_caret_ticker();
        }
        self.invalidate_caret();
    }

    pub fn drop_caret(&self) {
        self.model_mut().caret.active = false;
        self.fine_ticker_cancel(TickReason::Caret);
        self.invalidate_caret();
    }

    pub fn caret_set_period(&self, period: i32) {
        if self.model().caret.period == period {
            return;
        }
        {
            let caret = &mut self.model_mut().caret;
            caret.period = period;
            caret.on = true;
        }
        self.fine_ticker_cancel(TickReason::Caret);
        if self.model().caret.active {
            self.start_caret_ticker();
        }
        self.invalidate_caret();
    }

    pub fn invalidate_caret(&self) {
        let pos_drag = self.model().pos_drag;
        if pos_drag.is_valid() {
            self.invalidate_range(pos_drag.position(), pos_drag.position() + 1);
        } else {
            let mut r = 0;
            while r < self.selection_count() {
                let caret = self.range(r).caret.position();
                self.invalidate_range(caret, caret + 1);
                r += 1;
            }
        }
        self.update_system_caret();
    }

    pub fn base_notify_caret_move(&self) {}

    pub fn base_update_system_caret(&self) {}

    pub(super) fn dragging(&self) -> bool {
        self.in_drag_drop.get() == DragDrop::Dragging
    }
}
