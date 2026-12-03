// Leading whitespace and tab expansion for Scintilla documents.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

use std::{ffi::c_int, slice};

#[repr(C)]
struct Scan {
    bytes: usize,
    columns: c_int,
}

unsafe fn view<'a>(pointer: *const u8, length: usize) -> &'a [u8] {
    if length == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(pointer, length) }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_indent_scan(
    left: *const u8,
    left_length: usize,
    right: *const u8,
    right_length: usize,
    start: usize,
    tab_size: c_int,
) -> Scan {
    let (left, right) = unsafe { (view(left, left_length), view(right, right_length)) };
    let left = &left[start.min(left_length)..];
    let right = &right[start.saturating_sub(left_length).min(right_length)..];
    let whitespace = left
        .iter()
        .chain(right)
        .copied()
        .take_while(|&byte| matches!(byte, b' ' | b'\t'));
    if tab_size == 0 {
        return Scan {
            bytes: whitespace.count(),
            columns: 0,
        };
    }
    let tab_size = tab_size as isize;
    let mut bytes = 0;
    let mut columns = 0_i32;
    for byte in whitespace {
        columns = if byte == b'\t' {
            (columns as isize)
                .wrapping_div(tab_size)
                .wrapping_add(1)
                .wrapping_mul(tab_size) as c_int
        } else {
            columns.saturating_add(1)
        };
        bytes += 1;
    }
    Scan { bytes, columns }
}

#[repr(C)]
struct Indentation {
    tabs: usize,
    spaces: usize,
}

#[unsafe(no_mangle)]
extern "C" fn notex_document_indent_create(
    indent: isize,
    tab_size: c_int,
    insert_spaces: bool,
) -> Indentation {
    let indent = indent.max(0) as usize;
    if insert_spaces || tab_size <= 0 {
        return Indentation {
            tabs: 0,
            spaces: indent,
        };
    }
    let tab_size = tab_size as usize;
    Indentation {
        tabs: indent / tab_size,
        spaces: indent % tab_size,
    }
}

#[repr(u32)]
enum BackspaceLookup {
    Line,
    LineStart,
    Column,
    Indentation,
    IndentSize,
    IsCrlf,
    PreviousCharacter,
}

type BackspaceBoundary =
    unsafe extern "C" fn(*mut std::ffi::c_void, BackspaceLookup, isize, &mut isize) -> bool;

#[repr(u32)]
enum BackspaceAction {
    Skip,
    Delete,
    Unindent,
}

#[repr(C)]
struct BackspacePlan {
    action: BackspaceAction,
    line: isize,
    indentation: isize,
}

const SKIP_BACKSPACE: BackspacePlan = BackspacePlan {
    action: BackspaceAction::Skip,
    line: 0,
    indentation: 0,
};

#[repr(C)]
struct BackspaceRange {
    start: isize,
    length: isize,
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_backspace_plan(
    position: isize,
    allow_at_line_start: bool,
    unindents: bool,
    context: *mut std::ffi::c_void,
    boundary: BackspaceBoundary,
) -> BackspacePlan {
    use BackspaceLookup::{Column, IndentSize, Indentation, Line, LineStart};

    let lookup = |operation, value| {
        let mut result = 0;
        unsafe { boundary(context, operation, value, &mut result) }.then_some(result)
    };
    let plan = || {
        let line = lookup(Line, position)?;
        if !allow_at_line_start && lookup(LineStart, line)? == position {
            return Some(SKIP_BACKSPACE);
        }
        let column = lookup(Column, position)?;
        let indentation = lookup(Indentation, line)?;
        if column > 0 && column <= indentation && unindents {
            let step = lookup(IndentSize, 0)?;
            let previous = (indentation - 1)
                .checked_div(step)
                .unwrap_or(0)
                .wrapping_mul(step);
            Some(BackspacePlan {
                action: BackspaceAction::Unindent,
                line,
                indentation: previous,
            })
        } else {
            Some(BackspacePlan {
                action: BackspaceAction::Delete,
                line,
                indentation: 0,
            })
        }
    };
    plan().unwrap_or(SKIP_BACKSPACE)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_backspace_range(
    position: isize,
    multibyte: bool,
    context: *mut std::ffi::c_void,
    boundary: BackspaceBoundary,
) -> BackspaceRange {
    use BackspaceLookup::{IsCrlf, PreviousCharacter};

    let lookup = |operation, value| {
        let mut result = 0;
        unsafe { boundary(context, operation, value, &mut result) }.then_some(result)
    };
    let range = || {
        if position <= 0 {
            return None;
        }
        let start = if lookup(IsCrlf, position - 2)? != 0 {
            position - 2
        } else if multibyte {
            lookup(PreviousCharacter, position)?
        } else {
            position - 1
        };
        Some(BackspaceRange {
            start,
            length: position.wrapping_sub(start),
        })
    };
    range().unwrap_or(BackspaceRange {
        start: 0,
        length: 0,
    })
}
