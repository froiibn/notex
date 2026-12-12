// Rust port of the messages of Scintilla's Editor.cxx for text: reading, changing,
// searching, undoing and styling it, and the positions in it.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use std::ffi::c_char;
use std::slice;

use super::super::params::{c_text, check_allocation, CharacterRangeFull, Params, TextRange, TextRangeFull, TextToFind, TextToFindFull};
use super::super::{Editor, EditorResult, Message, PasteShape, ReplaceType};
use super::Reply::{self, Done, Elsewhere, Value};
use crate::sci::char_classify::CharacterClass;
use crate::sci::document::{EndOfLine, Status, UndoGroup};
use crate::sci::scintilla_types::CaretSticky;
use crate::sci::selection::SelectionSegment;
use crate::sci::{Position, INVALID_POSITION};

/// `UndoFlags::MayCoalesce`.
const UNDO_MAY_COALESCE: isize = 1;

/// The range and the buffer of a `TextRange` or, with `full`, a `TextRangeFull`.
///
/// # Safety
/// The second parameter is null or points to that structure.
unsafe fn text_range(p: Params, full: bool) -> Option<(CharacterRangeFull, *mut c_char)> {
    // SAFETY: the caller's promise.
    unsafe {
        if full {
            (p.l as *const TextRangeFull).as_ref().map(|range| (range.chrg, range.text))
        } else {
            (p.l as *const TextRange).as_ref().map(|range| (range.chrg.full(), range.text))
        }
    }
}

impl Editor {
    /// Copies text of the document and a NUL to a buffer. Returns the length of the text.
    ///
    /// # Safety
    /// `buffer` has room for both.
    unsafe fn copy_text_range(&self, buffer: *mut u8, start: Position, length: Position) -> isize {
        let length = length.max(0);
        // SAFETY: the caller's promise.
        unsafe {
            if length > 0 {
                self.doc().get_char_range(slice::from_raw_parts_mut(buffer, length as usize), start);
            }
            buffer.offset(length).write(0);
        }
        length
    }

    /// `GetStyledText`: alternating character bytes and style bytes, and two NULs.
    ///
    /// # Safety
    /// `buffer` has room for them.
    unsafe fn copy_styled_text(&self, buffer: *mut u8, chrg: CharacterRangeFull) -> isize {
        let doc = self.doc();
        let mut length = 0;
        let mut push = |cell: [u8; 2]| {
            // SAFETY: the caller's promise.
            unsafe { buffer.add(length).cast::<[u8; 2]>().write(cell) };
            length += 2;
        };
        for position in chrg.cp_min..chrg.cp_max {
            push([doc.char_at(position), doc.style_at(position)]);
        }
        push([0, 0]);
        length as isize - 2
    }

    /// `AddStyledText`. The buffer consists of alternating character bytes and style bytes.
    fn add_styled_text(&self, buffer: &[u8]) -> EditorResult {
        let (text, styles): (Vec<u8>, Vec<u8>) = buffer.chunks_exact(2).map(|cell| (cell[0], cell[1])).unzip();
        let mut doc = self.doc();
        let length_inserted = doc.insert_string(self.current_position(), &text)?;
        doc.start_styling(self.current_position());
        doc.set_styles(styles.len() as Position, &styles);
        self.set_empty_selection(self.current_position() + length_inserted);
        Ok(())
    }

    fn insert_text(&self, insert_pos: Position, text: &[u8]) -> EditorResult {
        let mut new_current = self.current_position();
        let insert_pos = if insert_pos == -1 { new_current } else { insert_pos };
        self.doc().check_position(insert_pos)?;
        let length_inserted = self.doc().insert_string(insert_pos, text)?;
        if new_current > insert_pos {
            new_current += length_inserted;
        }
        self.set_empty_selection(new_current);
        Ok(())
    }

    /// `FindText` and `FindTextFull` apart from their structures.
    fn find_range(&self, chrg: CharacterRangeFull, text: &[u8], flags: i32) -> EditorResult<Option<CharacterRangeFull>> {
        let found = self.find_in_document(chrg.cp_min, chrg.cp_max, text, flags)?;
        Ok(found.map(|(pos, length_found)| CharacterRangeFull { cp_min: pos, cp_max: pos + length_found }))
    }

