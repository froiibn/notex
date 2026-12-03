// UTF-8 folded document search with Scintilla's native case-folder policy.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

use crate::scintilla_unicode::{INVALID, WIDTH_MASK, classify, lead_width};
use std::{
    ffi::{c_int, c_void},
    slice,
};

type Fold = unsafe extern "C" fn(*mut c_void, *mut u8, usize, *const u8, usize) -> usize;
type WordCheck = unsafe extern "C" fn(*mut c_void, isize, isize) -> c_int;

#[repr(C)]
struct Match {
    position: isize,
    length: isize,
}

const NO_MATCH: Match = Match {
    position: -1,
    length: 0,
};

unsafe fn view<'a>(pointer: *const u8, length: usize) -> &'a [u8] {
    if length == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(pointer, length) }
    }
}

struct Utf8View<'a> {
    left: &'a [u8],
    right: &'a [u8],
}

impl Utf8View<'_> {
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

    fn classified(&self, position: isize, lead: u8) -> ([u8; 4], c_int) {
        let mut bytes = [lead, 0, 0, 0];
        let length = lead_width(lead);
        for (offset, byte) in bytes[1..length].iter_mut().enumerate() {
            *byte = self.byte(position + offset as isize + 1);
        }
        (bytes, classify(&bytes[..length]))
    }

    fn previous(&self, position: isize) -> isize {
        let previous = position - 1;
        let length = (self.left.len() + self.right.len()) as isize;
        if previous <= 0 || previous >= length {
            return previous.clamp(0, length);
        }
        if !is_trail(self.byte(previous)) {
            return previous;
        }
        let mut trail = previous;
        while trail > 0 && previous - trail < 4 && is_trail(self.byte(trail - 1)) {
            trail -= 1;
        }
        let start = (trail - 1).max(0);
        let lead = self.byte(start);
        let width = lead_width(lead) as isize;
        if width > 1 && previous - start < width && self.classified(start, lead).1 & INVALID == 0 {
            start
        } else {
            previous
        }
    }
}

fn is_trail(byte: u8) -> bool {
    matches!(byte, 0x80..=0xbf)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_find_folded_utf8(
    left: *const u8,
    left_length: usize,
    right: *const u8,
    right_length: usize,
    mut position: isize,
    end: isize,
    limit: isize,
    forward: bool,
    pattern: *const u8,
    pattern_length: usize,
    pattern_storage: usize,
    context: *mut c_void,
    fold: Fold,
    accepts: Option<WordCheck>,
) -> Match {
    if pattern_length > pattern_storage {
        return NO_MATCH;
    }
    let (left, right, pattern) = unsafe {
        (
            view(left, left_length),
            view(right, right_length),
            view(pattern, pattern_storage),
        )
    };
    let text = Utf8View { left, right };
    while if forward {
        position < end
    } else {
        position >= end
    } {
        let mut first_width = 1;
        let mut byte = position;
        let mut index = 0;
        while index < pattern_length {
            let lead = text.byte(byte);
            if lead.is_ascii() {
                if byte >= limit || pattern[index] != lead.to_ascii_lowercase() {
                    break;
                }
                byte += 1;
                index += 1;
                continue;
            }
            let (encoded, status) = text.classified(byte, lead);
            // The folded scan keeps the classified width of encoded noncharacters.
            let width = (status & WIDTH_MASK) as isize;
            if index == 0 {
                first_width = width;
            }
            if byte + width > limit {
                break;
            }
            let mut folded = [0; 17];
            let length = unsafe {
                fold(
                    context,
                    folded.as_mut_ptr(),
                    folded.len(),
                    encoded.as_ptr(),
                    width as usize,
                )
            };
            if length == usize::MAX {
                return NO_MATCH;
            }
            // Scintilla compares expansions against zero-padded storage past the logical end.
            if length > folded.len()
                || pattern.get(index..index + length) != Some(&folded[..length])
            {
                break;
            }
            byte += width;
            index += length;
        }
        if index == pattern_length {
            let length = byte - position;
            match accepts.map_or(1, |accept| unsafe { accept(context, position, length) }) {
                1 => return Match { position, length },
                -1 => return NO_MATCH,
                _ => (),
            }
        }
        let next = if forward {
            position + first_width
        } else {
            text.previous(position)
        };
        if next == position {
            break;
        }
        position = next;
    }
    NO_MATCH
}
