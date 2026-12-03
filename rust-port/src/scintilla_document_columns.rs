// Scintilla column and document-position conversions over contiguous byte windows.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

use crate::scintilla_unicode::{INVALID, WIDTH_MASK, classify};
use std::{ffi::c_int, slice};

const UTF8: c_int = 65001;

unsafe extern "C" {
    fn notex_scintilla_dbcs_lead(page: c_int, byte: u8) -> bool;
    fn notex_scintilla_dbcs_trail(page: c_int, byte: u8) -> bool;
}

#[repr(C)]
struct Scan {
    consumed: usize,
    column: isize,
}

fn width(bytes: &[u8], page: c_int) -> usize {
    let lead = bytes[0];
    if lead.is_ascii() || page == 0 {
        return 1;
    }
    if page == UTF8 {
        let status = classify(bytes);
        return if status & INVALID == 0 {
            (status & WIDTH_MASK) as usize
        } else {
            1
        };
    }
    let pair = bytes.get(1).is_some_and(|&trail| unsafe {
        notex_scintilla_dbcs_lead(page, lead) && notex_scintilla_dbcs_trail(page, trail)
    });
    1 + usize::from(pair)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_columns(
    page: c_int,
    pointer: *const u8,
    available: usize,
    limit: usize,
    remaining: usize,
    mut column: isize,
    tab_size: isize,
    goal: isize,
) -> Scan {
    let mut consumed = 0;
    if available == 0 {
        return Scan { consumed, column };
    }
    let bytes = unsafe { slice::from_raw_parts(pointer, available) };
    let limit = limit.min(available);
    let measuring = goal < 0;
    let tab_size = tab_size.max(1);
    while consumed < limit && (measuring || column < goal) {
        let (advance, next) = match bytes[consumed] {
            b'\t' => {
                let next = column.saturating_add(tab_size - (column % tab_size));
                if !measuring && next > goal {
                    break;
                }
                (1, next)
            }
            b'\r' | b'\n' if measuring => break,
            _ => (width(&bytes[consumed..], page), column.saturating_add(1)),
        };
        if measuring && consumed + advance > remaining {
            break;
        }
        consumed += advance;
        column = next;
    }
    Scan { consumed, column }
}
