// Legacy-code-page folded document search with Scintilla's native case folders.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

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

struct LegacyView<'a> {
    left: &'a [u8],
    right: &'a [u8],
    page: c_int,
}

impl LegacyView<'_> {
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

    fn lead(&self, position: isize) -> bool {
        unsafe { notex_scintilla_dbcs_lead(self.page, self.byte(position)) }
    }

    fn pair(&self, position: isize) -> bool {
        self.lead(position)
            && unsafe { notex_scintilla_dbcs_trail(self.page, self.byte(position + 1)) }
    }

    fn previous(&self, position: isize) -> isize {
        let previous = position - 1;
        let length = (self.left.len() + self.right.len()) as isize;
        if previous <= 0 || previous >= length {
            return previous.clamp(0, length);
        }
        if self.lead(previous) {
            return previous - isize::from(self.pair(previous - 1));
        }
        let mut lead = previous - 1;
        while lead >= 0 && self.lead(lead) {
            lead -= 1;
        }
        let pair = (position - lead) & 1 == 1 && self.pair(previous - 1);
        previous - isize::from(pair)
    }
}

struct Callbacks {
    context: *mut c_void,
    fold: Fold,
    accepts: Option<WordCheck>,
}

impl Callbacks {
    fn fold(&self, buffer: &mut [u8], bytes: &[u8]) -> Result<usize, ()> {
        let length = unsafe {
            (self.fold)(
                self.context,
                buffer.as_mut_ptr(),
                buffer.len(),
                bytes.as_ptr(),
                bytes.len(),
            )
        };
        if length <= buffer.len() {
            Ok(length)
        } else {
            Err(())
        }
    }

    fn accepts(&self, position: isize, length: isize) -> Result<bool, ()> {
        match self.accepts.map_or(1, |accept| unsafe {
            accept(self.context, position, length)
        }) {
            1 => Ok(true),
            -1 => Err(()),
            _ => Ok(false),
        }
    }
}

struct SearchRange {
    start: isize,
    end: isize,
    limit: isize,
    forward: bool,
}

impl SearchRange {
    fn contains(&self, position: isize) -> bool {
        if self.forward {
            position < self.end
        } else {
            position >= self.end
        }
    }
}

fn find_sbcs(
    text: &LegacyView<'_>,
    range: SearchRange,
    pattern: &[u8],
    callbacks: Callbacks,
) -> Result<Match, ()> {
    let length = pattern.len() as isize;
    let mut position = range.start;
    while range.contains(position) {
        if position <= range.limit - length {
            let mut found = true;
            for (offset, &expected) in pattern.iter().enumerate() {
                let lead = text.byte(position + offset as isize);
                let actual = if lead.is_ascii() {
                    lead.to_ascii_lowercase()
                } else {
                    let mut folded = [0; 2];
                    callbacks.fold(&mut folded, &[lead])?;
                    folded[0]
                };
                if actual != expected {
                    found = false;
                    break;
                }
            }
            if found && callbacks.accepts(position, length)? {
                return Ok(Match { position, length });
            }
        }
        position += if range.forward { 1 } else { -1 };
    }
    Ok(NO_MATCH)
}

fn find_dbcs(
    text: &LegacyView<'_>,
    range: SearchRange,
    pattern: &[u8],
    pattern_length: usize,
    callbacks: Callbacks,
) -> Result<Match, ()> {
    let mut position = range.start;
    while range.contains(position) {
        let mut first_width = 0;
        let mut byte = position;
        let mut index = 0;
        while byte < range.limit && index < pattern_length {
            let lead = text.byte(byte);
            let width = 1 + isize::from(!lead.is_ascii() && text.lead(byte));
            if first_width == 0 {
                first_width = width;
            }
            if byte + width > range.limit {
                break;
            }
            let length = if width == 1 {
                // The native comparison promotes a signed char and an unsigned byte to int.
                if i32::from(pattern[index].cast_signed()) != i32::from(lead.to_ascii_lowercase()) {
                    break;
                }
                1
            } else {
                let mut folded = [0; 9];
                let length = callbacks.fold(&mut folded, &[lead, text.byte(byte + 1)])?;
                if pattern.get(index..index + length) != Some(&folded[..length]) {
                    break;
                }
                length
            };
            byte += width;
            index += length;
        }
        let length = byte - position;
        if index == pattern_length && callbacks.accepts(position, length)? {
            return Ok(Match { position, length });
        }
        let next = if range.forward {
            position + first_width
        } else {
            text.previous(position)
        };
        if next == position {
            break;
        }
        position = next;
    }
    Ok(NO_MATCH)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_find_folded_legacy(
    left: *const u8,
    left_length: usize,
    right: *const u8,
    right_length: usize,
    page: c_int,
    position: isize,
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
    let text = LegacyView { left, right, page };
    let range = SearchRange {
        start: position,
        end,
        limit,
        forward,
    };
    let callbacks = Callbacks {
        context,
        fold,
        accepts,
    };
    if page == 0 {
        find_sbcs(&text, range, &pattern[..pattern_length], callbacks)
    } else {
        find_dbcs(&text, range, pattern, pattern_length, callbacks)
    }
    .unwrap_or(NO_MATCH)
}
