// Rust port of how Scintilla's ScintillaBase.cxx runs a completion list or a user list.
// Copyright 1998-2003 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use std::sync::Arc;

use super::{ScintillaBase, ID_AUTO_COMPLETE};
use crate::sci::document::{DocumentError, Status, UndoGroup};
use crate::sci::editor::{EditorResult, NotificationData};
use crate::sci::geometry::{lround, trunc_i32};
use crate::sci::platform_window::{IListBoxDelegate, ListBoxEvent, ListBoxEventType, ListOptions};
use crate::sci::scintilla_types::{flag_set, AutoCompleteOption, CompletionMethods, Element, MultiAutoComplete, Notification};
use crate::sci::selection::SelectionRange;
use crate::sci::surface::Font;
use crate::sci::view_style::STYLE_DEFAULT;
use crate::sci::Position;

/// `ch` as the original's `char` becomes an `int`.
fn character(ch: u8) -> i32 {
    i32::from(ch as i8)
}

/// The text an application reads from a notification.
fn terminated(text: &[u8]) -> Vec<u8> {
    [text, b"\0"].concat()
}

/// The text up to its first NUL, as the original's `c_str()` is read.
fn c_str(text: &[u8]) -> &[u8] {
    &text[..text.iter().position(|&ch| ch == 0).unwrap_or(text.len())]
}

impl IListBoxDelegate for ScintillaBase {
    /// A failure, as when there is no memory for the completion, is left for
    /// `SCI_GETSTATUS`. The original throws it through the list's window procedure.
    fn list_notify(&self, event: ListBoxEvent) {
        match event.event {
            ListBoxEventType::SelectionChange => self.auto_complete_selection(),
            ListBoxEventType::DoubleClick => {
                if let Err(error) = self.auto_complete_completed(0, CompletionMethods::DoubleClick) {
                    self.error_status.set(error.status());
                }
            }
        }
    }
}

impl ScintillaBase {
    pub(super) fn auto_complete_insert(&self, start_pos: Position, remove_len: Position, text: &[u8]) -> EditorResult {
        let _ug = UndoGroup::new(self.doc(), true);
        if self.multi_auto_c_mode.get() == MultiAutoComplete::Once {
            self.doc().delete_chars(start_pos, remove_len);
            let length_inserted = self.doc().insert_string(start_pos, text)?;
            self.set_empty_selection(start_pos + length_inserted);
            return Ok(());
        }
        // MultiAutoComplete::Each
        let mut r = 0;
        while r < self.selection_count() {
            if !self.selection_range_contains_protected(&self.range(r)) {
                let mut position_insert = self.realize_virtual_space(self.range(r).start())?.position();
                if position_insert - remove_len >= 0 {
                    position_insert -= remove_len;
                    self.doc().delete_chars(position_insert, remove_len);
                }
                let length_inserted = self.doc().insert_string(position_insert, text)?;
                if length_inserted > 0 {
                    self.set_range(r, SelectionRange::at(position_insert + length_inserted));
                }
                self.with_range(r, SelectionRange::clear_virtual_space);
            }
            r += 1;
        }
        Ok(())
    }

    /// The style of the completion list. The original uses any number an application sets
    /// as an index; one without a style is the default style here.
    fn auto_complete_style(&self) -> usize {
        let vs = self.vs();
        usize::try_from(vs.autoc_style).ok().filter(|&style| style < vs.styles.len()).unwrap_or(STYLE_DEFAULT)
    }

    fn auto_complete_font(&self) -> Option<Arc<dyn Font>> {
        self.vs().styles[self.auto_complete_style()].font.clone()
    }

