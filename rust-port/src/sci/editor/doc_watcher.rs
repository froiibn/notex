// Rust port of what Scintilla's Editor.cxx does when the document tells it something.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use std::rc::Weak;

use super::{Editor, NotificationData, PaintState, WorkItems, WrapPending};
use crate::sci::document::{modification, DocModification, DocWatcher, Document, Range, Status};
use crate::sci::edit_model::{change_history_option, undo_selection_history_option, UndoRedo};
use crate::sci::position_cache::ValidLevel;
use crate::sci::scintilla_types::{AnnotationVisible, AutomaticFold, EOLAnnotationVisible, Update};
use crate::sci::{Line, Position, INVALID_POSITION};

/// The editor as its document knows it.
pub(super) struct EditorWatcher(Weak<Editor>);

impl EditorWatcher {
    pub(super) fn new(editor: &Weak<Editor>) -> Self {
        Self(editor.clone())
    }

    /// Runs `notify` on the editor with the document free for other uses; see
    /// `document::handle`.
    fn with_editor(&self, doc: &mut Document, notify: impl FnOnce(&Editor)) {
        if let Some(editor) = self.0.upgrade() {
            let _entry = doc.enter();
            notify(&editor);
        }
    }
}

impl DocWatcher for EditorWatcher {
    fn notify_modify_attempt(&self, doc: &mut Document, _user_data: usize) {
        self.with_editor(doc, Editor::notify_modify_attempt);
    }
    fn notify_save_point(&self, doc: &mut Document, _user_data: usize, at_save_point: bool) {
        self.with_editor(doc, |editor| editor.notify_save_point(at_save_point));
    }
    fn notify_modified(&self, doc: &mut Document, mh: &DocModification, _user_data: usize) {
        self.with_editor(doc, |editor| editor.notify_modified(mh));
    }
    fn notify_deleted(&self, _doc: &mut Document, _user_data: usize) {}
    fn notify_style_needed(&self, doc: &mut Document, _user_data: usize, end_pos: Position) {
        self.with_editor(doc, |editor| editor.notify_style_to_needed(end_pos));
    }
    fn notify_error_occurred(&self, doc: &mut Document, _user_data: usize, status: Status) {
        self.with_editor(doc, |editor| editor.error_status.set(status));
    }
    fn notify_group_completed(&self, doc: &mut Document, _user_data: usize) {
        self.with_editor(doc, Editor::remember_current_selection_for_redo_onto_stack);
    }
}

fn can_defer_to_last_step(flags: i32) -> bool {
    if flags & (modification::BEFORE_INSERT | modification::BEFORE_DELETE) != 0 {
        return true; // CAN skip
    }
    // MUST do unless undoing or redoing, else PRESUMABLY must do
    flags & (modification::UNDO | modification::REDO) != 0 && flags & modification::MULTI_STEP_UNDO_REDO != 0
}

/// Whether this modification represents the FINAL step
/// in a [possibly lengthy] multi-step Undo/Redo sequence.
fn is_last_step(flags: i32) -> bool {
    const FINAL_MASK: i32 = modification::MULTI_STEP_UNDO_REDO | modification::LAST_STEP_IN_UNDO_REDO | modification::MULTILINE_UNDO_REDO;
    flags & (modification::UNDO | modification::REDO) != 0 && flags & FINAL_MASK == FINAL_MASK
}

/// Move a position so it is still after the same character as before the insertion.
fn move_position_for_insertion(position: Position, start_insertion: Position, length: Position) -> Position {
    if position > start_insertion { position + length } else { position }
}

/// Move a position so it is still after the same character as before the deletion if that
/// character is still present else after the previous surviving character.
fn move_position_for_deletion(position: Position, start_deletion: Position, length: Position) -> Position {
    if position <= start_deletion {
        position
    } else if position > start_deletion + length {
        position - length
    } else {
        start_deletion
    }
}

impl Drop for Editor {
    fn drop(&mut self) {
        self.unwatch();
    }
}

impl Editor {
    pub(super) fn watch(&self) {
        self.doc().add_watcher(self.watcher.clone(), 0);
    }

    pub(super) fn unwatch(&self) {
        self.doc().remove_watcher(&self.watcher, 0);
    }

    fn check_modification_for_wrap(&self, mh: &DocModification) {
        self.view_mut().llc.invalidate(ValidLevel::CheckTextAndStyle);
        let line_doc = self.line_of(mh.position);
        let lines = mh.lines_added.max(0);
        if self.wrapping() {
            // Check if this modification crosses any of the wrap points
            let mut pending = self.wrap_pending.get();
            // Inserted/deleted before or inside wrap range
            if pending.needs_wrap() && line_doc < pending.end {
                pending.end += mh.lines_added;
                self.wrap_pending.set(pending);
            }
            self.need_wrapping(line_doc, line_doc + lines + 1);
        }
        self.refresh_style_data();
        // Fix up annotation heights
        self.set_annotation_heights(line_doc, line_doc + lines + 2);
    }

