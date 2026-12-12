// Rust port of the messages of Scintilla's Editor.cxx for the selection and the caret,
// the commands that move them, scrolling, and places in the window.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::super::params::Params;
use super::super::{AddNumber, CaretPolicies, CaretPolicySlop, Editor, EditorResult, LineDocSub, Message, VisiblePolicySlop};
use super::Reply::{self, Done, Elsewhere, Value};
use crate::sci::geometry::trunc_i32;
use crate::sci::scintilla_types::{CaretPolicy, CaretSticky, MultiPaste, SelectionMode, Update, VirtualSpace, VisiblePolicy};
use crate::sci::selection::{SelTypes, SelectionPosition, SelectionRange, SelectionSegment};
use crate::sci::{Line, INVALID_POSITION};

impl Editor {
    /// `SetSelectionMode`.
    fn change_selection_mode(&self, mode: SelectionMode, set_move_extends: bool) {
        let new_sel_type = match mode {
            SelectionMode::Rectangle => SelTypes::Rectangle,
            SelectionMode::Lines => SelTypes::Lines,
            SelectionMode::Thin => SelTypes::Thin,
            _ => SelTypes::Stream,
        };
        let range_main = self.range_main();
        {
            let sel = &mut self.model_mut().sel;
            if set_move_extends {
                sel.set_move_extends(!sel.move_extends() || sel.sel_type != new_sel_type);
            }
            sel.sel_type = new_sel_type;
            if new_sel_type == SelTypes::Rectangle {
                *sel.rectangular() = range_main; // adjust current selection
            }
        }
        if new_sel_type == SelTypes::Lines {
            self.set_selection(range_main.caret, range_main.anchor); // adjust current selection
        }
        self.invalidate_whole_selection();
    }

    /// `SetSelectionNMessage`.
    fn change_selection_n(&self, message: Message, p: Params) {
        if p.w >= self.selection_count() {
            return;
        }
        let invalidate = || {
            let range = self.range(p.w);
            self.invalidate_range(range.start().position(), range.end().position());
        };
        invalidate();
        self.with_range(p.w, |range| match message {
            Message::SetSelectionNCaret => range.caret.set_position(p.l),
            Message::SetSelectionNAnchor => range.anchor.set_position(p.l),
            Message::SetSelectionNCaretVirtualSpace => range.caret.set_virtual_space(p.l),
            Message::SetSelectionNAnchorVirtualSpace => range.anchor.set_virtual_space(p.l),
            Message::SetSelectionNStart => range.start_set(SelectionPosition::at(p.l)),
            _ => range.end_set(SelectionPosition::at(p.l)),
        });
        invalidate();
        self.container_needs_update(Update::Selection);
    }

    /// Changes the caret or the anchor of the rectangular selection.
    fn change_rectangular(&self, change: impl FnOnce(&mut SelectionRange)) {
        change(self.model_mut().sel.rectangular());
        self.set_rectangular_range();
        self.redraw();
    }

    /// The same after making the selection rectangular.
    fn make_rectangular(&self, change: impl FnOnce(&mut SelectionRange)) {
        {
            let sel = &mut self.model_mut().sel;
            if !sel.is_rectangular() {
                sel.clear();
            }
            sel.sel_type = SelTypes::Rectangle;
        }
        self.change_rectangular(change);
    }

    fn selection_changed_by_message(&self) {
        self.container_needs_update(Update::Selection);
        self.redraw();
    }

    /// The part of a line in the selection, invalid when there is none.
    fn selection_in_line(&self, line: Line) -> SelectionSegment {
        let doc = self.doc();
        let segment_line = SelectionSegment::from_positions(doc.line_start(line), doc.line_end(line));
        let portions = self.model().sel.ranges_copy().into_iter().map(|range| range.intersect(segment_line));
        portions.into_iter().find(|portion| portion.start.is_valid()).unwrap_or_else(|| SelectionSegment::from_positions(INVALID_POSITION, INVALID_POSITION))
    }

