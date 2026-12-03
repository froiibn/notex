// Row selection and rectangles for Scintilla's multiline annotations.
// Copyright 1998-2003 by Neil Hodgson. See ../../scintilla/License.txt.

use std::{ffi::c_int, slice};

#[repr(C)]
struct Annotation {
    left: f64,
    right: f64,
    text_left: f64,
    start: usize,
    length: usize,
    width: c_int,
    border_top: bool,
    border_bottom: bool,
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_multiline_annotation_layout(
    pointer: *const u8,
    length: usize,
    row: c_int,
    rows: c_int,
    indentation: c_int,
    space_width: f64,
    origin: c_int,
    client_right: f64,
    measured_width: c_int,
    boxed_or_indented: bool,
    drawing_background: bool,
) -> Annotation {
    let (start, row_length) = if length == 0 {
        (0, 0)
    } else {
        let text = unsafe { slice::from_raw_parts(pointer, length) };
        let line = text
            .split(|&byte| byte == b'\n')
            .nth(row.max(0) as usize)
            .unwrap_or(&text[length..]);
        // A selected row, including a final empty row, is a subslice of text.
        let start = unsafe { line.as_ptr().offset_from(text.as_ptr()) } as usize;
        (start, line.len())
    };
    let (left, right, width) = if boxed_or_indented {
        let indent = (f64::from(indentation) * space_width) as c_int;
        let width = measured_width.saturating_add((space_width * 2.0) as c_int);
        let left = f64::from(origin.saturating_add(indent));
        (left, left + f64::from(width), width)
    } else {
        (f64::from(origin), client_right, measured_width)
    };
    Annotation {
        left,
        right,
        text_left: if boxed_or_indented && drawing_background {
            left + space_width
        } else {
            left
        },
        start,
        length: row_length,
        width,
        border_top: row == 0,
        border_bottom: row == rows.saturating_sub(1),
    }
}
