// Rust port of the indentation, column and line end helpers of Scintilla's Document.cxx.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::{Document, DocumentError, EndOfLine};
use crate::sci::cell_buffer::SplitView;
use crate::sci::character_type::is_space_or_tab;
use crate::sci::uni_conversion::utf8_is_ascii;
use crate::sci::{Line, Position, INVALID_POSITION};

/// The original divides by the tab size; a size below 1 is undefined there and is
/// treated as 1 here.
fn tab_size(size: Position) -> Position {
    size.max(1)
}

const fn next_tab_unchecked(pos: Position, tab_size: Position) -> Position {
    ((pos / tab_size) + 1) * tab_size
}

fn next_tab(pos: Position, size: Position) -> Position {
    next_tab_unchecked(pos, tab_size(size))
}

fn previous_tab(pos: Position, size: Position) -> Position {
    let size = tab_size(size);
    ((pos - 1) / size) * size
}

fn create_indentation(mut indent: Position, size: i32, insert_spaces: bool) -> Vec<u8> {
    let size = tab_size(size as Position);
    let mut indentation = Vec::new();
    if !insert_spaces {
        while indent >= size {
            indentation.push(b'\t');
            indent -= size;
        }
    }
    while indent > 0 {
        indentation.push(b' ');
        indent -= 1;
    }
    indentation
}

const fn eol_for_mode(eol_mode: EndOfLine) -> &'static [u8] {
    match eol_mode {
        EndOfLine::CrLf => b"\r\n",
        EndOfLine::Cr => b"\r",
        _ => b"\n",
    }
}

/// Convert line endings for a piece of text to a particular mode. Stops at the end
/// of `s` or when a NUL is found.
pub fn transform_line_ends(s: &[u8], eol_mode_wanted: EndOfLine) -> Vec<u8> {
    let mut dest = Vec::new();
    let eol = eol_for_mode(eol_mode_wanted);
    let mut i = 0;
    while i < s.len() && s[i] != 0 {
        if s[i] == b'\n' || s[i] == b'\r' {
            dest.extend_from_slice(eol);
            if s[i] == b'\r' && i + 1 < s.len() && s[i + 1] == b'\n' {
                i += 1;
            }
        } else {
            dest.push(s[i]);
        }
        i += 1;
    }
    dest
}

impl Document {
    pub fn indent_size(&self) -> i32 {
        self.actual_indent_in_chars
    }

    pub fn del_char(&mut self, pos: Position) {
        let len = self.len_char(pos) as Position;
        self.delete_chars(pos, len);
    }

    pub fn del_char_back(&mut self, pos: Position) {
        if pos <= 0 {
            return;
        }
        if self.is_crlf(pos - 2) {
            self.delete_chars(pos - 2, 2);
        } else if self.dbcs_code_page != 0 {
            let start_char = self.next_position(pos, -1);
            self.delete_chars(start_char, pos - start_char);
        } else {
            self.delete_chars(pos - 1, 1);
        }
    }

    /// Returns a valid position only for complex cases where changing indentation may
    /// have replaced text so the automatic selection movement may be wrong.
    pub fn back_space(&mut self, pos: Position, allow_line_start_deletion: bool) -> Result<Position, DocumentError> {
        let line_current_pos = self.sci_line_from_position(pos);
        if allow_line_start_deletion || self.line_start(line_current_pos) != pos {
            let column = self.get_column(pos);
            let indentation = self.get_line_indentation(line_current_pos);
            if column <= indentation as Position && column > 0 && self.backspace_unindents {
                let indent = previous_tab(indentation as Position, self.indent_size() as Position);
                return self.set_line_indentation(line_current_pos, indent);
            }
            self.del_char_back(pos);
        }
        Ok(INVALID_POSITION)
    }

    pub fn get_line_indentation(&self, line: Line) -> i32 {
        let mut indent: i32 = 0;
        if line >= 0 && line < self.lines_total() {
            let line_start = self.line_start(line);
            let length = self.length();
            for i in line_start..length {
                let ch = self.cb.char_at(i);
                if ch == b' ' {
                    indent += 1;
                } else if ch == b'\t' {
                    indent = next_tab(indent as Position, self.tab_in_chars as Position) as i32;
                } else {
                    return indent;
                }
            }
        }
        indent
    }

    pub fn set_line_indentation(&mut self, line: Line, indent: Position) -> Result<Position, DocumentError> {
        let indent_of_line = self.get_line_indentation(line);
        let indent = indent.max(0);
        if indent != indent_of_line as Position {
            let linebuf = create_indentation(indent, self.tab_in_chars, !self.use_tabs);
            let this_line_start = self.line_start(line);
            let indent_pos = self.get_line_indent_position(line);
            return self.undo_group(true, |doc| {
                doc.delete_chars(this_line_start, indent_pos - this_line_start);
                Ok(this_line_start + doc.insert_string(this_line_start, &linebuf)?)
            });
        }
        Ok(self.get_line_indent_position(line))
    }

    pub fn get_line_indent_position(&self, line: Line) -> Position {
        if line < 0 {
            return 0;
        }
        let mut pos = self.cb.line_start(line);
        let length = self.length();
        while pos < length && is_space_or_tab(i32::from(self.cb.char_at(pos))) {
            pos += 1;
        }
        pos
    }

