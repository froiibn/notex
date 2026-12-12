// Rust port of the keyboard commands of Scintilla's Editor.cxx.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::{CaseMapping, Editor, EditorResult, Message};
use crate::sci::scintilla_types::{CaretSticky, Update};
use crate::sci::selection::SelTypes;
use crate::sci::Position;

/// Whether a message is one of the commands that keys are for.
pub(super) fn is_key_command(message: Message) -> bool {
    matches!(
        message,
        Message::LineDown
            | Message::LineDownExtend
            | Message::ParaDown
            | Message::ParaDownExtend
            | Message::LineUp
            | Message::LineUpExtend
            | Message::ParaUp
            | Message::ParaUpExtend
            | Message::CharLeft
            | Message::CharLeftExtend
            | Message::CharRight
            | Message::CharRightExtend
            | Message::WordLeft
            | Message::WordLeftExtend
            | Message::WordRight
            | Message::WordRightExtend
            | Message::WordLeftEnd
            | Message::WordLeftEndExtend
            | Message::WordRightEnd
            | Message::WordRightEndExtend
            | Message::Home
            | Message::HomeExtend
            | Message::LineEnd
            | Message::LineEndExtend
            | Message::HomeWrap
            | Message::HomeWrapExtend
            | Message::LineEndWrap
            | Message::LineEndWrapExtend
            | Message::DocumentStart
            | Message::DocumentStartExtend
            | Message::DocumentEnd
            | Message::DocumentEndExtend
            | Message::ScrollToStart
            | Message::ScrollToEnd
            | Message::StutteredPageUp
            | Message::StutteredPageUpExtend
            | Message::StutteredPageDown
            | Message::StutteredPageDownExtend
            | Message::PageUp
            | Message::PageUpExtend
            | Message::PageDown
            | Message::PageDownExtend
            | Message::EditToggleOvertype
            | Message::Cancel
            | Message::DeleteBack
            | Message::Tab
            | Message::LineIndent
            | Message::BackTab
            | Message::LineDedent
            | Message::NewLine
            | Message::FormFeed
            | Message::VCHome
            | Message::VCHomeExtend
            | Message::VCHomeWrap
            | Message::VCHomeWrapExtend
            | Message::VCHomeDisplay
            | Message::VCHomeDisplayExtend
            | Message::ZoomIn
            | Message::ZoomOut
            | Message::DelWordLeft
            | Message::DelWordRight
            | Message::DelWordRightEnd
            | Message::DelLineLeft
            | Message::DelLineRight
            | Message::LineCopy
            | Message::LineCut
            | Message::LineDelete
            | Message::LineTranspose
            | Message::LineReverse
            | Message::LineDuplicate
            | Message::LowerCase
            | Message::UpperCase
            | Message::LineScrollDown
            | Message::LineScrollUp
            | Message::WordPartLeft
            | Message::WordPartLeftExtend
            | Message::WordPartRight
            | Message::WordPartRightExtend
            | Message::DeleteBackNotLine
            | Message::HomeDisplay
            | Message::HomeDisplayExtend
            | Message::LineEndDisplay
            | Message::LineEndDisplayExtend
            | Message::LineDownRectExtend
            | Message::LineUpRectExtend
            | Message::CharLeftRectExtend
            | Message::CharRightRectExtend
            | Message::HomeRectExtend
            | Message::VCHomeRectExtend
            | Message::LineEndRectExtend
            | Message::PageUpRectExtend
            | Message::PageDownRectExtend
            | Message::SelectionDuplicate
    )
}

impl Editor {
    /// The start of the first and the end of the last selected line.
    fn selected_lines(&self) -> (Position, Position) {
        let doc = self.doc();
        let line_start = doc.sci_line_from_position(self.selection_start().position());
        let line_end = doc.sci_line_from_position(self.selection_end().position());
        (doc.line_start(line_start), doc.line_start(line_end + 1))
    }

    fn set_zoom_level(&self, zoom_level: i32) {
        self.vs_mut().zoom_level = zoom_level;
        self.invalidate_style_redraw();
        self.notify_zoom();
    }

