// Rust port of the messages of Scintilla's Editor.cxx for lines: where they are, their
// indentation, state, markers, margin text and annotations, folding and wrapping.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::super::params::Params;
use super::super::{Editor, EditorResult, Message};
use super::Reply::{self, Done, Elsewhere, Value};
use crate::sci::cell_buffer::{LineCharacterIndexType, LineEndType};
use crate::sci::document::{modification, DocModification, EndOfLine, StyledText};
use crate::sci::scintilla_types::{AnnotationVisible, AutomaticFold, EOLAnnotationVisible, FoldAction};
use crate::sci::Line;

/// `BytesResult(lParam, st.AsView())`.
///
/// # Safety
/// The second parameter is null or a buffer for the text.
unsafe fn write_text(p: Params, st: &StyledText<'_>) -> isize {
    let text = st.text.unwrap_or_default();
    // SAFETY: the caller's promise.
    unsafe { p.write_bytes(text.get(..st.length).unwrap_or(text)) }
}

/// `BytesResult(lParam, st.styles, st.length)`: text in one style has no styles.
///
/// # Safety
/// The second parameter is null or a buffer for one style per byte of the text.
unsafe fn write_styles(p: Params, st: &StyledText<'_>) -> isize {
    // SAFETY: the caller's promise.
    unsafe {
        match st.styles {
            Some(styles) => p.write_bytes(styles.get(..st.length).unwrap_or(styles)),
            None => {
                if st.length > 0 {
                    p.write_bytes(&[0]);
                }
                0
            }
        }
    }
}

impl Editor {
    fn tab_stops_changed(&self, line: Line) {
        let mh = DocModification { line, ..DocModification::of_type(modification::CHANGE_TAB_STOPS) };
        self.notify_modified(&mh);
    }

    /// Forgets which lines are hidden or folded, as the lines are others now.
    pub(super) fn show_all_lines(&self) {
        let lines_total = self.doc().lines_total();
        {
            let pcs = &mut self.model_mut().pcs;
            pcs.clear();
            pcs.insert_lines(0, lines_total - 1);
        }
        self.set_annotation_heights(0, lines_total);
        self.invalidate_style_redraw();
    }

