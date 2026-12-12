// Rust port of the notifications that Scintilla's Editor.cxx sends to the application.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::{Editor, Message, NotificationData};
use crate::sci::edit_model::change_history_option;
use crate::sci::geometry::{trunc_i32, Point};
use crate::sci::key_map::key_mod;

use crate::sci::per_line::level_is_header;
use crate::sci::scintilla_types::{AutomaticFold, CharacterSource, FoldAction, Notification, Update, MASK_FOLDERS};
use crate::sci::{Position, INVALID_POSITION};

/// Whether a message is for a macro. Others like display changes are left out. Also,
/// newlines are redundant with char insert messages.
fn is_macroable(message: Message) -> bool {
    matches!(
        message,
        Message::Cut
            | Message::Copy
            | Message::Paste
            | Message::Clear
            | Message::ReplaceSel
            | Message::AddText
            | Message::InsertText
            | Message::AppendText
            | Message::ClearAll
            | Message::SelectAll
            | Message::GotoLine
            | Message::GotoPos
            | Message::SearchAnchor
            | Message::SearchNext
            | Message::SearchPrev
            | Message::LineDown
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
            | Message::WordPartLeft
            | Message::WordPartLeftExtend
            | Message::WordPartRight
            | Message::WordPartRightExtend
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
            | Message::FormFeed
            | Message::VCHome
            | Message::VCHomeExtend
            | Message::VCHomeWrap
            | Message::VCHomeWrapExtend
            | Message::VCHomeDisplay
            | Message::VCHomeDisplayExtend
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
            | Message::DeleteBackNotLine
            | Message::HomeDisplay
            | Message::HomeDisplayExtend
            | Message::LineEndDisplay
            | Message::LineEndDisplayExtend
            | Message::SetSelectionMode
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
            | Message::CopyAllowLine
            | Message::CutAllowLine
            | Message::VerticalCentreCaret
            | Message::MoveSelectedLinesUp
            | Message::MoveSelectedLinesDown
            | Message::ScrollToStart
            | Message::ScrollToEnd
    )
}

/// What a notification about a place says.
fn at_position(code: Notification, position: Position, modifiers: i32) -> NotificationData {
    NotificationData { position, modifiers, ..NotificationData::new(code) }
}

impl Editor {
    pub fn base_notify_focus(&self, focus: bool) {
        self.notify_parent(NotificationData::new(if focus { Notification::FocusIn } else { Notification::FocusOut }));
    }

    pub fn base_set_ctrl_id(&self, identifier: i32) {
        self.ctrl_id.set(identifier);
    }

    pub fn base_get_ctrl_id(&self) -> i32 {
        self.ctrl_id.get()
    }

    pub fn base_notify_style_to_needed(&self, end_style_needed: Position) {
        self.notify_parent(at_position(Notification::StyleNeeded, end_style_needed, 0));
    }

    pub fn notify_char(&self, ch: i32, char_source: CharacterSource) {
        self.notify_parent(NotificationData { ch, character_source: char_source, ..NotificationData::new(Notification::CharAdded) });
    }

    pub fn notify_save_point(&self, is_save_point: bool) {
        if is_save_point && self.model().change_history_option != change_history_option::DISABLED {
            self.redraw();
        }
        self.notify_parent(NotificationData::new(if is_save_point { Notification::SavePointReached } else { Notification::SavePointLeft }));
    }

    pub fn notify_modify_attempt(&self) {
        self.notify_parent(NotificationData::new(Notification::ModifyAttemptRO));
    }

    pub fn base_notify_double_click(&self, pt: Point, modifiers: i32) {
        let line = self.line_from_location(pt);
        let position = self.position_from_location(pt, true, false);
        self.notify_parent(NotificationData { line, ..at_position(Notification::DoubleClick, position, modifiers) });
    }

    pub fn notify_hot_spot_double_clicked(&self, position: Position, modifiers: i32) {
        self.notify_parent(at_position(Notification::HotSpotDoubleClick, position, modifiers));
    }

    pub fn notify_hot_spot_clicked(&self, position: Position, modifiers: i32) {
        self.notify_parent(at_position(Notification::HotSpotClick, position, modifiers));
    }

