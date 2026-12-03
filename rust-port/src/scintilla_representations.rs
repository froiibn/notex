// Default control and invalid-byte representations for Scintilla.
// Copyright 1998-2007 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::slice;

const UTF8: c_int = 65001;
const C0: [&CStr; 32] = [
    c"NUL", c"SOH", c"STX", c"ETX", c"EOT", c"ENQ", c"ACK", c"BEL", c"BS", c"HT", c"LF", c"VT",
    c"FF", c"CR", c"SO", c"SI", c"DLE", c"DC1", c"DC2", c"DC3", c"DC4", c"NAK", c"SYN", c"ETB",
    c"CAN", c"EM", c"SUB", c"ESC", c"FS", c"GS", c"RS", c"US",
];
const C1: [&[u8]; 32] = [
    b"PAD", b"HOP", b"BPH", b"NBH", b"IND", b"NEL", b"SSA", b"ESA", b"HTS", b"HTJ", b"VTS", b"PLD",
    b"PLU", b"RI", b"SS2", b"SS3", b"DCS", b"PU1", b"PU2", b"STS", b"CCH", b"MW", b"SPA", b"EPA",
    b"SOS", b"SGCI", b"SCI", b"CSI", b"ST", b"OSC", b"PM", b"APC",
];

type Set = unsafe extern "C" fn(*mut c_void, *const u8, usize, *const u8, usize) -> bool;

unsafe extern "C" {
    fn notex_scintilla_dbcs_single(page: c_int, byte: c_int) -> bool;
}

fn hexits(byte: u8) -> [u8; 4] {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    [
        b'x',
        HEX[usize::from(byte >> 4)],
        HEX[usize::from(byte & 15)],
        0,
    ]
}

#[unsafe(no_mangle)]
extern "C" fn notex_representation_control(byte: u8) -> *const c_char {
    C0.get(usize::from(byte))
        .copied()
        .unwrap_or(c"BAD")
        .as_ptr()
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_representation_hex(out: *mut u8, byte: c_int) {
    let text = hexits(byte as u8);
    unsafe { out.copy_from_nonoverlapping(text.as_ptr(), text.len()) };
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_representation_key(bytes: *const u8, len: usize) -> u32 {
    if len == 0 {
        return 0;
    }
    unsafe { slice::from_raw_parts(bytes, len) }
        .iter()
        .fold(0, |key, &byte| (key << 8) | u32::from(byte))
}

#[unsafe(no_mangle)]
extern "C" fn notex_representation_defaults(page: c_int, context: *mut c_void, set: Set) -> bool {
    let insert = |character: &[u8], value: &[u8]| unsafe {
        set(
            context,
            character.as_ptr(),
            character.len(),
            value.as_ptr(),
            value.len(),
        )
    };
    for (byte, text) in C0.iter().enumerate() {
        if !insert(&[byte as u8], text.to_bytes()) {
            return false;
        }
    }
    if !insert(b"\x7f", b"DEL") {
        return false;
    }
    if page == UTF8 {
        for (byte, text) in C1.iter().enumerate() {
            if !insert(&[0xc2, 0x80 + byte as u8], text) {
                return false;
            }
        }
        if !insert(b"\xe2\x80\xa8", b"LS") || !insert(b"\xe2\x80\xa9", b"PS") {
            return false;
        }
    }
    if page != 0 {
        for byte in 0x80..=0xffu8 {
            let invalid =
                page == UTF8 || !unsafe { notex_scintilla_dbcs_single(page, c_int::from(byte)) };
            if invalid && !insert(&[byte], &hexits(byte)[..3]) {
                return false;
            }
        }
    }
    true
}
