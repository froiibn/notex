// Character positions in the native Scintilla split buffer.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

use crate::scintilla_unicode::{INVALID, WIDTH_MASK, classify, lead_width};
use std::{ffi::c_int, slice};

const UTF8: c_int = 65001;
const INVALID_POSITION: isize = -1;

unsafe extern "C" {
    fn notex_scintilla_dbcs_lead(page: c_int, byte: u8) -> bool;
    fn notex_scintilla_dbcs_trail(page: c_int, byte: u8) -> bool;
}

#[repr(C)]
struct SplitView {
    left: *const u8,
    left_length: usize,
    right: *const u8,
    right_length: usize,
}

struct Text<'a> {
    left: &'a [u8],
    right: &'a [u8],
    length: isize,
}

impl SplitView {
    unsafe fn text(&self) -> Text<'_> {
        unsafe fn part<'a>(bytes: *const u8, length: usize) -> &'a [u8] {
            if length == 0 {
                &[]
            } else {
                unsafe { slice::from_raw_parts(bytes, length) }
            }
        }
        Text {
            left: unsafe { part(self.left, self.left_length) },
            right: unsafe { part(self.right, self.right_length) },
            length: (self.left_length + self.right_length) as isize,
        }
    }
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

    fn utf8_width(&self, position: isize, lead: u8) -> Option<isize> {
        let mut bytes = [lead, 0, 0, 0];
        let length = lead_width(lead);
        for (offset, byte) in bytes[1..length].iter_mut().enumerate() {
            *byte = self.byte(position + offset as isize + 1);
        }
        let status = classify(&bytes[..length]);
        (status & INVALID == 0).then_some((status & WIDTH_MASK) as isize)
    }

    fn utf8_boundary(&self, position: isize) -> (isize, Option<isize>) {
        let mut trail = position;
        while trail > 0 && position - trail < 4 && is_trail(self.byte(trail - 1)) {
            trail -= 1;
        }
        let start = if trail > 0 { trail - 1 } else { trail };
        let lead = self.byte(start);
        let width = lead_width(lead) as isize;
        let end = (width > 1 && position - start < width)
            .then(|| self.utf8_width(start, lead))
            .flatten()
            .map(|width| start + width);
        (start, end)
    }

    fn dbcs_lead(&self, page: c_int, position: isize) -> bool {
        unsafe { notex_scintilla_dbcs_lead(page, self.byte(position)) }
    }

    fn dbcs_pair(&self, page: c_int, position: isize) -> bool {
        self.dbcs_lead(page, position)
            && unsafe { notex_scintilla_dbcs_trail(page, self.byte(position + 1)) }
    }

    fn next(&self, page: c_int, position: isize, forward: bool) -> isize {
        let adjacent = position.saturating_add(if forward { 1 } else { -1 });
        if adjacent <= 0 || adjacent >= self.length {
            return adjacent.clamp(0, self.length);
        }
        if page == 0 {
            return adjacent;
        }
        if page == UTF8 {
            if forward {
                let byte = self.byte(position);
                if byte.is_ascii() {
                    return adjacent;
                }
                return position + self.utf8_width(position, byte).unwrap_or(1);
            }
            if is_trail(self.byte(adjacent)) {
                let (start, end) = self.utf8_boundary(adjacent);
                if end.is_some() {
                    return start;
                }
            }
            return adjacent;
        }
        if forward {
            return (adjacent + isize::from(self.dbcs_pair(page, position))).min(self.length);
        }
        if self.dbcs_lead(page, adjacent) {
            return adjacent - isize::from(self.dbcs_pair(page, adjacent - 1));
        }
        let mut previous = adjacent - 1;
        while previous >= 0 && self.dbcs_lead(page, previous) {
            previous -= 1;
        }
        let pair = (position - previous) & 1 == 1 && self.dbcs_pair(page, adjacent - 1);
        adjacent - isize::from(pair)
    }

    fn outside(&self, page: c_int, position: isize, forward: bool, check_line_end: bool) -> isize {
        if position <= 0 || position >= self.length {
            return position.clamp(0, self.length);
        }
        if check_line_end && self.byte(position - 1) == b'\r' && self.byte(position) == b'\n' {
            return position + if forward { 1 } else { -1 };
        }
        if page == UTF8 {
            if is_trail(self.byte(position)) {
                let (start, end) = self.utf8_boundary(position);
                if let Some(end) = end {
                    return if forward { end } else { start };
                }
            }
        } else if page != 0 {
            let mut checked = position;
            while checked > 0 && self.dbcs_lead(page, checked - 1) {
                checked -= 1;
            }
            while checked < position {
                let next = checked + 1 + isize::from(self.dbcs_pair(page, checked));
                if next == position {
                    return position;
                }
                if next > position {
                    return if forward { next } else { checked };
                }
                checked = next;
            }
        }
        position
    }

    fn relative(&self, page: c_int, mut position: isize, offset: isize, utf16: bool) -> isize {
        if page == 0 {
            return position
                .checked_add(offset)
                .filter(|position| (0..=self.length).contains(position))
                .unwrap_or(INVALID_POSITION);
        }
        let mut remaining = offset.unsigned_abs();
        while remaining != 0 {
            let next = self.next(page, position, offset > 0);
            if next == position {
                return INVALID_POSITION;
            }
            let units = 1 + usize::from(utf16 && position.abs_diff(next) > 3);
            if units > remaining {
                return INVALID_POSITION;
            }
            remaining -= units;
            position = next;
        }
        position
    }
}

