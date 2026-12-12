// Rust port of the fold structure queries of Scintilla's Document.h/.cxx.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::Document;
use crate::sci::per_line::{FOLD_LEVEL_BASE, FOLD_LEVEL_HEADER_FLAG, FOLD_LEVEL_NUMBER_MASK, FOLD_LEVEL_WHITE_FLAG};
use crate::sci::Line;

const fn level_number_part(level: i32) -> i32 {
    level & FOLD_LEVEL_NUMBER_MASK
}

const fn level_is_whitespace(level: i32) -> bool {
    level & FOLD_LEVEL_WHITE_FLAG != 0
}

const fn level_is_header(level: i32) -> bool {
    level & FOLD_LEVEL_HEADER_FLAG != 0
}

const fn is_subordinate(level_start: i32, level_try: i32) -> bool {
    if level_is_whitespace(level_try) {
        return true;
    }
    level_number_part(level_start) < level_number_part(level_try)
}

/// The fold block around a line, for highlighting the current fold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HighlightDelimiter {
    is_enabled: bool,
    /// Begin of current fold block
    begin_fold_block: Line,
    /// End of current fold block
    end_fold_block: Line,
    /// First line that triggers repaint before starting line that determined current fold block
    first_changeable_line_before: Line,
    /// First line that triggers repaint after starting line that determined current fold block
    first_changeable_line_after: Line,
}

impl Default for HighlightDelimiter {
    fn default() -> Self {
        Self { is_enabled: false, begin_fold_block: -1, end_fold_block: -1, first_changeable_line_before: -1, first_changeable_line_after: -1 }
    }
}

impl HighlightDelimiter {
    pub fn set_enabled(&mut self, is_enabled: bool) {
        self.is_enabled = is_enabled;
    }

    pub fn set(&mut self, begin_fold_block: Line, end_fold_block: Line, first_changeable_line_before: Line, first_changeable_line_after: Line) {
        self.begin_fold_block = begin_fold_block;
        self.end_fold_block = end_fold_block;
        self.first_changeable_line_before = first_changeable_line_before;
        self.first_changeable_line_after = first_changeable_line_after;
    }

    pub fn clear(&mut self) {
        self.begin_fold_block = -1;
        self.end_fold_block = -1;
        self.first_changeable_line_before = -1;
        self.first_changeable_line_after = -1;
    }

    pub fn is_enabled(&self) -> bool {
        self.is_enabled
    }

    pub fn needs_drawing(&self, line: Line) -> bool {
        self.is_enabled && (line <= self.first_changeable_line_before || line >= self.first_changeable_line_after)
    }

    pub fn is_fold_block_highlighted(&self, line: Line) -> bool {
        self.is_enabled && self.begin_fold_block != -1 && self.begin_fold_block <= line && line <= self.end_fold_block
    }

    pub fn is_head_of_fold_block(&self, line: Line) -> bool {
        self.begin_fold_block == line && line < self.end_fold_block
    }

    pub fn is_body_of_fold_block(&self, line: Line) -> bool {
        self.begin_fold_block != -1 && self.begin_fold_block < line && line < self.end_fold_block
    }

    pub fn is_tail_of_fold_block(&self, line: Line) -> bool {
        self.begin_fold_block != -1 && self.begin_fold_block < line && line == self.end_fold_block
    }

    /// The four lines: begin and end of the block, first changeable before and after.
    pub fn lines(&self) -> [Line; 4] {
        [self.begin_fold_block, self.end_fold_block, self.first_changeable_line_before, self.first_changeable_line_after]
    }
}

