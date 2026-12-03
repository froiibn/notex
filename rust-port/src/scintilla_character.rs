// Scintilla Unicode general categories and identifier classes.
// Copyright 2013 by Neil Hodgson. See ../../scintilla/License.txt.

use std::{ffi::c_int, slice};

include!(concat!(env!("OUT_DIR"), "/character_categories.rs"));

const CATEGORY_BITS: u32 = 5;
const CATEGORY_MASK: u32 = (1 << CATEGORY_BITS) - 1;
const MAX_UNICODE: c_int = 0x10ffff;

pub(crate) fn categorise(character: c_int) -> u8 {
    if !(0..=MAX_UNICODE).contains(&character) {
        return UNASSIGNED;
    }
    let key = ((character as u32) << CATEGORY_BITS) | CATEGORY_MASK;
    let index = CATEGORY_RANGES.partition_point(|&entry| entry < key) - 1;
    (CATEGORY_RANGES[index] & CATEGORY_MASK) as u8
}

fn other_start(character: c_int) -> bool {
    matches!(
        character,
        0x1885 | 0x1886 | 0x2118 | 0x212e | 0x309b | 0x309c
    )
}

fn id_start(character: c_int) -> bool {
    character != 0x2e2f && (other_start(character) || ID_START & (1 << categorise(character)) != 0)
}

fn id_continue(character: c_int) -> bool {
    character != 0x2e2f
        && (other_start(character)
            || matches!(character, 0x00b7 | 0x0387 | 0x1369..=0x1371 | 0x19da)
            || ID_CONTINUE & (1 << categorise(character)) != 0)
}

fn omit_xid_continue(character: c_int) -> bool {
    matches!(
        character,
        0x037a | 0x309b | 0x309c | 0xfc5e
            ..=0xfc63
                | 0xfdfa
                | 0xfdfb
                | 0xfe70
                | 0xfe72
                | 0xfe74
                | 0xfe76
                | 0xfe78
                | 0xfe7a
                | 0xfe7c
                | 0xfe7e
    )
}

#[unsafe(no_mangle)]
extern "C" fn notex_document_unicode_word_class(category: c_int) -> u8 {
    WORD_CLASSES
        .get(category as usize)
        .copied()
        .unwrap_or(u8::MAX)
}

#[unsafe(no_mangle)]
extern "C" fn notex_scintilla_category(character: c_int) -> u8 {
    categorise(character)
}

#[unsafe(no_mangle)]
extern "C" fn notex_scintilla_id_start(character: c_int) -> bool {
    id_start(character)
}

#[unsafe(no_mangle)]
extern "C" fn notex_scintilla_id_continue(character: c_int) -> bool {
    id_continue(character)
}

#[unsafe(no_mangle)]
extern "C" fn notex_scintilla_xid_start(character: c_int) -> bool {
    !omit_xid_continue(character)
        && !matches!(character, 0x0e33 | 0x0eb3 | 0xff9e | 0xff9f)
        && id_start(character)
}

#[unsafe(no_mangle)]
extern "C" fn notex_scintilla_xid_continue(character: c_int) -> bool {
    !omit_xid_continue(character) && id_continue(character)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scintilla_category_fill(dest: *mut u8, length: usize) {
    // The native adapter supplies its initialized, exclusively borrowed vector.
    let dest = unsafe { slice::from_raw_parts_mut(dest, length) };
    for pair in CATEGORY_RANGES.windows(2) {
        let start = (pair[0] >> CATEGORY_BITS) as usize;
        if start >= length {
            break;
        }
        let end = ((pair[1] >> CATEGORY_BITS) as usize).min(length);
        dest[start..end].fill((pair[0] & CATEGORY_MASK) as u8);
    }
}