    fn change_target(&self, change: impl FnOnce(&mut SelectionSegment)) {
        let mut target_range = self.target_range.get();
        change(&mut target_range);
        self.target_range.set(target_range);
    }

    pub(super) unsafe fn text_message(&self, message: Message, p: Params) -> EditorResult<Reply> {
        let mut doc = self.doc();
        Ok(match message {
            // Reading
            Message::GetText => {
                if p.l == 0 {
                    return Ok(Value(doc.length()));
                }
                // SAFETY: a buffer for that many bytes and a NUL.
                Value(unsafe { self.copy_text_range(p.l as *mut u8, 0, p.position().min(doc.length())) })
            }
            Message::GetTextLength | Message::GetLength => Value(doc.length()),
            Message::GetLine => {
                // Risk of overwriting the end of the buffer
                let line_start = doc.line_start(p.line());
                let text = self.range_text(line_start, doc.line_start(p.line().wrapping_add(1)));
                // SAFETY: null or a buffer for the line. Not NUL terminated.
                Value(unsafe { p.write_bytes(&text) })
            }
            Message::GetCurLine => {
                let main_caret = self.current_position();
                let line = doc.sci_line_from_position(main_caret);
                let line_start = doc.line_start(line);
                let length = doc.line_start(line + 1) - line_start;
                if p.l == 0 {
                    return Ok(Value(length));
                }
                // SAFETY: a buffer for that many bytes and a NUL.
                unsafe { self.copy_text_range(p.l as *mut u8, line_start, (length as usize).min(p.w) as Position) };
                Value(main_caret - line_start)
            }
            Message::GetSelText => {
                let selected_text = self.copy_selection_range(false).unwrap_or_default();
                // SAFETY: null or a buffer for the text and a NUL.
                Value(unsafe { p.write_string(selected_text.as_bytes()) })
            }
            Message::GetTargetText => {
                let target_range = self.target_range.get();
                let text = self.range_text(target_range.start.position(), target_range.end.position());
                // SAFETY: null or a buffer for the text.
                Value(unsafe { p.write_bytes(&text) })
            }
            Message::GetTextRange | Message::GetTextRangeFull => {
                // SAFETY: null or the structure with a buffer for its range and a NUL.
                Value(unsafe {
                    text_range(p, message == Message::GetTextRangeFull).map_or(0, |(chrg, buffer)| {
                        let cp_end = if chrg.cp_max == -1 { doc.length() } else { chrg.cp_max };
                        self.copy_text_range(buffer.cast(), chrg.cp_min, cp_end - chrg.cp_min)
                    })
                })
            }
            Message::GetStyledText | Message::GetStyledTextFull => {
                // SAFETY: null or the structure with a buffer for its range and two NULs.
                Value(unsafe { text_range(p, message == Message::GetStyledTextFull).map_or(0, |(chrg, buffer)| self.copy_styled_text(buffer.cast(), chrg)) })
            }
            // `char` is signed
            Message::GetCharAt => Value(doc.char_at(p.position()) as i8 as isize),
            Message::GetStyleAt => Value(if p.position() >= doc.length() { 0 } else { doc.style_at(p.position()) as i8 as isize }),
            Message::GetStyleIndexAt => Reply::int(if p.position() >= doc.length() { 0 } else { doc.style_index_at(p.position()) }),
            Message::GetCharacterPointer => Value(doc.buffer_pointer().as_ptr() as isize),
            Message::GetRangePointer => Value(doc.range_pointer(p.position(), p.l).as_ptr() as isize),
            Message::GetGapPosition => Value(doc.gap_position()),

            // Changing
            Message::SetText => {
                // SAFETY: null or text with a NUL.
                let Some(text) = (unsafe { p.text() }) else {
                    return Ok(Value(0));
                };
                let _ug = UndoGroup::new(self.doc(), true);
                let length = doc.length();
                doc.delete_chars(0, length);
                self.set_empty_selection(0);
                doc.insert_string(0, text)?;
                Value(1)
            }
            Message::AddText => {
                if p.l != 0 {
                    // SAFETY: a sized buffer.
                    let length_inserted = doc.insert_string(self.current_position(), unsafe { p.sized_text() })?;
                    self.set_empty_selection(self.current_position() + length_inserted);
                }
                Value(0)
            }
            Message::AddStyledText => {
                if p.l != 0 {
                    // SAFETY: a sized buffer.
                    self.add_styled_text(unsafe { p.sized_text() })?;
                }
                Value(0)
            }
            Message::InsertText => {
                // SAFETY: null or text with a NUL.
                if let Some(text) = unsafe { p.text() } {
                    self.insert_text(p.position(), text)?;
                }
                Value(0)
            }
            Message::ChangeInsertion => {
                // SAFETY: a sized buffer.
                doc.change_insertion(unsafe { p.sized_text() });
                Value(0)
            }
            Message::AppendText => {
                let length = doc.length();
                // SAFETY: a sized buffer.
                doc.insert_string(length, unsafe { p.sized_text() })?;
                Value(0)
            }
            Message::ClearAll => {
                self.clear_all();
                Value(0)
            }
            Message::DeleteRange => {
                doc.delete_chars(p.position(), p.l);
                Value(0)
            }
            Message::ReplaceSel => {
                // SAFETY: null or text with a NUL.
                let Some(replacement) = (unsafe { p.text() }) else {
                    return Ok(Value(0));
                };
                let _ug = UndoGroup::new(self.doc(), true);
                self.clear_selection();
                let length_inserted = doc.insert_string(self.current_position(), replacement)?;
                self.set_empty_selection(self.current_position() + length_inserted);
                self.set_last_x_chosen();
                self.ensure_caret_visible();
                Done
            }
            Message::ReplaceRectangular => {
                let _ug = UndoGroup::new(self.doc(), true);
                if !self.selection_empty() {
                    self.clear_selection(); // want to replace rectangular selection contents
                }
                // SAFETY: a sized buffer.
                self.insert_paste_shape(unsafe { p.sized_text() }, PasteShape::Rectangular)?;
                Done
            }
            Message::ConvertEOLs => {
                doc.convert_line_ends(EndOfLine(p.w_int()))?;
                let range_main = self.range_main();
                self.set_selection(range_main.caret.position(), range_main.anchor.position()); // Ensure selection inside document
                Value(0)
            }
            Message::SetReadOnly => {
                doc.set_read_only(p.w_true());
                Value(1)
            }
            Message::GetReadOnly => Reply::flag(doc.is_read_only()),
            Message::Allocate => {
                check_allocation(p.position().max(0) as usize, 2)?;
                doc.allocate(p.position())?;
                Done
            }
            Message::AllocateLines => {
                check_allocation(p.line().max(0) as usize, size_of::<Position>())?;
                doc.allocate_lines(p.line());
                Done
            }

            // The clipboard
            Message::Cut => {
                self.cut()?;
                self.set_last_x_chosen();
                Done
            }
            Message::Copy => {
                self.copy();
                Done
            }
            Message::CopyAllowLine => {
                self.copy_allow_line();
                Done
            }
            Message::CutAllowLine => {
                self.cut_allow_line()?;
                self.set_last_x_chosen();
                Done
            }
            Message::GetCopySeparator => {
                // SAFETY: null or a buffer for the text and a NUL.
                Value(unsafe { p.write_string(&self.model().copy_separator) })
            }
            Message::SetCopySeparator => {
                // SAFETY: text with a NUL.
                self.model_mut().copy_separator = unsafe { p.text() }.unwrap_or_default().to_vec();
                Done
            }
            Message::CopyRange => {
                self.copy_range_to_clipboard(p.position(), p.l);
                Done
            }
            Message::CopyText => {
                // SAFETY: a sized buffer.
                self.copy_text(unsafe { p.sized_text() });
                Done
            }
            Message::Paste => {
                self.paste()?;
                if matches!(self.caret_sticky.get(), CaretSticky::Off | CaretSticky::WhiteSpace) {
                    self.set_last_x_chosen();
                }
                self.ensure_caret_visible();
                Done
            }
            Message::CanPaste => Reply::flag(self.can_paste()),
            Message::Clear => {
                self.clear()?;
                self.set_last_x_chosen();
                self.ensure_caret_visible();
                Done
            }
            Message::SetPasteConvertEndings => {
                self.convert_pastes.set(p.w_true());
                Done
            }
            Message::GetPasteConvertEndings => Reply::flag(self.convert_pastes.get()),

            // Undo
            Message::Undo => {
                self.undo()?;
                self.set_last_x_chosen();
                Done
            }
            Message::Redo => {
                self.redo()?;
                Done
            }
            Message::CanUndo => Reply::flag(doc.can_undo() && !doc.is_read_only()),
            Message::CanRedo => Reply::flag(doc.can_redo() && !doc.is_read_only()),
            Message::EmptyUndoBuffer => {
                doc.delete_undo_history();
                Value(0)
            }
            Message::GetModify => Reply::flag(!doc.is_save_point()),
            Message::SetSavePoint => {
                doc.set_save_point();
                Done
            }
            Message::SetUndoCollection => {
                doc.set_undo_collection(p.w_true());
                Value(0)
            }
            Message::GetUndoCollection => Reply::flag(doc.is_collecting_undo()),
            Message::BeginUndoAction => {
                doc.begin_undo_action(false);
                Value(0)
            }
            Message::EndUndoAction => {
                doc.end_undo_action();
                Value(0)
            }
            Message::AddUndoAction => {
                doc.add_undo_action(p.position(), p.l & UNDO_MAY_COALESCE != 0);
                Done
            }
            Message::GetUndoSequence => Reply::int(doc.undo_sequence_depth()),
            Message::GetUndoActions => Reply::int(doc.undo_actions()),
            Message::SetUndoSavePoint => {
                doc.set_undo_save_point(p.w_int());
                Done
            }
            Message::GetUndoSavePoint => Reply::int(doc.undo_save_point()),
            Message::SetUndoDetach => {
                doc.set_undo_detach(p.w_int());
                Done
            }
            Message::GetUndoDetach => Reply::int(doc.undo_detach()),
            Message::SetUndoTentative => {
                doc.set_undo_tentative(p.w_int());
                Done
            }
            Message::GetUndoTentative => Reply::int(doc.undo_tentative()),
            Message::SetUndoCurrent => {
                doc.set_undo_current(p.w_int())?;
                Done
            }
            Message::GetUndoCurrent => Reply::int(doc.undo_current()),
            Message::GetUndoActionType => Reply::int(doc.undo_action_type(p.w_int())),
            Message::GetUndoActionPosition => Value(doc.undo_action_position(p.w_int())),
            // SAFETY: null or a buffer for the text.
            Message::GetUndoActionText => Value(unsafe { p.write_bytes(doc.undo_action_text(p.w_int())) }),
            Message::PushUndoActionType => {
                doc.push_undo_action_type(p.w_int(), p.l);
                Done
            }
            Message::ChangeLastUndoActionText => {
                // SAFETY: a sized buffer.
                doc.change_last_undo_action_text(unsafe { p.sized_text() });
                Done
            }
            Message::SetChangeHistory => {
                self.model_mut().change_history_option = p.w_int();
                doc.change_history_set(p.w & 1 != 0);
                Done
            }
            Message::GetChangeHistory => Reply::int(self.model().change_history_option),
            Message::SetUndoSelectionHistory => {
                self.model_mut().change_undo_selection_history(p.w_int());
                Done
            }
            Message::GetUndoSelectionHistory => Reply::int(self.model().undo_selection_history_option),

            // Searching
            Message::FindText => {
                // SAFETY: null or the structure, whose text is null or has a NUL.
                Value(unsafe {
                    let ft = p.l as *mut TextToFind;
                    let found = if ft.is_null() { None } else { self.find_range((*ft).chrg.full(), c_text((*ft).text), p.w_int())? };
                    found.map_or(INVALID_POSITION, |found| {
                        (*ft).chrg_text.cp_min = found.cp_min as i32;
                        (*ft).chrg_text.cp_max = found.cp_max as i32;
                        found.cp_min
                    })
                })
            }
            Message::FindTextFull => {
                // SAFETY: as for `FindText`.
                Value(unsafe {
                    let ft = p.l as *mut TextToFindFull;
                    let found = if ft.is_null() { None } else { self.find_range((*ft).chrg, c_text((*ft).text), p.w_int())? };
                    found.map_or(INVALID_POSITION, |found| {
                        (*ft).chrg_text = found;
                        found.cp_min
                    })
                })
            }
            Message::SearchAnchor => {
                self.anchor_search();
                Done
            }
            // SAFETY: text with a NUL.
            Message::SearchNext | Message::SearchPrev => Value(self.search_text(message, p.w_int(), unsafe { p.text() }.unwrap_or_default())?),
            // SAFETY: a sized buffer.
            Message::SearchInTarget => Value(self.search_in_target(unsafe { p.sized_text() })?),
            Message::SetSearchFlags => {
                self.search_flags.set(p.w_int());
                Done
            }
            Message::GetSearchFlags => Reply::int(self.search_flags.get()),
            Message::GetTag => {
                let tag = self.get_tag(p.w_int())?;
                // SAFETY: null or a buffer for the text and a NUL.
                Value(unsafe { p.write_string(&tag) })
            }

            // The target
            Message::SetTargetStart => {
                self.change_target(|target| target.start.set_position(p.position()));
                Done
            }
            Message::GetTargetStart => Value(self.target_range.get().start.position()),
            Message::SetTargetStartVirtualSpace => {
                self.change_target(|target| target.start.set_virtual_space(p.position()));
                Done
            }
            Message::GetTargetStartVirtualSpace => Value(self.target_range.get().start.virtual_space()),
            Message::SetTargetEnd => {
                self.change_target(|target| target.end.set_position(p.position()));
                Done
            }
            Message::GetTargetEnd => Value(self.target_range.get().end.position()),
            Message::SetTargetEndVirtualSpace => {
                self.change_target(|target| target.end.set_virtual_space(p.position()));
                Done
            }
            Message::GetTargetEndVirtualSpace => Value(self.target_range.get().end.virtual_space()),
            Message::SetTargetRange => {
                self.change_target(|target| {
                    target.start.set_position(p.position());
                    target.end.set_position(p.l);
                });
                Done
            }
            Message::TargetWholeDocument => {
                self.change_target(|target| {
                    target.start.set_position(0);
                    target.end.set_position(doc.length());
                });
                Done
            }
            Message::TargetFromSelection => {
                let range_main = self.range_main();
                self.change_target(|target| {
                    target.start = range_main.start();
                    target.end = range_main.end();
                });
                Done
            }
            // SAFETY (the three below): a sized buffer or text with a NUL.
            Message::ReplaceTarget => Value(self.replace_target(ReplaceType::Basic, unsafe { p.view() })?),
            Message::ReplaceTargetRE => Value(self.replace_target(ReplaceType::Patterns, unsafe { p.view() })?),
            Message::ReplaceTargetMinimal => Value(self.replace_target(ReplaceType::Minimal, unsafe { p.view() })?),

            // Positions
            Message::PositionBefore => Value(doc.move_position_outside_char(p.position().wrapping_sub(1), -1, true)),
            Message::PositionAfter => Value(doc.move_position_outside_char(p.position().wrapping_add(1), 1, true)),
            Message::PositionRelative => Value(doc.get_relative_position(p.position(), p.l).clamp(0, doc.length())),
            Message::PositionRelativeCodeUnits => Value(doc.get_relative_position_utf16(p.position(), p.l).clamp(0, doc.length())),
            Message::WordStartPosition => Value(doc.extend_word_select(p.position(), -1, p.l_true())),
            Message::WordEndPosition => Value(doc.extend_word_select(p.position(), 1, p.l_true())),
            Message::IsRangeWord => Reply::flag(doc.is_word_at(p.position(), p.l)),
            Message::GetColumn => Value(doc.get_column(p.position())),
            Message::FindColumn => Value(doc.find_column(p.line(), p.l)),
            Message::CountCharacters => Value(doc.count_characters(p.position(), p.l)),
            Message::CountCodeUnits => Value(doc.count_utf16(p.position(), p.l)),
            // The first parameter is the position of the character to find the brace for,
            // the second the maximum amount of text to restyle to find it
            Message::BraceMatch => Value(doc.brace_match(p.position(), p.l, 0, false)),
            Message::BraceMatchNext => Value(doc.brace_match(p.position(), 0, p.l, true)),

            // Characters
            // SAFETY (the three below): null or a buffer for at most 256 characters.
            Message::GetWordChars => Value(unsafe { p.write_bytes(&doc.get_chars_of_class(CharacterClass::Word)) }),
            Message::GetWhitespaceChars => Value(unsafe { p.write_bytes(&doc.get_chars_of_class(CharacterClass::Space)) }),
            Message::GetPunctuationChars => Value(unsafe { p.write_bytes(&doc.get_chars_of_class(CharacterClass::Punctuation)) }),
            Message::SetWordChars | Message::SetWhitespaceChars | Message::SetPunctuationChars => {
                let class = match message {
                    Message::SetWordChars => {
                        doc.set_default_char_classes(false);
                        CharacterClass::Word
                    }
                    Message::SetWhitespaceChars => CharacterClass::Space,
                    _ => CharacterClass::Punctuation,
                };
                // SAFETY: null or text with a NUL.
                let Some(chars) = (unsafe { p.text() }) else {
                    return Ok(Value(0));
                };
                doc.set_char_classes(chars, class);
                Done
            }
            Message::SetCharsDefault => {
                doc.set_default_char_classes(true);
                Done
            }
            Message::SetCharacterCategoryOptimization => {
                doc.set_character_category_optimization(p.w_int());
                Done
            }
            Message::GetCharacterCategoryOptimization => Reply::int(doc.character_category_optimization()),

            // Styling
            Message::ClearDocumentStyle => {
                self.clear_document_style();
                Value(0)
            }
            Message::GetEndStyled => Value(doc.get_end_styled()),
            Message::StartStyling => {
                doc.start_styling(p.position());
                Done
            }
            Message::SetStyling => {
                if p.position() < 0 {
                    self.error_status.set(Status::FAILURE);
                } else {
                    doc.set_style_for(p.position(), p.l as u8);
                }
                Done
            }
            Message::SetStylingEx => {
                // Specify a complete styling buffer
                if p.l == 0 {
                    return Ok(Value(0));
                }
                // SAFETY: a sized buffer.
                let styles = unsafe { p.sized_text() };
                doc.set_styles(styles.len() as Position, styles);
                Done
            }
            Message::ChangeLexerState => {
                doc.change_lexer_state(p.position(), p.l);
                Done
            }

            // Indicators
            Message::SetIndicatorCurrent => {
                doc.decoration_set_current_indicator(p.w_int());
                Done
            }
            Message::GetIndicatorCurrent => Reply::int(doc.decorations.current_indicator()),
            Message::SetIndicatorValue => {
                doc.decorations.set_current_value(p.w_int());
                Done
            }
            Message::GetIndicatorValue => Reply::int(doc.decorations.current_value()),
            Message::IndicatorFillRange => {
                let value = doc.decorations.current_value();
                doc.decoration_fill_range(p.position(), value, p.l);
                Done
            }
            Message::IndicatorClearRange => {
                doc.decoration_fill_range(p.position(), 0, p.l);
                Done
            }
            Message::IndicatorAllOnFor => Reply::int(doc.decorations.all_on_for(p.position())),
            Message::IndicatorValueAt => Reply::int(doc.decorations.value_at(p.w_int(), p.l)),
            Message::IndicatorStart => Value(doc.decorations.start(p.w_int(), p.l)),
            Message::IndicatorEnd => Value(doc.decorations.end(p.w_int(), p.l)),
            _ => Elsewhere,
        })
    }
}
