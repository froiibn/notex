// Segment boundaries for shaping Scintilla document text.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

use crate::scintilla_character::categorise;
use crate::scintilla_unicode::{INVALID, WIDTH_MASK, classify, decode, lead_width};
use std::{ffi::c_int, slice};

const UTF8: c_int = 65001;
const MAX_UTF8_BYTES: usize = 4;
const UNCHANGED: usize = usize::MAX;

unsafe extern "C" {
    fn notex_scintilla_dbcs_lead(page: c_int, byte: u8) -> bool;
    fn notex_scintilla_valid_utf8(text: *const u8, length: usize) -> bool;
}

fn trail(byte: u8) -> bool {
    matches!(byte, 0x80..=0xbf)
}

fn discard_fragment(text: &[u8]) -> &[u8] {
    let Some(&last) = text.last() else {
        return text;
    };
    if lead_width(last) > 1 {
        return &text[..text.len() - 1];
    }
    if trail(last) {
        let trailing = text.iter().rev().take_while(|&&byte| trail(byte)).count();
        let start = text.len().saturating_sub(trailing + 1);
        let suffix = &text[start..];
        if !unsafe { notex_scintilla_valid_utf8(suffix.as_ptr(), suffix.len()) } {
            return &text[..start];
        }
    }
    text
}

fn last_character(text: &[u8]) -> (c_int, usize) {
    let trailing = text
        .iter()
        .rev()
        .take(MAX_UTF8_BYTES)
        .take_while(|&&byte| trail(byte))
        .count();
    let start = text.len().saturating_sub(trailing + 1);
    let suffix = &text[start..];
    let classification = classify(suffix);
    if classification & INVALID != 0 {
        return (0xfffd, 1);
    }
    let width = (classification & WIDTH_MASK) as usize;
    (decode(&suffix[..width]) as c_int, width)
}

fn grapheme_base(category: u8) -> bool {
    // Letters, numbers, punctuation, most symbols, Zs, Cc, Cs and Co.
    matches!(category, 0..=4 | 8..=19 | 21..=22 | 25 | 27..=28)
}

fn discard_combined(mut text: &[u8]) -> Option<usize> {
    while text.len() > MAX_UTF8_BYTES {
        let (last, width) = last_character(text);
        text = &text[..text.len() - width];
        if grapheme_base(categorise(last)) {
            return Some(text.len());
        }
    }
    None
}

fn segment(text: &[u8], page: c_int) -> usize {
    if text.is_empty() {
        return 0;
    }
    if let Some(index) = text
        .iter()
        .rposition(|&byte| byte <= b' ')
        .filter(|&index| index > 0)
    {
        return index;
    }
    if page == 0 || page == UTF8 {
        let text = if page == UTF8 {
            let text = discard_fragment(text);
            if let Some(length) = discard_combined(text) {
                return length;
            }
            text
        } else {
            text
        };
        let Some((&last, before)) = text.split_last() else {
            return 1;
        };
        if before.is_empty() {
            return 1;
        }
        let punctuation = last.is_ascii_punctuation();
        return before
            .iter()
            .rposition(|byte| byte.is_ascii_punctuation() != punctuation)
            .map_or(before.len(), |index| index + 1);
    }

    let mut at = 0;
    let mut prior = None;
    let mut last_break = 0;
    let mut last_boundary = 0;
    while let Some(&byte) = text.get(at) {
        last_boundary = at;
        let punctuation = byte.is_ascii_punctuation();
        if prior != Some(punctuation) {
            prior = Some(punctuation);
            last_break = at;
        }
        let lead = !byte.is_ascii() && unsafe { notex_scintilla_dbcs_lead(page, byte) };
        at += if lead { 2 } else { 1 };
    }
    if last_break != 0 {
        last_break
    } else {
        last_boundary
    }
}

unsafe fn bytes<'a>(pointer: *const u8, len: usize) -> &'a [u8] {
    if len == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(pointer, len) }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_discard_combined(pointer: *const u8, len: usize) -> usize {
    discard_combined(unsafe { bytes(pointer, len) }).unwrap_or(UNCHANGED)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_safe_segment(
    pointer: *const u8,
    len: usize,
    page: c_int,
) -> usize {
    segment(unsafe { bytes(pointer, len) }, page)
}