    pub(super) unsafe fn line_message(&self, message: Message, p: Params) -> EditorResult<Reply> {
        let mut doc = self.doc();
        Ok(match message {
            // Where lines are
            Message::GetLineCount => Value(doc.lines_total().max(1)),
            Message::LineFromPosition => Value(if p.position() < 0 { 0 } else { doc.line_from_position(p.position()) }),
            Message::PositionFromLine => {
                let line = if p.line() < 0 { doc.line_from_position(self.selection_start().position()) } else { p.line() };
                Value(if line == 0 {
                    0 // Even if there is no text, there is a first line that starts at 0
                } else if line > doc.lines_total() {
                    -1
                } else {
                    doc.line_start(line)
                })
            }
            Message::LineLength => Value(if (0..doc.lines_total()).contains(&p.line()) { doc.line_length(p.line()) } else { 0 }),
            Message::GetLineEndPosition => Value(doc.line_end(p.line())),
            Message::GetLineCharacterIndex => Reply::int(doc.line_character_index().0),
            Message::AllocateLineCharacterIndex => {
                doc.allocate_line_character_index(LineCharacterIndexType(p.w_int()));
                Done
            }
            Message::ReleaseLineCharacterIndex => {
                doc.release_line_character_index(LineCharacterIndexType(p.w_int()));
                Done
            }
            Message::LineFromIndexPosition => Value(doc.line_from_position_index(p.position(), LineCharacterIndexType(p.l_int()))),
            Message::IndexPositionFromLine => Value(doc.index_line_start(p.line(), LineCharacterIndexType(p.l_int()))),
            Message::GetEOLMode => Reply::int(doc.eol_mode.0),
            Message::SetEOLMode => {
                doc.eol_mode = EndOfLine(p.w_int());
                Done
            }
            Message::SetLineEndTypesAllowed => {
                if doc.set_line_end_types_allowed(LineEndType(p.w_int())) {
                    self.show_all_lines();
                }
                Done
            }
            Message::GetLineEndTypesAllowed => Reply::int(doc.get_line_end_types_allowed().0),
            Message::GetLineEndTypesActive => Reply::int(doc.get_line_end_types_active().0),

            // Indentation and tabs
            Message::SetTabWidth => {
                if p.w > 0 {
                    doc.tab_in_chars = p.w_int();
                    if doc.indent_in_chars == 0 {
                        doc.actual_indent_in_chars = doc.tab_in_chars;
                    }
                }
                self.invalidate_style_redraw();
                Done
            }
            Message::GetTabWidth => Reply::int(doc.tab_in_chars),
            Message::SetTabMinimumWidth => {
                if self.view().tab_width_minimum_pixels != p.w_int() {
                    self.view_mut().tab_width_minimum_pixels = p.w_int();
                    self.invalidate_style_redraw();
                }
                Done
            }
            Message::GetTabMinimumWidth => Reply::int(self.view().tab_width_minimum_pixels),
            Message::ClearTabStops => {
                let cleared = self.view_mut().clear_tabstops(p.line());
                if cleared {
                    self.tab_stops_changed(p.line());
                }
                Done
            }
            Message::AddTabStop => {
                let added = self.view_mut().add_tabstop(p.line(), p.l_int());
                if added {
                    self.tab_stops_changed(p.line());
                }
                Done
            }
            Message::GetNextTabStop => Reply::int(self.view().get_next_tabstop(p.line(), p.l_int())),
            Message::SetIndent => {
                doc.indent_in_chars = p.w_int();
                doc.actual_indent_in_chars = if doc.indent_in_chars != 0 { doc.indent_in_chars } else { doc.tab_in_chars };
                self.invalidate_style_redraw();
                Done
            }
            Message::GetIndent => Reply::int(doc.indent_in_chars),
            Message::SetUseTabs => {
                doc.use_tabs = p.w_true();
                Done
            }
            Message::GetUseTabs => Reply::flag(doc.use_tabs),
            Message::SetLineIndentation => {
                doc.set_line_indentation(p.line(), p.l)?;
                Done
            }
            Message::GetLineIndentation => Reply::int(doc.get_line_indentation(p.line())),
            Message::GetLineIndentPosition => Value(doc.get_line_indent_position(p.line())),
            Message::SetTabIndents => {
                doc.tab_indents = p.w_true();
                Done
            }
            Message::GetTabIndents => Reply::flag(doc.tab_indents),
            Message::SetBackSpaceUnIndents => {
                doc.backspace_unindents = p.w_true();
                Done
            }
            Message::GetBackSpaceUnIndents => Reply::flag(doc.backspace_unindents),

            Message::SetLineState => Reply::int(doc.set_line_state(p.line(), p.l_int())),
            Message::GetLineState => Reply::int(doc.get_line_state(p.line())),
            Message::GetMaxLineState => Value(doc.get_max_line_state()),

            // Markers
            Message::MarkerAdd => Reply::int(doc.add_mark(p.line(), p.l_int())),
            Message::MarkerAddSet => {
                if p.l_true() {
                    doc.add_mark_set(p.line(), p.l_int());
                }
                Done
            }
            Message::MarkerDelete => {
                doc.delete_mark(p.line(), p.l_int());
                Done
            }
            Message::MarkerDeleteAll => {
                doc.delete_all_marks(p.w_int());
                Done
            }
            Message::MarkerGet => Reply::int(self.model().get_mark(p.line())),
            Message::MarkerNext => Value(doc.marker_next(p.line(), p.l_int())),
            Message::MarkerPrevious => {
                let model = self.model();
                // The lines after the last have no markers, so do not walk through them
                let first = p.line().min(doc.lines_total());
                Value((0..=first).rev().find(|&line| model.get_mark(line) as isize & p.l != 0).unwrap_or(-1))
            }
            Message::MarkerLineFromHandle => Value(doc.line_from_handle(p.w_int())),
            Message::MarkerDeleteHandle => {
                doc.delete_mark_from_handle(p.w_int());
                Done
            }
            Message::MarkerHandleFromLine => Reply::int(doc.marker_handle_from_line(p.line(), p.l_int())),
            Message::MarkerNumberFromLine => Reply::int(doc.marker_number_from_line(p.line(), p.l_int())),

            // Text in the margin
            Message::MarginSetText => {
                // SAFETY: null or text with a NUL.
                doc.margin_set_text(p.line(), unsafe { p.text() });
                Done
            }
            // SAFETY: null or a buffer for the text.
            Message::MarginGetText => Value(unsafe { write_text(p, &doc.margin_styled_text(p.line())) }),
            Message::MarginSetStyle => {
                doc.margin_set_style(p.line(), p.l_int());
                Done
            }
            Message::MarginGetStyle => Value(doc.margin_styled_text(p.line()).style as isize),
            Message::MarginSetStyles => {
                let length = doc.margin_styled_text(p.line()).length;
                // SAFETY: null or a style for each byte of the text.
                doc.margin_set_styles(p.line(), unsafe { Params { w: length, l: p.l }.sized_text() });
                Done
            }
            // SAFETY: null or a buffer for the styles.
            Message::MarginGetStyles => Value(unsafe { write_styles(p, &doc.margin_styled_text(p.line())) }),
            Message::MarginTextClearAll => {
                doc.margin_clear_all();
                Done
            }

            // Annotations
            Message::AnnotationSetText => {
                // SAFETY: null or text with a NUL.
                doc.annotation_set_text(p.line(), unsafe { p.text() });
                Done
            }
            // SAFETY: null or a buffer for the text.
            Message::AnnotationGetText => Value(unsafe { write_text(p, &doc.annotation_styled_text(p.line())) }),
            Message::AnnotationGetStyle => Value(doc.annotation_styled_text(p.line()).style as isize),
            Message::AnnotationSetStyle => {
                doc.annotation_set_style(p.line(), p.l_int());
                Done
            }
            Message::AnnotationSetStyles => {
                let length = doc.annotation_styled_text(p.line()).length;
                // SAFETY: null or a style for each byte of the text.
                doc.annotation_set_styles(p.line(), unsafe { Params { w: length, l: p.l }.sized_text() });
                Done
            }
            // SAFETY: null or a buffer for the styles.
            Message::AnnotationGetStyles => Value(unsafe { write_styles(p, &doc.annotation_styled_text(p.line())) }),
            Message::AnnotationGetLines => Reply::int(doc.annotation_lines(p.line())),
            Message::AnnotationClearAll => {
                doc.annotation_clear_all();
                Done
            }
            Message::AnnotationSetVisible => {
                self.set_annotation_visible(AnnotationVisible(p.w_int()));
                Done
            }
            Message::AnnotationGetVisible => Reply::int(self.vs().annotation_visible.0),

            Message::EOLAnnotationSetText => {
                // SAFETY: null or text with a NUL.
                doc.eol_annotation_set_text(p.line(), unsafe { p.text() });
                Done
            }
            // SAFETY: null or a buffer for the text.
            Message::EOLAnnotationGetText => Value(unsafe { write_text(p, &doc.eol_annotation_styled_text(p.line())) }),
            Message::EOLAnnotationGetStyle => Value(doc.eol_annotation_styled_text(p.line()).style as isize),
            Message::EOLAnnotationSetStyle => {
                doc.eol_annotation_set_style(p.line(), p.l_int());
                Done
            }
            Message::EOLAnnotationClearAll => {
                doc.eol_annotation_clear_all();
                Done
            }
            Message::EOLAnnotationSetVisible => {
                self.set_eol_annotation_visible(EOLAnnotationVisible(p.w_int()));
                Done
            }
            Message::EOLAnnotationGetVisible => Reply::int(self.vs().eol_annotation_visible.0),

            // Folding messages
            Message::VisibleFromDocLine => Value(self.model().pcs.display_from_doc(p.line())),
            Message::DocLineFromVisible => Value(self.model().pcs.doc_from_display(p.line())),
            Message::SetFoldLevel => {
                let prev = doc.set_level(p.line(), p.l_int());
                if prev != p.l_int() {
                    self.redraw_sel_margin();
                }
                Reply::int(prev)
            }
            Message::GetFoldLevel => Reply::int(doc.get_level(p.line())),
            Message::GetLastChild => Value(doc.get_last_child(p.line(), (p.l >= 0).then_some(p.l_int()), -1)),
            Message::GetFoldParent => Value(doc.get_fold_parent(p.line())),
            Message::ShowLines | Message::HideLines => {
                self.model_mut().pcs.set_visible(p.line(), p.l, message == Message::ShowLines);
                self.set_scroll_bars();
                self.redraw();
                Done
            }
            Message::GetLineVisible => Reply::flag(self.model().pcs.visible(p.line())),
            Message::GetAllLinesVisible => Reply::flag(!self.model().pcs.hidden_lines()),
            Message::SetFoldExpanded => {
                self.set_fold_expanded(p.line(), p.l_true());
                Done
            }
            Message::GetFoldExpanded => Reply::flag(self.model().pcs.expanded(p.line())),
            Message::SetAutomaticFold => {
                self.fold_automatic.set(AutomaticFold(p.w_int()));
                Done
            }
            Message::GetAutomaticFold => Reply::int(self.fold_automatic.get().0),
            Message::SetFoldFlags => {
                self.model_mut().fold_flags = p.w_int();
                self.redraw();
                Done
            }
            Message::ToggleFoldShowText => {
                // SAFETY: null or text with a NUL.
                self.model_mut().pcs.set_fold_display_text(p.line(), unsafe { p.text() });
                self.fold_line(p.line(), FoldAction::Toggle);
                Done
            }
            Message::FoldDisplayTextSetStyle => {
                self.model_mut().fold_display_text_style = p.w_int();
                self.redraw();
                Done
            }
            Message::FoldDisplayTextGetStyle => Reply::int(self.model().fold_display_text_style),
            Message::SetDefaultFoldDisplayText => {
                // SAFETY: null or text with a NUL.
                self.model_mut().set_default_fold_display_text(unsafe { p.text() });
                self.redraw();
                Done
            }
            // SAFETY: null or a buffer for the text and a NUL.
            Message::GetDefaultFoldDisplayText => Value(unsafe { p.write_string(self.model().get_default_fold_display_text().unwrap_or_default()) }),
            Message::ToggleFold => {
                self.fold_line(p.line(), FoldAction::Toggle);
                Done
            }
            Message::FoldLine => {
                self.fold_line(p.line(), FoldAction(p.l_int()));
                Done
            }
            Message::FoldChildren => {
                self.fold_expand(p.line(), FoldAction(p.l_int()), doc.get_fold_level(p.line()));
                Done
            }
            Message::FoldAll => {
                self.fold_all(FoldAction(p.w_int()));
                Done
            }
            Message::ExpandChildren => {
                self.fold_expand(p.line(), FoldAction::Expand, p.l_int());
                Done
            }
            Message::ContractedFoldNext => Value(self.contracted_fold_next(p.line())),
            Message::EnsureVisible => {
                self.ensure_line_visible(p.line(), false);
                Done
            }
            Message::EnsureVisibleEnforcePolicy => {
                self.ensure_line_visible(p.line(), true);
                Done
            }

            // Wrapping
            Message::WrapCount => Reply::int(self.wrap_count(p.line())),
            Message::LinesJoin => {
                self.lines_join()?;
                Done
            }
            Message::LinesSplit => {
                self.lines_split(p.w_int())?;
                Done
            }
            _ => Elsewhere,
        })
    }
}
