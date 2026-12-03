//! Exact document line-ending transformation, including the original NUL terminator.
use std::ffi::c_void;
pub type Append = unsafe extern "C" fn(*mut c_void, bool, *const u8, usize) -> bool;
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_document_transform_line_ends(
    context: *mut c_void,
    text: *const u8,
    length: usize,
    eol: *const u8,
    eol_length: usize,
    append: Append,
) {
    let text = if length == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(text, length) }
    };
    let mut index = 0;
    while index < text.len() && text[index] != 0 {
        let line_end = text[index] == b'\r' || text[index] == b'\n';
        let (bytes, count) = if line_end {
            (eol, eol_length)
        } else {
            (unsafe { text.as_ptr().add(index) }, 1)
        };
        if !unsafe { append(context, !line_end, bytes, count) } {
            return;
        }
        if text[index] == b'\r' && index + 1 < text.len() && text[index + 1] == b'\n' {
            index += 1;
        }
        index += 1;
    }
}

#[repr(C)]
pub struct Eol {
    pub data: *const u8,
    pub length: usize,
}
#[unsafe(no_mangle)]
pub extern "C" fn notex_document_eol_bytes(mode: i32) -> Eol {
    let bytes: &'static [u8] = match mode {
        0 => b"\r\n",
        1 => b"\r",
        _ => b"\n",
    };
    Eol {
        data: bytes.as_ptr(),
        length: bytes.len(),
    }
}