fn is_trail(byte: u8) -> bool {
    matches!(byte, 0x80..=0xbf)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_in_good_utf8(
    view: SplitView,
    position: isize,
    start: *mut isize,
    end: *mut isize,
) -> bool {
    let (actual_start, actual_end) = unsafe { view.text() }.utf8_boundary(position);
    unsafe { *start = actual_start };
    if let Some(actual_end) = actual_end {
        unsafe { *end = actual_end };
        true
    } else {
        false
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_next_position(
    view: SplitView,
    page: c_int,
    position: isize,
    direction: c_int,
) -> isize {
    unsafe { view.text() }.next(page, position, direction > 0)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_position_outside_char(
    view: SplitView,
    page: c_int,
    position: isize,
    direction: isize,
    check_line_end: bool,
) -> isize {
    unsafe { view.text() }.outside(page, position, direction > 0, check_line_end)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_position_relative(
    view: SplitView,
    page: c_int,
    position: isize,
    offset: isize,
    utf16: bool,
) -> isize {
    unsafe { view.text() }.relative(page, position, offset, utf16)
}

#[repr(C)]
struct DecodedBefore {
    value: u32,
    width: u32,
}

impl DecodedBefore {
    const EMPTY: Self = Self {
        value: 0xfffd,
        width: 0,
    };
    const INVALID: Self = Self {
        value: 0xfffd,
        width: 1,
    };

    fn single(byte: u8) -> Self {
        Self {
            value: u32::from(byte),
            width: 1,
        }
    }
}

impl Text<'_> {
    fn before(&self, page: c_int, position: isize) -> DecodedBefore {
        if position <= 0 {
            return DecodedBefore::EMPTY;
        }
        let adjacent = position - 1;
        let previous = self.byte(adjacent);
        if page == 0 {
            return DecodedBefore::single(previous);
        }
        if page == UTF8 {
            if previous.is_ascii() {
                return DecodedBefore::single(previous);
            }
            if is_trail(previous) {
                let (start, end) = self.utf8_boundary(adjacent);
                if let Some(end) = end {
                    let mut bytes = [0; 4];
                    let width = (end - start) as usize;
                    for (offset, byte) in bytes[..width].iter_mut().enumerate() {
                        *byte = self.byte(start + offset as isize);
                    }
                    return DecodedBefore {
                        value: crate::scintilla_unicode::decode(&bytes[..width]),
                        width: width as u32,
                    };
                }
            }
            return DecodedBefore::INVALID;
        }
        let start = self.next(page, position, false);
        if start >= self.length {
            return DecodedBefore::EMPTY;
        }
        let lead = self.byte(start);
        if !lead.is_ascii() && self.dbcs_pair(page, start) {
            DecodedBefore {
                value: (u32::from(lead) << 8) | u32::from(self.byte(start + 1)),
                width: 2,
            }
        } else {
            DecodedBefore::single(lead)
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_character_before(
    view: SplitView,
    page: c_int,
    position: isize,
) -> DecodedBefore {
    unsafe { view.text() }.before(page, position)
}
