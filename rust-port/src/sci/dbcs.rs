// Rust port of Scintilla's DBCS.h/.cxx: double byte encodings like Shift-JIS.
// Copyright 2017 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

#![allow(dead_code, reason = "stage 3 document layer is not wired into the product yet")]

use std::sync::{Arc, Mutex, PoisonError};

pub(crate) const CP932: i32 = 932;
pub(crate) const CP936: i32 = 936;
pub(crate) const CP949: i32 = 949;
pub(crate) const CP950: i32 = 950;
pub(crate) const CP1361: i32 = 1361;

pub(crate) const fn is_dbcs_code_page(code_page: i32) -> bool {
    matches!(code_page, CP932 | CP936 | CP949 | CP950 | CP1361)
}

// Byte ranges from the original, which took them from the Wikipedia article of each
// encoding.

pub(crate) const fn dbcs_is_lead_byte(code_page: i32, ch: u8) -> bool {
    match code_page {
        // Shift_jis; lead bytes F0 to FC may be a Microsoft addition.
        CP932 => matches!(ch, 0x81..=0x9F | 0xE0..=0xFC),
        // GBK, Korean Wansung KS C-5601-1987, Big5
        CP936 | CP949 | CP950 => matches!(ch, 0x81..=0xFE),
        // Korean Johab KS C-5601-1992
        CP1361 => matches!(ch, 0x84..=0xD3 | 0xD8..=0xDE | 0xE0..=0xF9),
        _ => false,
    }
}

pub(crate) const fn dbcs_is_trail_byte(code_page: i32, ch: u8) -> bool {
    match code_page {
        CP932 => ch != 0x7F && matches!(ch, 0x40..=0xFC),
        CP936 => ch != 0x7F && matches!(ch, 0x40..=0xFE),
        CP949 => matches!(ch, 0x41..=0x5A | 0x61..=0x7A | 0x81..=0xFE),
        CP950 => matches!(ch, 0x40..=0x7E | 0xA1..=0xFE),
        CP1361 => matches!(ch, 0x31..=0x7E | 0x81..=0xFE),
        _ => false,
    }
}

pub(crate) const fn is_dbcs_valid_single_byte(code_page: i32, ch: i32) -> bool {
    match code_page {
        CP932 => matches!(ch, 0x80 | 0xA0..=0xDF) || ch >= 0xFD,
        CP936 => ch == 0x80,
        _ => false,
    }
}

/// Index of a DBCS byte pair into a `FoldMap`. Only meaningful for genuine pairs, whose
/// first byte has the top bit set.
pub(crate) const fn dbcs_index(ch1: u8, ch2: u8) -> u16 {
    (((ch1 & 0x7F) as u16) << 8) | ch2 as u16
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct DbcsPair {
    pub(crate) chars: [u8; 2],
}

pub(crate) const FOLD_MAP_SIZE: usize = 0x8000;

pub(crate) type FoldMap = [DbcsPair; FOLD_MAP_SIZE];

type Registry = Mutex<Vec<(i32, Arc<FoldMap>)>>;

/// Fold maps shared by every document of the process, as in the original.
static FOLD_MAPS: Registry = Mutex::new(Vec::new());

/// Creates the fold map of a code page, filled by `fill`, and records it for
/// `dbcs_get_fold_map`. Like the original, a second map for the same code page is
/// recorded too but lookups keep returning the first.
pub(crate) fn dbcs_create_fold_map(code_page: i32, fill: impl FnOnce(&mut FoldMap)) -> Arc<FoldMap> {
    let mut map: Box<FoldMap> = vec![DbcsPair::default(); FOLD_MAP_SIZE]
        .into_boxed_slice()
        .try_into()
        .expect("fold map has FOLD_MAP_SIZE entries");
    fill(&mut map);
    let map: Arc<FoldMap> = Arc::from(map);
    FOLD_MAPS.lock().unwrap_or_else(PoisonError::into_inner).push((code_page, Arc::clone(&map)));
    map
}

pub(crate) fn dbcs_get_fold_map(code_page: i32) -> Option<Arc<FoldMap>> {
    FOLD_MAPS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find(|(page, _)| *page == code_page)
        .map(|(_, map)| Arc::clone(map))
}
