// Case-sensitive document search with Scintilla's UTF-8 and DBCS byte boundaries.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

use crate::scintilla_unicode::{INVALID, WIDTH_MASK, classify, lead_width};
use std::{
    ffi::{c_int, c_void},
    slice,
};

const UTF8: c_int = 65001;
type WordCheck = unsafe extern "C" fn(*mut c_void, isize) -> c_int;

unsafe extern "C" {
    fn notex_scintilla_dbcs_lead(page: c_int, byte: u8) -> bool;
    fn notex_scintilla_dbcs_trail(page: c_int, byte: u8) -> bool;
}

unsafe fn view<'a>(pointer: *const u8, length: usize) -> &'a [u8] {
    if length == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(pointer, length) }
    }
}

struct Text<'a> {
    left: &'a [u8],
    right: &'a [u8],
    length: isize,
    page: c_int,
}

impl Text<'_> {
    fn byte(&self, position: isize) -> u8 {
        if position < 0 {
            return 0;
        }
        let position = position as usize;
        if position < self.left.len() {
            self.left[position]
        } else {
            self.right
                .get(position - self.left.len())
                .copied()
                .unwrap_or(0)
        }
    }

    fn utf8_width(&self, position: isize) -> Option<isize> {
        let mut bytes = [0; 4];
        bytes[0] = self.byte(position);
        let width = lead_width(bytes[0]);
        for (offset, byte) in bytes[1..width].iter_mut().enumerate() {
            *byte = self.byte(position + offset as isize + 1);
        }
        let status = classify(&bytes[..width]);
        (status & INVALID == 0).then_some((status & WIDTH_MASK) as isize)
    }

    fn utf8_start(&self, position: isize) -> isize {
        if !is_trail(self.byte(position)) {
            return position;
        }
        let mut trail = position;
        while trail > 0 && position - trail < 4 && is_trail(self.byte(trail - 1)) {
            trail -= 1;
        }
        let start = (trail - 1).max(0);
        let width = lead_width(self.byte(start)) as isize;
        if width > 1 && position - start < width && self.utf8_width(start).is_some() {
            start
        } else {
            position
        }
    }

    fn dbcs_lead(&self, position: isize) -> bool {
        unsafe { notex_scintilla_dbcs_lead(self.page, self.byte(position)) }
    }

    fn dbcs_pair(&self, position: isize) -> bool {
        self.dbcs_lead(position)
            && unsafe { notex_scintilla_dbcs_trail(self.page, self.byte(position + 1)) }
    }

    fn dbcs_previous(&self, position: isize) -> isize {
        if self.dbcs_lead(position - 1) {
            return position - 1 - isize::from(self.dbcs_pair(position - 2));
        }
        let mut previous = position - 2;
        while previous >= 0 && self.dbcs_lead(previous) {
            previous -= 1;
        }
        let pair = (position - previous) & 1 == 1 && self.dbcs_pair(position - 2);
        position - 1 - isize::from(pair)
    }

    fn step(&self, position: isize, forward: bool) -> isize {
        let increment = if forward { 1 } else { -1 };
        let nearby = position + increment;
        if nearby <= 0 || nearby >= self.length {
            return nearby.clamp(0, self.length);
        }
        if self.page == UTF8 {
            if forward {
                position + self.utf8_width(position).unwrap_or(1)
            } else {
                self.utf8_start(nearby)
            }
        } else if forward {
            (position + 1 + isize::from(self.dbcs_pair(position))).min(self.length)
        } else {
            self.dbcs_previous(position)
        }
    }
}

fn is_trail(byte: u8) -> bool {
    matches!(byte, 0x80..=0xbf)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_find_at_boundaries(
    left: *const u8,
    left_length: usize,
    right: *const u8,
    right_length: usize,
    page: c_int,
    mut position: isize,
    end: isize,
    limit: isize,
    forward: bool,
    pattern: *const u8,
    pattern_length: usize,
    context: *mut c_void,
    accepts: Option<WordCheck>,
) -> isize {
    let (left, right, pattern) = unsafe {
        (
            view(left, left_length),
            view(right, right_length),
            view(pattern, pattern_length),
        )
    };
    let Some((&needle, suffix)) = pattern.split_first() else {
        return position;
    };
    let text = Text {
        left,
        right,
        length: (left.len() + right.len()) as isize,
        page,
    };
    while if forward {
        position < end
    } else {
        position >= end
    } {
        let byte = text.byte(position);
        if byte == needle
            && position <= limit - pattern_length as isize
            && suffix
                .iter()
                .enumerate()
                .all(|(offset, &expected)| text.byte(position + offset as isize + 1) == expected)
        {
            match accepts.map_or(1, |accept| unsafe { accept(context, position) }) {
                1 => return position,
                -1 => return -1,
                _ => (),
            }
        }
        let next = if forward && byte.is_ascii() {
            position + 1
        } else if page == 0 {
            position + if forward { 1 } else { -1 }
        } else {
            text.step(position, forward)
        };
        if next == position {
            break;
        }
        position = next;
    }
    -1
}