    /// `NotifyModified`.
    pub(super) fn notify_modified(&self, mh: &DocModification) {
        let flags = mh.modification_type;
        let has = |test: i32| flags & test != 0;
        let range = Range::new(mh.position, mh.position + mh.length);

        self.container_needs_update(Update::Content);
        if has(modification::INSERT_TEXT | modification::DELETE_TEXT) {
            self.container_needs_update(Update::Text);
            let start = self.update_text_start.get();
            self.update_text_start.set(if start == INVALID_POSITION { mh.position } else { start.min(mh.position) });
        }
        if mh.lines_added != 0 {
            self.container_needs_update(Update::LineCount);
        }

        let painting = || self.paint_state.get() == PaintState::Painting;
        if painting() {
            self.check_for_change_outside_paint(range);
        }
        if has(modification::CHANGE_LINE_STATE) {
            if painting() {
                let doc = self.doc();
                self.check_for_change_outside_paint(Range::new(doc.line_start(mh.line), doc.line_start(mh.line + 1)));
            } else {
                // Could check that change is before last visible line.
                self.redraw();
            }
        }
        if has(modification::CHANGE_TAB_STOPS) {
            self.redraw();
        }
        if has(modification::LEXER_STATE) {
            if painting() {
                self.check_for_change_outside_paint(range);
            } else {
                self.redraw();
            }
        }
        if has(modification::CHANGE_STYLE | modification::CHANGE_INDICATOR) {
            self.style_changed(mh);
        } else {
            self.content_changed(mh);
        }

        if mh.lines_added != 0 && !can_defer_to_last_step(flags) {
            self.set_scroll_bars();
        }

        if has(modification::CHANGE_MARKER | modification::CHANGE_MARGIN)
            && !self.will_redraw_all.get()
            && (self.paint_state.get() == PaintState::NotPainting || !self.paint_contains_margin())
        {
            if has(modification::CHANGE_FOLD) {
                // Fold changes can affect the drawing of following lines so redraw whole margin
                let highlighting = self.margin_view().highlight_delimiter.is_enabled();
                self.redraw_sel_margin_from(if highlighting { -1 } else { mh.line - 1 }, true);
            } else {
                self.redraw_sel_margin_from(mh.line, false);
            }
        }
        if has(modification::CHANGE_FOLD) && self.fold_automatic.get().has(AutomaticFold::Change) {
            self.fold_changed(mh.line, mh.fold_level_now, mh.fold_level_prev);
        }

        // NOW pay the piper WRT "deferred" visual updates
        if is_last_step(flags) {
            self.set_scroll_bars();
            self.redraw();
        }

        if has(modification::UNDO | modification::REDO) && has(modification::LAST_STEP_IN_UNDO_REDO) && !self.doc().tentative_active() {
            // Update selection and scroll
            self.restore_selection(mh.new_pos, if has(modification::UNDO) { UndoRedo::Undo } else { UndoRedo::Redo });
        }

        // If client wants to see this modification
        if has(self.mod_event_mask.get()) {
            if self.command_events.get() && !has(modification::CHANGE_STYLE | modification::CHANGE_INDICATOR) {
                // Real modification made to text of document.
                self.notify_change(); // Send EN_CHANGE
            }

            self.notify_parent(NotificationData::modified(mh));
        }
    }

    /// The part of `notify_modified` for styles and indicators.
    fn style_changed(&self, mh: &DocModification) {
        let styled = mh.modification_type & modification::CHANGE_STYLE != 0;
        if styled {
            self.doc().increment_style_clock();
        }
        if self.paint_state.get() == PaintState::NotPainting {
            let line_doc_top = self.model().pcs.doc_from_display(self.top_line.get());
            if mh.position < self.doc().line_start(line_doc_top) {
                // Styling performed before this view
                self.redraw();
            } else {
                self.invalidate_range(mh.position, mh.position + mh.length);
            }
        }
        if styled {
            self.view_mut().llc.invalidate(ValidLevel::CheckTextAndStyle);
        }
    }

