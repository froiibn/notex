//! Document UTF decoding result selection, EOL and scalar navigation helpers.
use crate::scintilla_unicode::{INVALID, WIDTH_MASK, classify, decode, lead_width};
#[repr(C)]
pub struct Character {
    pub value: u32,
    pub width: u32,
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_extracted(bytes: *const u8, length: usize) -> Character {
    // The original classifier reads the first byte even for a zero declared width.
    let first = unsafe { *bytes };
    if first.is_ascii() {
        return Character {
            value: first as u32,
            width: 1,
        };
    }
    let bytes = if length == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(bytes, length) }
    };
    let status = classify(bytes);
    if status & INVALID != 0 {
        Character {
            value: 0xfffd,
            width: 1,
        }
    } else {
        let width = lead_width(bytes[0]);
        Character {
            value: decode(&bytes[..width]),
            width: (status & WIDTH_MASK) as u32,
        }
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_document_helper(kind: i32, a: isize, b: isize, c: isize) -> isize {
    match kind {
        0 => a.wrapping_div(b).wrapping_add(1).wrapping_mul(b),
        1 => a.wrapping_sub(1).wrapping_div(b).wrapping_mul(b),
        2 => match a {
            0 => 0,
            1 => 1,
            _ => 2,
        },
        3 => {
            if a == b {
                c
            } else {
                b
            }
        }
        4 => a.clamp(0, b),
        5 => isize::from(a == b),
        6 => isize::from(a >= b),
        7 => {
            if a != 0 {
                a
            } else {
                1
            }
        }
        8 => isize::from(a >= 0 && a < b),
        9 => a.min(b),
        10 => a.max(0),
        _ => 0,
    }
}
