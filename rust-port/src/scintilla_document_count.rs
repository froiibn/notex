// Scintilla document code-point and UTF-16 counting over contiguous byte windows.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

use crate::scintilla_unicode::{INVALID, WIDTH_MASK, classify};
use std::{ffi::c_int, slice};

const UTF8: c_int = 65001;

unsafe extern "C" {
    fn notex_scintilla_dbcs_lead(page: c_int, byte: u8) -> bool;
    fn notex_scintilla_dbcs_trail(page: c_int, byte: u8) -> bool;
}

#[repr(C)]
struct Counts {
    consumed: usize,
    characters: usize,
    utf16: usize,
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_count(
    page: c_int,
    pointer: *const u8,
    available: usize,
    limit: usize,
) -> Counts {
    if available == 0 {
        return Counts {
            consumed: 0,
            characters: 0,
            utf16: 0,
        };
    }
    let bytes = unsafe { slice::from_raw_parts(pointer, available) };
    let limit = limit.min(available);
    let mut consumed = 0;
    let mut characters = 0;
    let mut supplementary = 0;
    if page == UTF8 {
        while consumed < limit {
            let width = if bytes[consumed].is_ascii() {
                1
            } else {
                let status = classify(&bytes[consumed..]);
                if status & INVALID == 0 {
                    (status & WIDTH_MASK) as usize
                } else {
                    1
                }
            };
            supplementary += usize::from(width == 4);
            consumed += width;
            characters += 1;
        }
    } else {
        while consumed < limit {
            let lead = bytes[consumed];
            let pair = !lead.is_ascii()
                && bytes.get(consumed + 1).is_some_and(|&trail| unsafe {
                    notex_scintilla_dbcs_lead(page, lead) && notex_scintilla_dbcs_trail(page, trail)
                });
            consumed += 1 + usize::from(pair);
            characters += 1;
        }
    }
    Counts {
        consumed,
        characters,
        utf16: characters + supplementary,
    }
}