    /// The part of `notify_modified` for everything but styles and indicators.
    fn content_changed(&self, mh: &DocModification) {
        let flags = mh.modification_type;
        let has = |test: i32| flags & test != 0;
        if self.model().undo_selection_history_option & undo_selection_history_option::ENABLED != 0 && has(modification::USER) {
            if has(modification::BEFORE_INSERT | modification::BEFORE_DELETE) {
                self.remember_selection_for_undo(self.doc().undo_current());
            }
            if has(modification::INSERT_TEXT | modification::DELETE_TEXT) {
                self.remember_selection_onto_stack(self.doc().undo_current());
            }
        }
        // Move selection and brace highlights
        if has(modification::INSERT_TEXT | modification::DELETE_TEXT) {
            let inserted = has(modification::INSERT_TEXT);
            let move_position = if inserted { move_position_for_insertion } else { move_position_for_deletion };
            let mut model = self.model_mut();
            model.sel.move_positions(inserted, mh.position, mh.length);
            model.braces = model.braces.map(|brace| move_position(brace, mh.position, mh.length));
        }
        if has(modification::BEFORE_INSERT | modification::BEFORE_DELETE) && self.model().pcs.hidden_lines() {
            // Some lines are hidden so may need shown.
            self.need_shown(mh.position, self.end_need_shown(mh) - mh.position);
        }
        if mh.lines_added != 0 {
            // Update contraction state for inserted and removed lines
            // line_of_pos should be calculated in context of state before modification, shouldn't it
            let mut line_of_pos = self.line_of(mh.position);
            if mh.position > self.doc().line_start(line_of_pos) {
                line_of_pos += 1; // Affecting subsequent lines
            }
            {
                let pcs = &mut self.model_mut().pcs;
                if mh.lines_added > 0 {
                    pcs.insert_lines(line_of_pos, mh.lines_added);
                } else {
                    pcs.delete_lines(line_of_pos, -mh.lines_added);
                }
            }
            self.view_mut().lines_added_or_removed(line_of_pos, mh.lines_added);
        }
        if has(modification::CHANGE_ANNOTATION) && self.vs().annotation_visible != AnnotationVisible::Hidden {
            let line_doc = self.line_of(mh.position);
            let changed = {
                let pcs = &mut self.model_mut().pcs;
                let height = pcs.height(line_doc).wrapping_add(mh.annotation_lines_added as i32);
                pcs.set_height(line_doc, height)
            };
            if changed {
                self.set_scroll_bars();
            }
            self.redraw();
        }
        if has(modification::CHANGE_EOL_ANNOTATION) && self.vs().eol_annotation_visible != EOLAnnotationVisible::Hidden {
            self.redraw();
        }
        if has(modification::INSERT_TEXT | modification::DELETE_TEXT) {
            self.check_modification_for_wrap(mh);
        }
        if mh.lines_added != 0 {
            if can_defer_to_last_step(flags) {
                return;
            }
            // Avoid scrolling of display if change before current display
            if mh.position < self.pos_top_line.get() {
                let new_top = (self.top_line.get() + mh.lines_added).clamp(0, self.max_scroll_pos());
                if new_top != self.top_line.get() {
                    self.set_top_line(new_top);
                    self.set_vertical_scroll_pos();
                }
            }

            if self.paint_state.get() == PaintState::NotPainting {
                if self.synchronous_styling_to_visible() {
                    self.queue_idle_work(WorkItems::STYLE, self.doc().length());
                }
                self.redraw();
            }
        } else if self.paint_state.get() == PaintState::NotPainting && mh.length != 0 && !has(modification::BEFORE_INSERT | modification::BEFORE_DELETE) {
            let end = mh.position + mh.length;
            if self.synchronous_styling_to_visible() {
                self.queue_idle_work(WorkItems::STYLE, end);
            }
            self.invalidate_range(mh.position, end);
            if self.model().change_history_option & change_history_option::MARKERS != 0 {
                self.redraw_sel_margin_from(self.line_of(mh.position), false);
            }
        }
    }

    /// The end of the text to show before it is changed as `mh` says.
    fn end_need_shown(&self, mh: &DocModification) -> Position {
        let mut doc = self.doc();
        let line_of_pos = doc.sci_line_from_position(mh.position);
        let mut end_need_shown = mh.position;
        if mh.modification_type & modification::BEFORE_INSERT != 0 {
            if doc.contains_line_end(mh.text.as_deref().unwrap_or_default()) && mh.position != doc.line_start(line_of_pos) {
                end_need_shown = doc.line_start(line_of_pos + 1);
            }
        } else {
            // If the deletion includes any EOL then we extend the need shown area.
            end_need_shown = mh.position + mh.length;
            let mut line_last: Line = doc.sci_line_from_position(end_need_shown);
            let mut line = line_of_pos + 1;
            while line <= line_last {
                let line_max_subord = doc.get_last_child(line, None, -1);
                if line_last < line_max_subord {
                    line_last = line_max_subord;
                    end_need_shown = doc.line_end(line_last);
                }
                line += 1;
            }
        }
        end_need_shown
    }

    /// The lines that wait for wrapping.
    pub fn pending_wraps(&self) -> WrapPending {
        self.wrap_pending.get()
    }
}