    fn delete_back(&self, allow_line_start_deletion: bool) -> EditorResult {
        self.del_char_back(allow_line_start_deletion)?;
        if matches!(self.caret_sticky.get(), CaretSticky::Off | CaretSticky::WhiteSpace) {
            self.set_last_x_chosen();
        }
        self.ensure_caret_visible();
        Ok(())
    }

    fn indent_command(&self, forwards: bool, line_indent: bool) -> EditorResult {
        self.indent(forwards, line_indent)?;
        let caret_sticky = self.caret_sticky.get();
        if caret_sticky == CaretSticky::Off || (!forwards && caret_sticky == CaretSticky::WhiteSpace) {
            self.set_last_x_chosen();
        }
        self.ensure_caret_visible();
        self.show_caret_at_current_position(); // Avoid blinking
        Ok(())
    }

    fn move_to(&self, position: Position, selt: SelTypes) {
        self.move_position_to(position, selt, true);
        self.set_last_x_chosen();
    }

    pub fn base_key_command(&self, message: Message) -> EditorResult<i32> {
        match message {
            Message::LineDown => self.cursor_up_or_down(1, SelTypes::None),
            Message::LineDownExtend => self.cursor_up_or_down(1, SelTypes::Stream),
            Message::LineDownRectExtend => self.cursor_up_or_down(1, SelTypes::Rectangle),
            Message::ParaDown => self.para_up_or_down(1, SelTypes::None),
            Message::ParaDownExtend => self.para_up_or_down(1, SelTypes::Stream),
            Message::LineScrollDown => {
                self.scroll_to(self.top_line.get() + 1, true);
                self.move_caret_inside_view(false);
            }
            Message::LineUp => self.cursor_up_or_down(-1, SelTypes::None),
            Message::LineUpExtend => self.cursor_up_or_down(-1, SelTypes::Stream),
            Message::LineUpRectExtend => self.cursor_up_or_down(-1, SelTypes::Rectangle),
            Message::ParaUp => self.para_up_or_down(-1, SelTypes::None),
            Message::ParaUpExtend => self.para_up_or_down(-1, SelTypes::Stream),
            Message::LineScrollUp => {
                self.scroll_to(self.top_line.get() - 1, true);
                self.move_caret_inside_view(false);
            }

            Message::CharLeft
            | Message::CharLeftExtend
            | Message::CharLeftRectExtend
            | Message::CharRight
            | Message::CharRightExtend
            | Message::CharRightRectExtend
            | Message::WordLeft
            | Message::WordLeftExtend
            | Message::WordRight
            | Message::WordRightExtend
            | Message::WordLeftEnd
            | Message::WordLeftEndExtend
            | Message::WordRightEnd
            | Message::WordRightEndExtend
            | Message::WordPartLeft
            | Message::WordPartLeftExtend
            | Message::WordPartRight
            | Message::WordPartRightExtend
            | Message::Home
            | Message::HomeExtend
            | Message::HomeRectExtend
            | Message::HomeDisplay
            | Message::HomeDisplayExtend
            | Message::HomeWrap
            | Message::HomeWrapExtend
            | Message::VCHome
            | Message::VCHomeExtend
            | Message::VCHomeRectExtend
            | Message::VCHomeDisplay
            | Message::VCHomeDisplayExtend
            | Message::VCHomeWrap
            | Message::VCHomeWrapExtend
            | Message::LineEnd
            | Message::LineEndExtend
            | Message::LineEndRectExtend
            | Message::LineEndDisplay
            | Message::LineEndDisplayExtend
            | Message::LineEndWrap
            | Message::LineEndWrapExtend => return Ok(self.horizontal_move(message)),

            Message::DocumentStart => self.move_to(0, SelTypes::None),
            Message::DocumentStartExtend => self.move_to(0, SelTypes::Stream),
            Message::DocumentEnd => self.move_to(self.doc().length(), SelTypes::None),
            Message::DocumentEndExtend => self.move_to(self.doc().length(), SelTypes::Stream),
            Message::StutteredPageUp => self.page_move(-1, SelTypes::None, true),
            Message::StutteredPageUpExtend => self.page_move(-1, SelTypes::Stream, true),
            Message::StutteredPageDown => self.page_move(1, SelTypes::None, true),
            Message::StutteredPageDownExtend => self.page_move(1, SelTypes::Stream, true),
            Message::PageUp => self.page_move(-1, SelTypes::None, false),
            Message::PageUpExtend => self.page_move(-1, SelTypes::Stream, false),
            Message::PageUpRectExtend => self.page_move(-1, SelTypes::Rectangle, false),
            Message::PageDown => self.page_move(1, SelTypes::None, false),
            Message::PageDownExtend => self.page_move(1, SelTypes::Stream, false),
            Message::PageDownRectExtend => self.page_move(1, SelTypes::Rectangle, false),
            Message::EditToggleOvertype => {
                {
                    let mut model = self.model_mut();
                    model.in_overstrike = !model.in_overstrike;
                }
                self.container_needs_update(Update::Selection);
                self.show_caret_at_current_position();
                self.set_idle(true);
            }
            Message::Cancel => {
                // Cancel any modes - handled in subclass
                // Also unselect text
                self.cancel_modes();
                if self.selection_count() > 1 && !self.model().sel.is_rectangular() {
                    // Drop additional selections
                    self.invalidate_whole_selection();
                    self.model_mut().sel.drop_additional_ranges();
                }
            }
            Message::DeleteBack => self.delete_back(true)?,
            Message::DeleteBackNotLine => self.delete_back(false)?,
            Message::Tab | Message::LineIndent => self.indent_command(true, message == Message::LineIndent)?,
            Message::BackTab | Message::LineDedent => self.indent_command(false, message == Message::LineDedent)?,
            Message::NewLine => self.new_line()?,
            Message::FormFeed => self.add_char(b'\x0c')?,
            Message::ZoomIn => {
                let zoom_level = self.vs().zoom_level;
                if zoom_level < 60 {
                    self.set_zoom_level(zoom_level + 1);
                }
            }
            Message::ZoomOut => {
                let zoom_level = self.vs().zoom_level;
                if zoom_level > -10 {
                    self.set_zoom_level(zoom_level - 1);
                }
            }

            Message::DelWordLeft | Message::DelWordRight | Message::DelWordRightEnd | Message::DelLineLeft | Message::DelLineRight => {
                return self.del_word_or_line(message);
            }

            Message::LineCopy => {
                let (start, end) = self.selected_lines();
                self.copy_range_to_clipboard(start, end);
            }
            Message::LineCut => {
                let (start, end) = self.selected_lines();
                self.set_selection(start, end);
                self.cut()?;
                self.set_last_x_chosen();
            }
            Message::LineDelete => self.line_delete(),
            Message::LineTranspose => self.line_transpose()?,
            Message::LineReverse => self.line_reverse()?,
            Message::LineDuplicate => self.duplicate(true)?,
            Message::SelectionDuplicate => self.duplicate(false)?,
            Message::LowerCase => self.change_case_of_selection(CaseMapping::Lower)?,
            Message::UpperCase => self.change_case_of_selection(CaseMapping::Upper)?,
            Message::ScrollToStart => self.scroll_to(0, true),
            Message::ScrollToEnd => self.scroll_to(self.max_scroll_pos(), true),
            _ => {}
        }
        Ok(0)
    }

    pub fn base_key_default(&self, _key: i32, _modifiers: i32) -> i32 {
        0
    }

    /// Runs the command of a key. Returns its result and whether there was one.
    pub fn key_down_with_modifiers(&self, key: i32, modifiers: i32) -> EditorResult<(i32, bool)> {
        self.dwell_end(false);
        let msg = self.kmap().find(key, modifiers);
        if msg != 0 {
            // SAFETY: a key command has no pointers, and the messages that take one accept
            // null as they do from any application.
            return Ok((unsafe { self.wnd_proc(Message(msg), 0, 0) }? as i32, true));
        }
        Ok((self.key_default(key, modifiers), false))
    }
}
