// Break events for Scintilla's rectangular paste.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

use std::slice;

#[repr(C)]
struct PasteStep {
    bytes: usize,
    line_end: bool,
    line_advance: bool,
    ends_cr: bool,
    has_more: bool,
}

unsafe fn view<'a>(bytes: *const u8, length: usize) -> &'a [u8] {
    if length == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(bytes, length) }
    }
}

fn line_end(byte: u8) -> bool {
    matches!(byte, b'\r' | b'\n')
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_rectangle_paste_length(bytes: *const u8, length: usize) -> usize {
    unsafe { view(bytes, length) }
        .iter()
        .rposition(|&byte| !line_end(byte))
        .map_or(0, |last| last + 1)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_rectangle_paste_step(
    bytes: *const u8,
    length: usize,
    previous_cr: bool,
) -> PasteStep {
    let input = unsafe { view(bytes, length) };
    if let Some(bytes) = input.iter().position(|&byte| line_end(byte)) {
        let ends_cr = input[bytes] == b'\r';
        PasteStep {
            bytes,
            line_end: true,
            line_advance: ends_cr || bytes != 0 || !previous_cr,
            ends_cr,
            has_more: bytes + 1 < length,
        }
    } else {
        PasteStep {
            bytes: length,
            line_end: false,
            line_advance: false,
            ends_cr: false,
            has_more: false,
        }
    }
}
