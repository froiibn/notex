//! Full Document decoder guards, lazy byte collection and result policy.
use crate::scintilla_unicode::{INVALID, WIDTH_MASK, classify, decode, lead_width};
use std::ffi::c_void;
unsafe extern "C" {
    fn notex_scintilla_dbcs_lead(page: i32, byte: u8) -> bool;
    fn notex_scintilla_dbcs_trail(page: i32, byte: u8) -> bool;
}
type Native = unsafe extern "C" fn(*const c_void, i32, isize) -> isize;
#[repr(C)]
struct Character {
    value: u32,
    width: u32,
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_decode_policy(
    owner: *const c_void,
    native: Native,
    mode: i32,
    page: i32,
    position: isize,
) -> Character {
    if mode == 0 {
        if position < 0 || position >= unsafe { native(owner, 1, 0) } {
            return Character { value: 0, width: 1 };
        }
        if unsafe { native(owner, 2, position) } != 0 {
            return Character { value: 0, width: 2 };
        }
    }
    if mode == 1 && position >= unsafe { native(owner, 1, 0) } {
        return Character {
            value: 0xfffd,
            width: 0,
        };
    }
    let lead = unsafe { native(owner, 0, position) } as u8;
    if page == 0 || lead.is_ascii() {
        return Character {
            value: lead as u32,
            width: 1,
        };
    }
    if page == 65001 {
        let width = lead_width(lead);
        let mut bytes = [lead, 0, 0, 0];
        for (offset, byte) in bytes.iter_mut().enumerate().take(width).skip(1) {
            *byte = unsafe { native(owner, 0, position.wrapping_add(offset as isize)) } as u8;
        }
        let status = classify(&bytes[..width]);
        if status & INVALID != 0 {
            return Character {
                value: if mode == 2 {
                    0xdc80 + lead as u32
                } else {
                    0xfffd
                },
                width: 1,
            };
        }
        return Character {
            value: decode(&bytes[..width]),
            width: (status & WIDTH_MASK) as u32,
        };
    }
    if unsafe { notex_scintilla_dbcs_lead(page, lead) } {
        let trail = unsafe { native(owner, 0, position.wrapping_add(1)) } as u8;
        if unsafe { notex_scintilla_dbcs_trail(page, trail) } {
            return Character {
                value: ((lead as u32) << 8) | trail as u32,
                width: 2,
            };
        }
    }
    Character {
        value: lead as u32,
        width: 1,
    }
}