    pub fn get_column(&self, pos: Position) -> Position {
        let mut column = 0;
        let line = self.sci_line_from_position(pos);
        let length = self.length();
        let pos = pos.min(length);
        let mut i = self.cb.line_start(line);
        let view = self.cb.all_view();
        while i < pos {
            // Each plain ASCII character is one column: count a run of them at once, which
            // keeps the caret column of a very long line cheap.
            let run = plain_ascii_run(&view, i, pos);
            if run != 0 {
                column += run;
                i += run;
                continue;
            }
            let ch = self.cb.char_at(i);
            if ch == b'\t' {
                column = next_tab(column, self.tab_in_chars as Position);
                i += 1;
            } else if ch == b'\n' || ch == b'\r' {
                return column;
            } else if utf8_is_ascii(ch) {
                column += 1;
                i += 1;
            } else {
                i = self.next_position(i, 1);
                if i > pos {
                    // For pos inside multibyte character report column before
                    return column;
                }
                column += 1;
            }
        }
        column
    }

    pub fn count_characters(&self, start_pos: Position, end_pos: Position) -> Position {
        let start_pos = self.move_position_outside_char(start_pos, 1, false);
        let end_pos = self.move_position_outside_char(end_pos, -1, false);
        let mut count = 0;
        let mut i = start_pos;
        while i < end_pos {
            count += 1;
            i = self.next_position(i, 1);
        }
        count
    }

    pub fn count_utf16(&self, start_pos: Position, end_pos: Position) -> Position {
        let start_pos = self.move_position_outside_char(start_pos, 1, false);
        let end_pos = self.move_position_outside_char(end_pos, -1, false);
        let mut count = 0;
        let mut i = start_pos;
        while i < end_pos {
            count += 1;
            let next = self.next_position(i, 1);
            if next - i > 3 {
                count += 1;
            }
            i = next;
        }
        count
    }

    pub fn find_column(&self, line: Line, column: Position) -> Position {
        let mut position = self.cb.line_start(line);
        let end_pos = self.cb.line_end(line);
        let mut column_current = 0;
        while column_current < column && position < end_pos {
            let ch = self.cb.char_at(position);
            if ch == b'\t' {
                column_current = next_tab(column_current, self.tab_in_chars as Position);
                if column_current > column {
                    return position;
                }
                position += 1;
            } else if utf8_is_ascii(ch) {
                column_current += 1;
                position += 1;
            } else {
                column_current += 1;
                position = self.next_position(position, 1);
            }
        }
        position
    }

    /// Dedent - suck white space off the front of the line to dedent by equivalent of a tab.
    pub fn indent(&mut self, forwards: bool, line_bottom: Line, line_top: Line) -> Result<(), DocumentError> {
        let mut line = line_bottom;
        while line >= line_top {
            let indent_of_line = self.get_line_indentation(line) as Position;
            if forwards {
                if self.line_start(line) < self.line_end(line) {
                    self.set_line_indentation(line, indent_of_line + self.indent_size() as Position)?;
                }
            } else {
                self.set_line_indentation(line, indent_of_line - self.indent_size() as Position)?;
            }
            line -= 1;
        }
        Ok(())
    }

    /// Inserts `replacement`, then deletes the byte it stands for. Returns how far the last
    /// byte of the line end moved. Where the document refuses both changes (it is read
    /// only), the original also steps back over the byte it did not delete and looks at it
    /// for ever; this goes on.
    fn replace_line_end_byte(&mut self, pos: Position, replacement: &[u8]) -> Result<Position, DocumentError> {
        let inserted = self.insert_string(pos, replacement)?;
        let deleted = self.delete_chars(pos + inserted, 1);
        Ok(if deleted || inserted != 0 { inserted - 1 } else { 0 })
    }

    pub fn convert_line_ends(&mut self, eol_mode_set: EndOfLine) -> Result<(), DocumentError> {
        self.undo_group(true, |doc| {
            let mut pos = 0;
            while pos < doc.length() {
                let ch = doc.cb.char_at(pos);
                if ch == b'\r' {
                    if doc.cb.char_at(pos + 1) == b'\n' {
                        // CRLF
                        if eol_mode_set == EndOfLine::Cr {
                            doc.delete_chars(pos + 1, 1); // Delete the LF
                        } else if eol_mode_set == EndOfLine::Lf {
                            doc.delete_chars(pos, 1); // Delete the CR
                        } else {
                            pos += 1;
                        }
                    } else {
                        // CR
                        if eol_mode_set == EndOfLine::CrLf {
                            pos += doc.insert_string(pos + 1, b"\n")?; // Insert LF
                        } else if eol_mode_set == EndOfLine::Lf {
                            pos += doc.replace_line_end_byte(pos, b"\n")?;
                        }
                    }
                } else if ch == b'\n' {
                    // LF
                    if eol_mode_set == EndOfLine::CrLf {
                        pos += doc.insert_string(pos, b"\r")?; // Insert CR
                    } else if eol_mode_set == EndOfLine::Cr {
                        pos += doc.replace_line_end_byte(pos, b"\r")?;
                    }
                }
                pos += 1;
            }
            Ok(())
        })
    }

    pub fn eol_string(&self) -> &'static [u8] {
        eol_for_mode(self.eol_mode)
    }
}

/// The number of characters from `start` before `end` that are ASCII but not a tab or a
/// line end.
fn plain_ascii_run(view: &SplitView<'_>, start: Position, end: Position) -> Position {
    let plain = |byte: &&u8| utf8_is_ascii(**byte) && !matches!(**byte, b'\t' | b'\n' | b'\r');
    let (Ok(start), Ok(end)) = (usize::try_from(start), usize::try_from(end)) else {
        return 0;
    };
    let first = view.segment1.get(start..end.min(view.segment1.len())).unwrap_or_default();
    let mut run = first.iter().take_while(plain).count();
    if run == first.len() {
        let from = (start + run).saturating_sub(view.segment1.len());
        let to = end.saturating_sub(view.segment1.len()).min(view.segment2.len());
        run += view.segment2.get(from..to).unwrap_or_default().iter().take_while(plain).count();
    }
    run as Position
}