    pub(super) unsafe fn selection_message(&self, message: Message, p: Params) -> EditorResult<Reply> {
        if super::super::commands::is_key_command(message) {
            return Ok(Reply::int(self.key_command(message)?));
        }
        Ok(match message {
            // The main selection
            Message::SetSel => {
                let end = if p.l < 0 { self.doc().length() } else { p.l };
                let start = if p.position() < 0 { end } else { p.position() }; // Remove selection
                self.invalidate_selection(SelectionRange::from_positions(start, end), false);
                {
                    let sel = &mut self.model_mut().sel;
                    sel.clear();
                    sel.sel_type = SelTypes::Stream;
                }
                self.set_selection(end, start);
                self.ensure_caret_visible();
                Done
            }
            Message::SetCurrentPos => {
                if self.model().sel.is_rectangular() {
                    self.change_rectangular(|range| range.caret.set_position(p.position()));
                } else {
                    self.set_selection(p.position(), self.range_main().anchor.position());
                }
                Done
            }
            Message::GetCurrentPos => {
                let sel = &self.model().sel;
                Value(if sel.is_rectangular() { sel.rectangular_copy().caret.position() } else { sel.main_caret() })
            }
            Message::SetAnchor => {
                if self.model().sel.is_rectangular() {
                    self.change_rectangular(|range| range.anchor.set_position(p.position()));
                } else {
                    self.set_selection(self.current_position(), p.position());
                }
                Done
            }
            Message::GetAnchor => {
                let sel = &self.model().sel;
                Value(if sel.is_rectangular() { sel.rectangular_copy().anchor.position() } else { sel.main_anchor() })
            }
            Message::SetSelectionStart => {
                self.set_selection(self.current_position().max(p.position()), p.position());
                Done
            }
            Message::GetSelectionStart => Value(self.model().sel.limits_for_rectangular_else_main().start.position()),
            Message::SetSelectionEnd => {
                self.set_selection(p.position(), self.range_main().anchor.position().min(p.position()));
                Done
            }
            Message::GetSelectionEnd => Value(self.model().sel.limits_for_rectangular_else_main().end.position()),
            Message::SetEmptySelection => {
                self.set_empty_selection(p.position());
                Done
            }
            Message::SelectAll => {
                self.select_all();
                Done
            }
            Message::GotoLine => {
                self.go_to_line(p.line());
                Done
            }
            Message::GotoPos => {
                self.set_empty_selection(p.position());
                self.ensure_caret_visible();
                Done
            }
            Message::SwapMainAnchorCaret => {
                self.invalidate_selection(self.range_main(), false);
                self.model_mut().sel.range_main_mut().swap();
                Done
            }
            Message::MoveCaretInsideView => {
                self.move_caret_inside_view(true);
                Done
            }
            Message::MoveSelectedLinesUp => {
                self.move_selected_lines(-1)?;
                Done
            }
            Message::MoveSelectedLinesDown => {
                self.move_selected_lines(1)?;
                Done
            }

            // Its mode
            Message::SelectionIsRectangle => Reply::flag(self.model().sel.sel_type == SelTypes::Rectangle),
            Message::SetSelectionMode => {
                self.change_selection_mode(SelectionMode(p.w_int()), true);
                Done
            }
            Message::ChangeSelectionMode => {
                self.change_selection_mode(SelectionMode(p.w_int()), false);
                Done
            }
            Message::GetSelectionMode => Reply::int(
                match self.model().sel.sel_type {
                    SelTypes::Rectangle => SelectionMode::Rectangle,
                    SelTypes::Lines => SelectionMode::Lines,
                    SelTypes::Thin => SelectionMode::Thin,
                    SelTypes::None | SelTypes::Stream => SelectionMode::Stream,
                }
                .0,
            ),
            Message::SetMoveExtendsSelection => {
                self.model_mut().sel.set_move_extends(p.w_true());
                Done
            }
            Message::GetMoveExtendsSelection => Reply::flag(self.model().sel.move_extends()),
            Message::GetLineSelStartPosition => Value(self.selection_in_line(p.line()).start.position()),
            Message::GetLineSelEndPosition => Value(self.selection_in_line(p.line()).end.position()),
            Message::SetMouseSelectionRectangularSwitch => {
                self.mouse_selection_rectangular_switch.set(p.w_true());
                Done
            }
            Message::GetMouseSelectionRectangularSwitch => Reply::flag(self.mouse_selection_rectangular_switch.get()),
            Message::SetVirtualSpaceOptions => {
                self.virtual_space_options.set(VirtualSpace(p.w_int()));
                Done
            }
            Message::GetVirtualSpaceOptions => Reply::int(self.virtual_space_options.get().0),

            // Multiple selections
            Message::SetMultipleSelection => {
                self.multiple_selection.set(p.w_true());
                self.invalidate_caret();
                Done
            }
            Message::GetMultipleSelection => Reply::flag(self.multiple_selection.get()),
            Message::SetAdditionalSelectionTyping => {
                self.additional_selection_typing.set(p.w_true());
                self.invalidate_caret();
                Done
            }
            Message::GetAdditionalSelectionTyping => Reply::flag(self.additional_selection_typing.get()),
            Message::SetMultiPaste => {
                self.multi_paste_mode.set(MultiPaste(p.w_int()));
                Done
            }
            Message::GetMultiPaste => Reply::int(self.multi_paste_mode.get().0),
            Message::SetAdditionalCaretsBlink => {
                self.view_mut().additional_carets_blink = p.w_true();
                self.invalidate_caret();
                Done
            }
            Message::GetAdditionalCaretsBlink => Reply::flag(self.view().additional_carets_blink),
            Message::SetAdditionalCaretsVisible => {
                self.view_mut().additional_carets_visible = p.w_true();
                self.invalidate_caret();
                Done
            }
            Message::GetAdditionalCaretsVisible => Reply::flag(self.view().additional_carets_visible),
            Message::GetSelections => Value(self.selection_count() as isize),
            Message::GetSelectionEmpty => Reply::flag(self.selection_empty()),
            Message::ClearSelections => {
                self.model_mut().sel.clear();
                self.selection_changed_by_message();
                Done
            }
            Message::SetSelection => {
                self.model_mut().sel.set_selection(SelectionRange::from_positions(p.position(), p.l));
                self.redraw();
                Done
            }
            Message::AddSelection => {
                self.model_mut().sel.add_selection(SelectionRange::from_positions(p.position(), p.l));
                self.selection_changed_by_message();
                Done
            }
            Message::SelectionFromPoint => Value(self.selection_from_point(self.point_from_parameters(p)).map_or(-1, |r| r as isize)),
            Message::DropSelectionN => {
                self.drop_selection(p.w);
                Done
            }
            Message::SetMainSelection => {
                // The original then uses a range outside its array when there are not as many
                if p.w < self.model().sel.count() {
                    self.model_mut().sel.set_main(p.w);
                }
                self.selection_changed_by_message();
                Done
            }
            Message::GetMainSelection => Value(self.model().sel.main() as isize),
            Message::SetSelectionNCaret
            | Message::SetSelectionNAnchor
            | Message::SetSelectionNCaretVirtualSpace
            | Message::SetSelectionNAnchorVirtualSpace
            | Message::SetSelectionNStart
            | Message::SetSelectionNEnd => {
                self.change_selection_n(message, p);
                Done
            }
            Message::GetSelectionNCaret => Value(self.range(p.w).caret.position()),
            Message::GetSelectionNAnchor => Value(self.range(p.w).anchor.position()),
            Message::GetSelectionNCaretVirtualSpace => Value(self.range(p.w).caret.virtual_space()),
            Message::GetSelectionNAnchorVirtualSpace => Value(self.range(p.w).anchor.virtual_space()),
            Message::GetSelectionNStart => Value(self.range(p.w).start().position()),
            Message::GetSelectionNStartVirtualSpace => Value(self.range(p.w).start().virtual_space()),
            Message::GetSelectionNEnd => Value(self.range(p.w).end().position()),
            Message::GetSelectionNEndVirtualSpace => Value(self.range(p.w).end().virtual_space()),
            Message::RotateSelection => {
                self.model_mut().sel.rotate_main();
                self.invalidate_whole_selection();
                Done
            }
            Message::MultipleSelectAddNext => {
                self.multiple_select_add(AddNumber::One)?;
                Done
            }
            Message::MultipleSelectAddEach => {
                self.multiple_select_add(AddNumber::Each)?;
                Done
            }
            Message::SetSelectionSerialized => {
                // SAFETY: null or text with a NUL.
                if let Some(text) = unsafe { p.text() } {
                    self.set_selection_from_serialized(text)?;
                }
                Done
            }
            Message::GetSelectionSerialized => {
                let serialized = self.model().sel.to_string();
                // SAFETY: null or a buffer for the text.
                Value(unsafe { p.write_bytes(serialized.as_bytes()) })
            }

            // The rectangular selection
            Message::SetRectangularSelectionCaret => {
                self.make_rectangular(|range| range.caret.set_position(p.position()));
                Done
            }
            Message::GetRectangularSelectionCaret => Value(self.model().sel.rectangular_copy().caret.position()),
            Message::SetRectangularSelectionAnchor => {
                self.make_rectangular(|range| range.anchor.set_position(p.position()));
                Done
            }
            Message::GetRectangularSelectionAnchor => Value(self.model().sel.rectangular_copy().anchor.position()),
            Message::SetRectangularSelectionCaretVirtualSpace => {
                self.make_rectangular(|range| range.caret.set_virtual_space(p.position()));
                Done
            }
            Message::GetRectangularSelectionCaretVirtualSpace => Value(self.model().sel.rectangular_copy().caret.virtual_space()),
            Message::SetRectangularSelectionAnchorVirtualSpace => {
                self.make_rectangular(|range| range.anchor.set_virtual_space(p.position()));
                Done
            }
            Message::GetRectangularSelectionAnchorVirtualSpace => Value(self.model().sel.rectangular_copy().anchor.virtual_space()),

            // The caret
            Message::SetCaretPeriod => {
                self.caret_set_period(p.w_int());
                Done
            }
            Message::GetCaretPeriod => Reply::int(self.model().caret.period),
            Message::ChooseCaretX => {
                self.set_last_x_chosen();
                Done
            }
            Message::SetCaretSticky => {
                if CaretSticky(p.w_int()) <= CaretSticky::WhiteSpace {
                    self.caret_sticky.set(CaretSticky(p.w_int()));
                }
                Done
            }
            Message::GetCaretSticky => Reply::int(self.caret_sticky.get().0),
            Message::ToggleCaretSticky => {
                self.caret_sticky.set(if self.caret_sticky.get() == CaretSticky::Off { CaretSticky::On } else { CaretSticky::Off });
                Done
            }
            Message::SetOvertype => {
                if self.model().in_overstrike != p.w_true() {
                    self.model_mut().in_overstrike = p.w_true();
                    self.container_needs_update(Update::Selection);
                    self.show_caret_at_current_position();
                    self.set_idle(true);
                }
                Done
            }
            Message::GetOvertype => Reply::flag(self.model().in_overstrike),
            Message::SetXCaretPolicy => {
                let x = CaretPolicySlop { policy: CaretPolicy(p.w_int()), slop: p.l_int() };
                self.caret_policies.set(CaretPolicies { x, ..self.caret_policies.get() });
                Done
            }
            Message::SetYCaretPolicy => {
                let y = CaretPolicySlop { policy: CaretPolicy(p.w_int()), slop: p.l_int() };
                self.caret_policies.set(CaretPolicies { y, ..self.caret_policies.get() });
                Done
            }

            // Scrolling
            Message::SetVisiblePolicy => {
                self.visible_policy.set(VisiblePolicySlop { policy: VisiblePolicy(p.w_int()), slop: p.l_int() });
                Done
            }
            Message::VerticalCentreCaret => {
                self.vertical_centre_caret();
                Done
            }
            Message::GetFirstVisibleLine => Value(self.top_line.get()),
            Message::SetFirstVisibleLine => {
                self.scroll_to(p.line(), true);
                Done
            }
            Message::LineScroll => {
                self.scroll_to(self.top_line.get().wrapping_add(p.l), true);
                let columns = trunc_i32(f64::from(p.w_int()) * self.vs().space_width);
                let x_pos = self.model().x_offset.wrapping_add(columns);
                self.horizontal_scroll_to(x_pos);
                Value(1)
            }
            Message::ScrollVertical => {
                self.scroll_to_after_wrap.set(self.wrapping().then_some(LineDocSub { line_doc: p.line(), sub_line: p.l }));
                let line = self.model().pcs.display_from_doc_sub(p.line(), p.l);
                self.scroll_to(line, true);
                Done
            }
            Message::SetXOffset => {
                self.model_mut().x_offset = p.w_int();
                self.container_needs_update(Update::HScroll);
                self.set_horizontal_scroll_pos();
                self.redraw();
                Done
            }
            Message::GetXOffset => Reply::int(self.model().x_offset),
            Message::ScrollCaret => {
                self.ensure_caret_visible();
                Done
            }
            Message::ScrollRange => {
                self.scroll_range(SelectionRange::from_positions(p.position(), p.l));
                Done
            }
            Message::LinesOnScreen => Value(self.lines_on_screen()),

            // Places in the window
            Message::PointXFromPosition => {
                if p.l < 0 {
                    return Ok(Value(0));
                }
                let pt = self.location_from_position(p.l);
                let vs = self.vs();
                // Convert to view-relative
                Reply::int(trunc_i32(pt.x).wrapping_sub(vs.text_start).wrapping_add(vs.fixed_column_width))
            }
            Message::PointYFromPosition => Reply::int(if p.l < 0 { 0 } else { trunc_i32(self.location_from_position(p.l).y) }),
            Message::PositionFromPoint => Value(self.position_from_location(self.point_from_parameters(p), false, false)),
            Message::PositionFromPointClose => Value(self.position_from_location(self.point_from_parameters(p), true, false)),
            Message::CharPositionFromPoint => Value(self.position_from_location(self.point_from_parameters(p), false, true)),
            Message::CharPositionFromPointClose => Value(self.position_from_location(self.point_from_parameters(p), true, true)),
            _ => Elsewhere,
        })
    }
}