    /// `list` is empty for null, except that null never chooses a single word.
    pub(super) fn auto_complete_start(&self, len_entered: Position, list: Option<&[u8]>) -> EditorResult {
        self.call_tip_cancel();

        if self.ac.choose_single.get() && self.list_type.get() == 0 {
            // A separator of NUL is found in every list, at its end
            let separator = self.ac.get_separator();
            if let Some(list) = list.filter(|list| separator != 0 && !list.contains(&separator)) {
                return self.auto_complete_single(len_entered, list);
            }
        }

        let options = {
            let vs = self.vs();
            ListOptions {
                fore: vs.element_colour(Element::List),
                back: vs.element_colour(Element::ListBack),
                fore_selected: vs.element_colour(Element::ListSelected),
                back_selected: vs.element_colour(Element::ListSelectedBack),
                options: self.ac.options.get(),
                image_scale: self.ac.image_scale.get(),
            }
        };

        let mut line_height = self.vs().line_height;
        if self.auto_complete_style() != STYLE_DEFAULT
            && let Some(mut surface_measure) = self.create_measurement_surface()
        {
            line_height = lround(surface_measure.height(self.auto_complete_font().as_deref()));
        }

        let location = self.point_main_caret();
        let caret = self.model().sel.main_caret();
        self.ac.start(&*self.w_main, ID_AUTO_COMPLETE, caret, location, len_entered, line_height, self.is_unicode_mode(), self.technology.get(), options);

        let rc_client = self.get_client_rectangle();
        let caret = self.model().sel.main_caret();
        let mut pt = self.location_from_position(caret.wrapping_sub(len_entered));
        let mut rc_popup_bounds = self.w_main.get_monitor_rect(pt);
        if rc_popup_bounds.height() == 0.0 {
            rc_popup_bounds = rc_client;
        }

        let mut height_lb = self.ac.height_lb_default.get();
        let mut width_lb = self.ac.width_lb_default.get();
        if pt.x >= rc_client.right - f64::from(width_lb) {
            let x_offset = f64::from(self.model().x_offset);
            self.horizontal_scroll_to(trunc_i32(x_offset + pt.x - rc_client.right + f64::from(width_lb)));
            self.redraw();
            pt = self.point_main_caret();
        }
        if self.w_margin.created() {
            pt = pt + self.get_visible_origin_in_main();
        }
        let mut rcac = rc_client;
        rcac.left = pt.x - f64::from(self.ac.lb.caret_from_edge());
        if pt.y >= rc_popup_bounds.bottom - f64::from(height_lb) && // Won't fit below.
            pt.y >= (rc_popup_bounds.bottom + rc_popup_bounds.top) / 2.0
        {
            // and there is more room above.
            rcac.top = pt.y - f64::from(height_lb);
            if rcac.top < rc_popup_bounds.top {
                height_lb = height_lb.wrapping_sub(trunc_i32(rc_popup_bounds.top - rcac.top));
                rcac.top = rc_popup_bounds.top;
            }
        } else {
            rcac.top = pt.y + f64::from(self.vs().line_height);
        }
        rcac.right = rcac.left + f64::from(width_lb);
        rcac.bottom = f64::from(trunc_i32(rcac.top).wrapping_add(height_lb).min(trunc_i32(rc_popup_bounds.bottom)));
        self.ac.lb.set_position_relative(rcac, &*self.w_main);
        self.ac.lb.set_font(self.auto_complete_font().as_deref());
        let ave_char_width = trunc_i32(self.vs().styles[self.auto_complete_style()].measurements.ave_char_width);
        self.ac.lb.set_average_char_width(ave_char_width);
        self.ac.lb.set_delegate(Some(self.list_delegate()));

        self.ac.set_list(list.unwrap_or_default());

        // Fiddle the position of the list so it is right next to the target and wide enough for all its strings
        let mut rc_list = self.ac.lb.get_desired_rect();
        let height_alloced = trunc_i32(rc_list.bottom - rc_list.top);
        width_lb = width_lb.max(trunc_i32(rc_list.right - rc_list.left));
        if self.max_list_width.get() != 0 {
            width_lb = width_lb.min(ave_char_width.wrapping_mul(self.max_list_width.get()));
        }
        // Make an allowance for large strings in list
        rc_list.left = pt.x - f64::from(self.ac.lb.caret_from_edge());
        rc_list.right = rc_list.left + f64::from(width_lb);
        let line_height = self.vs().line_height;
        if pt.y + f64::from(line_height) >= rc_popup_bounds.bottom - f64::from(height_alloced) && // Won't fit below.
            pt.y + f64::from(line_height / 2) >= (rc_popup_bounds.bottom + rc_popup_bounds.top) / 2.0
        {
            // and there is more room above.
            rc_list.top = pt.y - f64::from(height_alloced);
        } else {
            rc_list.top = pt.y + f64::from(line_height);
        }
        rc_list.bottom = rc_list.top + f64::from(height_alloced);
        self.ac.lb.set_position_relative(rc_list, &*self.w_main);
        self.ac.show(true);
        if len_entered != 0 {
            self.auto_complete_move_to_current_word();
        }
        Ok(())
    }

    /// The list contains just one item so choose it.
    fn auto_complete_single(&self, len_entered: Position, item: &[u8]) -> EditorResult {
        let typesep = self.ac.get_typesep();
        let choice = &item[..item.iter().position(|&ch| ch == typesep).unwrap_or(item.len())];
        let caret = self.model().sel.main_caret();
        if self.ac.ignore_case.get() {
            // May need to convert the case before invocation, so remove lenEntered characters
            self.auto_complete_insert(caret.wrapping_sub(len_entered), len_entered, choice)?;
        } else {
            // `substr` throws for a word shorter than what was entered
            let rest = usize::try_from(len_entered).ok().and_then(|entered| choice.get(entered..));
            self.auto_complete_insert(caret, 0, rest.ok_or(DocumentError::Failure(Status::FAILURE))?)?;
        }
        let first_pos = self.model().sel.main_caret().wrapping_sub(len_entered);
        self.auto_complete_notify_completed(0, CompletionMethods::SingleChoice, first_pos, choice);

        self.ac.cancel();
        Ok(())
    }

