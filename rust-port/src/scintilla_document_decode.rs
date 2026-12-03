// Shared multibyte decoding for Scintilla document and lexer callers.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

use crate::scintilla_unicode::{INVALID, WIDTH_MASK, classify, decode};
use std::{ffi::c_int, slice};

const UTF8: c_int = 65001;

unsafe extern "C" {
    fn notex_scintilla_dbcs_lead(page: c_int, byte: u8) -> bool;
    fn notex_scintilla_dbcs_trail(page: c_int, byte: u8) -> bool;
}

#[repr(C)]
struct Character {
    value: u32,
    width: u32,
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_decode(
    page: c_int,
    pointer: *const u8,
    len: usize,
    singleton_invalid: bool,
) -> Character {
    if len == 0 {
        return Character { value: 0, width: 1 };
    }
    let bytes = unsafe { slice::from_raw_parts(pointer, len) };
    let lead = bytes[0];
    let value = u32::from(lead);
    if page == UTF8 && !lead.is_ascii() {
        let status = classify(bytes);
        if status & INVALID == 0 {
            let width = (status & WIDTH_MASK) as usize;
            return Character {
                value: decode(&bytes[..width]),
                width: width as u32,
            };
        }
        return Character {
            value: if singleton_invalid {
                0xdc80 + value
            } else {
                0xfffd
            },
            width: 1,
        };
    }
    if let Some(&trail) = bytes.get(1)
        && !lead.is_ascii()
        && unsafe {
            notex_scintilla_dbcs_lead(page, lead) && notex_scintilla_dbcs_trail(page, trail)
        }
    {
        return Character {
            value: (value << 8) | u32::from(trail),
            width: 2,
        };
    }
    Character { value, width: 1 }
}
