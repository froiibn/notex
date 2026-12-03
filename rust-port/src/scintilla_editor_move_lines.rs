// Whole-line range planning for Scintilla's move-selected-lines commands.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::c_int;

#[repr(C)]
struct Lines {
    start: isize,
    selection_end: isize,
    end_line: isize,
    end_start: isize,
    following_position: isize,
    following_line: isize,
    following_start: isize,
    length: isize,
    last_start: isize,
}

#[repr(C)]
struct MoveRange {
    start: isize,
    end: isize,
    append_eol: bool,
    trim_final_eol: bool,
    active: bool,
}

#[unsafe(no_mangle)]
extern "C" fn notex_editor_move_line_range(lines: Lines, direction: c_int) -> MoveRange {
    let extend_end = lines.selection_end > lines.end_start || lines.start == lines.selection_end;
    let (end, end_line_start, append_eol) = if extend_end {
        (
            lines.following_position,
            lines.following_start,
            lines.following_position == lines.length && lines.following_line == lines.end_line,
        )
    } else {
        (lines.selection_end, lines.end_start, false)
    };

    let at_end = end == lines.length;
    let last_line_is_empty = end_line_start == lines.length;
    let can_move_empty_line_up = direction < 0 && last_line_is_empty && at_end;
    let active = !(lines.start == 0 && direction < 0
        || at_end && direction > 0 && !last_line_is_empty
        || lines.start == end && !can_move_empty_line_up);
    MoveRange {
        start: lines.start,
        end,
        append_eol,
        trim_final_eol: direction > 0 && end == lines.last_start,
        active,
    }
}