    pub fn notify_hot_spot_release_click(&self, position: Position, modifiers: i32) {
        self.notify_parent(at_position(Notification::HotSpotReleaseClick, position, modifiers));
    }

    /// Whether there was anything to tell.
    pub fn notify_update_ui(&self) -> bool {
        let updated = self.need_update_ui.get();
        if updated == Update::None {
            return false;
        }
        self.notify_parent(NotificationData { updated, ..at_position(Notification::UpdateUI, self.update_text_start.get(), 0) });
        self.need_update_ui.set(Update::None);
        self.update_text_start.set(INVALID_POSITION);
        true
    }

    pub fn notify_painted(&self) {
        self.notify_parent(NotificationData::new(Notification::Painted));
    }

    pub fn notify_indicator_click(&self, click: bool, position: Position, modifiers: i32) {
        let mut doc = self.doc();
        let mask = doc.decorations.all_on_for(position);
        if (click && mask != 0) || doc.decorations.click_notified() {
            doc.decorations.set_click_notified(click);
            let code = if click { Notification::IndicatorClick } else { Notification::IndicatorRelease };
            self.notify_parent(at_position(code, position, modifiers));
        }
    }

    /// The sensitive margin at a point with the start of the line beside it and the
    /// margin's mask.
    fn sensitive_margin(&self, pt: Point) -> Option<(i32, Position, i32)> {
        let (margin, mask) = {
            let vs = self.vs();
            let margin = vs.margin_from_location(pt);
            let style = usize::try_from(margin).ok().and_then(|margin| vs.ms.get(margin))?;
            if !style.sensitive {
                return None;
            }
            (margin, style.mask)
        };
        Some((margin, self.doc().line_start(self.line_from_location(pt)), mask))
    }

    pub fn notify_margin_click(&self, pt: Point, modifiers: i32) -> bool {
        let Some((margin, position, mask)) = self.sensitive_margin(pt) else {
            return false;
        };
        if mask & MASK_FOLDERS != 0 && self.fold_automatic.get().has(AutomaticFold::Click) {
            self.fold_clicked(position, modifiers);
            return true;
        }
        self.notify_parent(NotificationData { margin, ..at_position(Notification::MarginClick, position, modifiers) });
        true
    }

    fn fold_clicked(&self, position: Position, modifiers: i32) {
        let ctrl = modifiers & key_mod::CTRL != 0;
        let shift = modifiers & key_mod::SHIFT != 0;
        let line_click = self.line_of(position);
        if shift && ctrl {
            self.fold_all(FoldAction::Toggle);
            return;
        }
        let level_click = self.doc().get_fold_level(line_click);
        if level_is_header(level_click) {
            if shift {
                // Ensure all children visible
                self.fold_expand(line_click, FoldAction::Expand, level_click);
            } else if ctrl {
                self.fold_expand(line_click, FoldAction::Toggle, level_click);
            } else {
                // Toggle this line
                self.fold_line(line_click, FoldAction::Toggle);
            }
        }
    }

    pub fn notify_margin_right_click(&self, pt: Point, modifiers: i32) -> bool {
        let Some((margin, position, _)) = self.sensitive_margin(pt) else {
            return false;
        };
        self.notify_parent(NotificationData { margin, ..at_position(Notification::MarginRightClick, position, modifiers) });
        true
    }

    pub fn notify_need_shown(&self, pos: Position, len: Position) {
        self.notify_parent(NotificationData { length: len, ..at_position(Notification::NeedShown, pos, 0) });
    }

    pub fn notify_dwelling(&self, pt: Point, state: bool) {
        let code = if state { Notification::DwellStart } else { Notification::DwellEnd };
        let position = self.position_from_location(pt, true, false);
        let x = trunc_i32(pt.x + f64::from(self.vs().external_margin_width()));
        self.notify_parent(NotificationData { x, y: trunc_i32(pt.y), ..at_position(code, position, 0) });
    }

    pub fn notify_zoom(&self) {
        self.notify_parent(NotificationData::new(Notification::Zoom));
    }

    pub fn notify_macro_record(&self, message: Message, w_param: usize, l_param: isize) {
        if is_macroable(message) {
            self.notify_parent(NotificationData { message, w_param, l_param, ..NotificationData::new(Notification::MacroRecord) });
        }
    }
}