impl Document {
    pub fn get_last_child(&mut self, line_parent: Line, level: Option<i32>, last_line: Line) -> Line {
        let level_start = level_number_part(level.unwrap_or_else(|| self.get_fold_level(line_parent)));
        let max_line = self.lines_total() - 1;
        let look_last_line = if last_line != -1 { max_line.min(last_line) } else { max_line };
        let mut line_max_subord = line_parent;

        // A fold start is commonly closely followed by its last child, but it could be a long distance,
        // perhaps the end of the file. This may be caused by an unbalanced fold start.
        // To reduce lexer/folder overhead use progressively larger blocks of lines.
        // First 10 grow by 1 then geometric 1.2x growth.
        let mut lines_to_style: Line = 1;
        const GROWTH_FRACTION: Line = 5;

        while line_max_subord < max_line {
            let pos_need_style = self.line_start(line_max_subord + 2);
            if pos_need_style > self.get_end_styled() {
                let pos = self.line_start(line_max_subord + lines_to_style + 1);
                self.ensure_styled_to(pos);
                lines_to_style += (lines_to_style / GROWTH_FRACTION).max(1);
            }
            if !is_subordinate(level_start, self.get_fold_level(line_max_subord + 1)) {
                break;
            }
            if line_max_subord >= look_last_line && !level_is_whitespace(self.get_fold_level(line_max_subord)) {
                break;
            }
            line_max_subord += 1;
        }
        if line_max_subord > line_parent
            && level_start > level_number_part(self.get_fold_level(line_max_subord + 1))
            // Have chewed up some whitespace that belongs to a parent so seek back
            && level_is_whitespace(self.get_fold_level(line_max_subord))
        {
            line_max_subord -= 1;
        }
        line_max_subord
    }

    pub fn get_highlight_delimiters(&mut self, highlight_delimiter: &mut HighlightDelimiter, line: Line, last_line: Line) {
        let level = self.get_fold_level(line);
        let look_last_line = line.max(last_line) + 1;

        let mut look_line = line;
        let mut look_line_level = level;
        let mut look_line_level_num = level_number_part(look_line_level);
        while look_line > 0
            && (level_is_whitespace(look_line_level)
                || (level_is_header(look_line_level) && look_line_level_num >= level_number_part(self.get_fold_level(look_line + 1))))
        {
            look_line -= 1;
            look_line_level = self.get_fold_level(look_line);
            look_line_level_num = level_number_part(look_line_level);
        }

        let mut begin_fold_block = if level_is_header(look_line_level) { look_line } else { self.get_fold_parent(look_line) };
        if begin_fold_block == -1 {
            highlight_delimiter.clear();
            return;
        }

        let mut end_fold_block = self.get_last_child(begin_fold_block, None, look_last_line);
        let mut first_changeable_line_before = -1;
        if end_fold_block < line {
            look_line = begin_fold_block - 1;
            look_line_level = self.get_fold_level(look_line);
            look_line_level_num = level_number_part(look_line_level);
            while look_line >= 0 && look_line_level_num >= FOLD_LEVEL_BASE {
                if level_is_header(look_line_level) && self.get_last_child(look_line, None, look_last_line) == line {
                    begin_fold_block = look_line;
                    end_fold_block = line;
                    first_changeable_line_before = line - 1;
                }
                if look_line > 0
                    && look_line_level_num == FOLD_LEVEL_BASE
                    && level_number_part(self.get_fold_level(look_line - 1)) > look_line_level_num
                {
                    break;
                }
                look_line -= 1;
                look_line_level = self.get_fold_level(look_line);
                look_line_level_num = level_number_part(look_line_level);
            }
        }
        if first_changeable_line_before == -1 {
            look_line = line - 1;
            look_line_level = self.get_fold_level(look_line);
            look_line_level_num = level_number_part(look_line_level);
            while look_line >= begin_fold_block {
                if level_is_whitespace(look_line_level) || look_line_level_num > level_number_part(level) {
                    first_changeable_line_before = look_line;
                    break;
                }
                look_line -= 1;
                look_line_level = self.get_fold_level(look_line);
                look_line_level_num = level_number_part(look_line_level);
            }
        }
        if first_changeable_line_before == -1 {
            first_changeable_line_before = begin_fold_block - 1;
        }

        let mut first_changeable_line_after = -1;
        look_line = line + 1;
        look_line_level = self.get_fold_level(look_line);
        look_line_level_num = level_number_part(look_line_level);
        while look_line <= end_fold_block {
            if level_is_header(look_line_level) && look_line_level_num < level_number_part(self.get_fold_level(look_line + 1)) {
                first_changeable_line_after = look_line;
                break;
            }
            look_line += 1;
            look_line_level = self.get_fold_level(look_line);
            look_line_level_num = level_number_part(look_line_level);
        }
        if first_changeable_line_after == -1 {
            first_changeable_line_after = end_fold_block + 1;
        }

        highlight_delimiter.set(begin_fold_block, end_fold_block, first_changeable_line_before, first_changeable_line_after);
    }
}
