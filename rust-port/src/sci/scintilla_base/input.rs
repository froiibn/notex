// Rust port of how Scintilla's ScintillaBase.cxx takes keys, characters, clicks, menu
// commands and text from an input method.
// Copyright 1998-2003 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::{ScintillaBase, IDCMD_COPY, IDCMD_CUT, IDCMD_DELETE, IDCMD_PASTE, IDCMD_REDO, IDCMD_SELECT_ALL, IDCMD_UNDO};
use crate::sci::editor::{EditorResult, Message};
use crate::sci::geometry::Point;
use crate::sci::scintilla_types::{indicator_numbers, CharacterSource, CompletionMethods, PopUp};
use crate::sci::selection::SelectionRange;
use crate::sci::Position;

impl ScintillaBase {
    pub fn base_insert_character(&self, sv: &[u8], char_source: CharacterSource) -> EditorResult {
        let first = sv.first().copied().unwrap_or(0);
        let ac_active = self.ac.active();
        let is_fill_up = ac_active && self.ac.is_fill_up_char(first);
        if !is_fill_up {
            self.editor.base_insert_character(sv, char_source)?;
        }
        if ac_active && self.ac.active() {
            // if it was and still is active
            self.auto_complete_character_added(first)?;
            // For fill ups add the character after the autocompletion has
            // triggered so containers see the key so can display a calltip.
            if is_fill_up {
                self.editor.base_insert_character(sv, char_source)?;
            }
        }
        Ok(())
    }

    /// A command of the context menu, or of a child window, for which there is nothing to
    /// do.
    pub fn command(&self, cmd_id: i32) -> EditorResult {
        let message = match cmd_id {
            IDCMD_UNDO => Message::Undo,
            IDCMD_REDO => Message::Redo,
            IDCMD_CUT => Message::Cut,
            IDCMD_COPY => Message::Copy,
            IDCMD_PASTE => Message::Paste,
            IDCMD_DELETE => Message::Clear,
            IDCMD_SELECT_ALL => Message::SelectAll,
            _ => return Ok(()),
        };
        self.simple_message(message)?;
        Ok(())
    }

    /// Sends a message that has no parameters to the top layer.
    fn simple_message(&self, message: Message) -> EditorResult<isize> {
        // SAFETY: none of the parameters is an address.
        unsafe { self.wnd_proc(message, 0, 0) }
    }

    pub fn base_key_command(&self, message: Message) -> EditorResult<i32> {
        // Most key commands cancel autocompletion mode
        if self.ac.active() {
            match message {
                // Except for these
                Message::LineDown => self.auto_complete_move(1),
                Message::LineUp => self.auto_complete_move(-1),
                Message::PageDown => self.auto_complete_move(self.ac.lb.get_visible_rows()),
                Message::PageUp => self.auto_complete_move(self.ac.lb.get_visible_rows().wrapping_neg()),
                Message::VCHome => self.auto_complete_move(-5000),
                Message::LineEnd => self.auto_complete_move(5000),
                Message::DeleteBack | Message::DeleteBackNotLine => {
                    self.del_char_back(message == Message::DeleteBack)?;
                    self.auto_complete_character_deleted();
                    self.ensure_caret_visible();
                }
                Message::Tab => self.auto_complete_completed(0, CompletionMethods::Tab)?,
                Message::NewLine => self.auto_complete_completed(0, CompletionMethods::Newline)?,
                _ => {
                    self.auto_complete_cancel();
                    return self.key_command_without_list(message);
                }
            }
            return Ok(0);
        }
        self.key_command_without_list(message)
    }

    fn key_command_without_list(&self, message: Message) -> EditorResult<i32> {
        if self.ct().in_call_tip_mode {
            let deletes = matches!(message, Message::DeleteBack | Message::DeleteBackNotLine);
            let keeps_tip = deletes
                || matches!(message, Message::CharLeft | Message::CharLeftExtend | Message::CharRight | Message::CharRightExtend | Message::EditToggleOvertype);
            let pos_start = self.ct().pos_start_call_tip;
            if !keeps_tip || (deletes && self.model().sel.main_caret() <= pos_start) {
                self.call_tip_cancel();
            }
        }
        self.editor.base_key_command(message)
    }

    /// Move carets relatively by bytes.
    pub fn move_ime_carets(&self, offset: Position) {
        let sel = &mut self.model_mut().sel;
        for r in 0..sel.count() {
            let position_insert = sel.range(r).start().position();
            *sel.range_mut(r) = SelectionRange::at(position_insert + offset);
        }
    }

    /// Emulate the visual style of IME characters with indicators.
    /// Draw an indicator on the character before caret by the character bytes of len
    /// so it should be called after `insert_character`.
    /// It does not affect caret positions.
    pub fn draw_ime_indicator(&self, indicator: i32, len: Position) {
        if !(indicator_numbers::CONTAINER as i32..=indicator_numbers::MAX as i32).contains(&indicator) {
            return;
        }
        self.doc().decoration_set_current_indicator(indicator);
        let mut r = 0;
        while r < self.selection_count() {
            let position_insert = self.range(r).start().position();
            self.doc().decoration_fill_range(position_insert - len, 1, len);
            r += 1;
        }
    }

    pub fn should_display_popup(&self, pt_in_window_coordinates: Point) -> bool {
        let display = self.display_popup_menu.get();
        display == PopUp::All || (display == PopUp::Text && !self.point_in_sel_margin(pt_in_window_coordinates))
    }

    pub fn context_menu(&self, pt: Point) -> EditorResult {
        if self.display_popup_menu.get() == PopUp::Never {
            return Ok(());
        }
        let selected = || !self.model().sel.empty();
        let writable = self.simple_message(Message::GetReadOnly)? == 0;
        self.popup.create_pop_up();
        self.add_to_pop_up("Undo", IDCMD_UNDO, writable && self.doc().can_undo());
        self.add_to_pop_up("Redo", IDCMD_REDO, writable && self.doc().can_redo());
        self.add_to_pop_up("", 0, true);
        self.add_to_pop_up("Cut", IDCMD_CUT, writable && selected());
        self.add_to_pop_up("Copy", IDCMD_COPY, selected());
        self.add_to_pop_up("Paste", IDCMD_PASTE, writable && self.simple_message(Message::CanPaste)? != 0);
        self.add_to_pop_up("Delete", IDCMD_DELETE, writable && selected());
        self.add_to_pop_up("", 0, true);
        self.add_to_pop_up("Select All", IDCMD_SELECT_ALL, true);
        self.popup.show(pt, &*self.w_main);
        Ok(())
    }

    pub fn base_cancel_modes(&self) {
        self.auto_complete_cancel();
        self.call_tip_cancel();
        self.editor.base_cancel_modes();
    }

    pub fn base_button_down_with_modifiers(&self, pt: Point, cur_time: u32, modifiers: i32) {
        self.cancel_modes();
        self.editor.base_button_down_with_modifiers(pt, cur_time, modifiers);
    }

    pub fn base_right_button_down_with_modifiers(&self, pt: Point, cur_time: u32, modifiers: i32) {
        self.cancel_modes();
        self.editor.base_right_button_down_with_modifiers(pt, cur_time, modifiers);
    }
}