    pub fn auto_complete_cancel(&self) {
        if self.ac.active() {
            self.notify_parent(NotificationData::new(Notification::AutoCCancelled));
        }
        self.ac.cancel();
    }

    pub(super) fn auto_complete_move(&self, delta: i32) {
        self.ac.move_by(delta);
    }

    fn auto_complete_move_to_current_word(&self) {
        if flag_set(self.ac.options.get().0, AutoCompleteOption::SelectFirstItem.0) {
            return;
        }
        let word_current = self.range_text(self.list_start(), self.model().sel.main_caret());
        self.ac.select(c_str(&word_current));
    }

    /// Where the word is that the list completes.
    fn list_start(&self) -> Position {
        self.ac.pos_start.get().wrapping_sub(self.ac.start_len.get())
    }

    /// The parts that all notifications about an item have. The caller keeps `text`, with
    /// its NUL, until it has notified.
    fn list_notification(&self, code: Notification, first_pos: Position, text: &[u8]) -> NotificationData {
        let list_type = self.list_type.get();
        NotificationData {
            w_param: list_type as isize as usize,
            list_type,
            position: first_pos,
            l_param: first_pos,
            text: text.as_ptr().cast(),
            ..NotificationData::new(code)
        }
    }

    fn auto_complete_selection(&self) {
        let item = self.ac.get_selection();
        let selected = terminated(&if item == -1 { Vec::new() } else { self.ac.get_value(item) });
        self.notify_parent(self.list_notification(Notification::AutoCSelectionChange, self.list_start(), &selected));
    }

    pub(super) fn auto_complete_character_added(&self, ch: u8) -> EditorResult {
        if self.ac.is_fill_up_char(ch) {
            self.auto_complete_completed(ch, CompletionMethods::FillUp)?;
        } else if self.ac.is_stop_char(ch) {
            self.auto_complete_cancel();
        } else {
            self.auto_complete_move_to_current_word();
        }
        Ok(())
    }

    pub(super) fn auto_complete_character_deleted(&self) {
        let caret = self.model().sel.main_caret();
        if caret < self.list_start() || (self.ac.cancel_at_start_pos.get() && caret <= self.ac.pos_start.get()) {
            self.auto_complete_cancel();
        } else {
            self.auto_complete_move_to_current_word();
        }
        self.notify_parent(NotificationData::new(Notification::AutoCCharDeleted));
    }

    fn auto_complete_notify_completed(&self, ch: u8, completion_method: CompletionMethods, first_pos: Position, text: &[u8]) {
        let text = terminated(text);
        self.notify_parent(NotificationData {
            ch: character(ch),
            list_completion_method: completion_method,
            ..self.list_notification(Notification::AutoCCompleted, first_pos, &text)
        });
    }

    pub(super) fn auto_complete_completed(&self, ch: u8, completion_method: CompletionMethods) -> EditorResult {
        let item = self.ac.get_selection();
        if item == -1 {
            self.auto_complete_cancel();
            return Ok(());
        }
        let selected = self.ac.get_value(item);

        self.ac.show(false);

        let first_pos = self.list_start();
        let text = terminated(&selected);
        let code = if self.list_type.get() > 0 { Notification::UserListSelection } else { Notification::AutoCSelection };
        self.notify_parent(NotificationData {
            ch: character(ch),
            list_completion_method: completion_method,
            ..self.list_notification(code, first_pos, &text)
        });

        if !self.ac.active() {
            return Ok(());
        }
        self.ac.cancel();

        if self.list_type.get() > 0 {
            return Ok(());
        }

        let mut end_pos = self.model().sel.main_caret();
        if self.ac.drop_rest_of_word.get() {
            end_pos = self.doc().extend_word_select(end_pos, 1, true);
        }
        if end_pos < first_pos {
            return Ok(());
        }
        self.auto_complete_insert(first_pos, end_pos - first_pos, &selected)?;
        self.set_last_x_chosen();

        self.auto_complete_notify_completed(ch, completion_method, first_pos, &selected);
        Ok(())
    }

    pub(super) fn auto_complete_get_current(&self) -> i32 {
        if self.ac.active() { self.ac.get_selection() } else { -1 }
    }

    /// The selected word; empty when there is none.
    pub(super) fn auto_complete_get_current_text(&self) -> Vec<u8> {
        match self.auto_complete_get_current() {
            -1 => Vec::new(),
            item => self.ac.get_value(item),
        }
    }
}
