// Smart Home and paragraph navigation over Scintilla's native line index.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

use std::{ffi::c_void, slice};

#[derive(Clone, Copy)]
#[repr(C)]
struct LineRange {
    start: isize,
    end: isize,
}

struct Text<'a> {
    left: &'a [u8],
    right: &'a [u8],
}

impl Text<'_> {
    fn leading_end(&self, line: LineRange) -> isize {
        if line.end <= line.start {
            return line.start;
        }
        let start = line.start as usize;
        let end = line.end as usize;
        let split = self.left.len();
        let left = &self.left[start.min(split)..end.min(split)];
        let right = &self.right[start.saturating_sub(split)..end.saturating_sub(split)];
        line.start
            + left
                .iter()
                .chain(right)
                .take_while(|&&byte| matches!(byte, b' ' | b'\t'))
                .count() as isize
    }
}

unsafe fn view<'a>(bytes: *const u8, length: usize) -> &'a [u8] {
    if length == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(bytes, length) }
    }
}

type LineAt = unsafe extern "C" fn(*mut c_void, isize) -> LineRange;

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_leading_end(
    left: *const u8,
    left_length: usize,
    right: *const u8,
    right_length: usize,
    line: LineRange,
) -> isize {
    let text = Text {
        left: unsafe { view(left, left_length) },
        right: unsafe { view(right, right_length) },
    };
    text.leading_end(line)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_paragraph(
    left: *const u8,
    left_length: usize,
    right: *const u8,
    right_length: usize,
    position: isize,
    mut line: isize,
    lines: isize,
    down: bool,
    context: *mut c_void,
    get_line: LineAt,
) -> isize {
    let text = Text {
        left: unsafe { view(left, left_length) },
        right: unsafe { view(right, right_length) },
    };
    let range = |line| unsafe { get_line(context, line) };
    let white = |line| {
        let range = range(line);
        (range.start >= 0).then(|| text.leading_end(range) >= range.end)
    };

    if down {
        for blank in [false, true] {
            while line < lines {
                match white(line) {
                    Some(current) if current == blank => line += 1,
                    Some(_) => break,
                    None => return position,
                }
            }
        }
        return if line < lines {
            range(line).start
        } else {
            range(line - 1).end
        };
    }

    let current = range(line);
    if current.start < 0 {
        return position;
    }
    if current.start == position {
        line -= 1;
    }
    for blank in [true, false] {
        while line >= 0 {
            match white(line) {
                Some(current) if current == blank => line -= 1,
                Some(_) => break,
                None => return position,
            }
        }
    }
    range(line + 1).start
}
