//! Clipboard selection metadata, terminator length and embedded-NUL cleanup.
#[repr(C)]
pub struct Flags {
    pub rectangular: bool,
    pub line_copy: bool,
    pub page: i32,
    pub character_set: i32,
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_selection_text_flags(
    reset: bool,
    page: i32,
    character_set: i32,
    rectangular: bool,
    line_copy: bool,
    out: *mut Flags,
) {
    unsafe {
        *out = if reset {
            Flags {
                rectangular: false,
                line_copy: false,
                page: 0,
                character_set: 0,
            }
        } else {
            Flags {
                rectangular,
                line_copy,
                page,
                character_set,
            }
        }
    };
}
#[unsafe(no_mangle)]
pub extern "C" fn notex_selection_text_terminated_length(length: usize) -> usize {
    length.wrapping_add(1)
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_selection_text_clean(bytes: *mut u8, length: usize) {
    let bytes = if length == 0 {
        &mut []
    } else {
        unsafe { std::slice::from_raw_parts_mut(bytes, length) }
    };
    for byte in bytes {
        if *byte == 0 {
            *byte = b' ';
        }
    }
}
