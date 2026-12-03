//! Complete style setter dispatch and changed-range merge over native storage.
use std::ffi::c_void;
#[repr(C)]
struct Changed {
    start: isize,
    end: isize,
}
#[repr(C)]
struct Lengths {
    first: isize,
    second: isize,
}
type Pointer = unsafe extern "C" fn(*mut c_void, isize) -> *mut u8;
unsafe extern "C" {
    fn notex_cell_split_style_update(
        total: isize,
        gap: isize,
        position: isize,
        length: isize,
    ) -> Lengths;
    fn notex_cell_copy_style_bytes(
        destination: *mut u8,
        source: *const u8,
        length: isize,
        offset: isize,
    ) -> Changed;
    fn notex_cell_fill_style_bytes(
        destination: *mut u8,
        value: u8,
        length: isize,
        offset: isize,
    ) -> Changed;
}
unsafe fn update(
    destination: *mut u8,
    source: *const u8,
    length: isize,
    offset: isize,
    value: u8,
    fill: bool,
) -> Changed {
    if fill {
        unsafe { notex_cell_fill_style_bytes(destination, value, length, offset) }
    } else {
        unsafe { notex_cell_copy_style_bytes(destination, source, length, offset) }
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_cell_apply_styles(
    owner: *mut c_void,
    pointer: Pointer,
    has_styles: bool,
    total: isize,
    gap: isize,
    position: isize,
    input: *const u8,
    length: isize,
    value: u8,
    fill: bool,
) -> Changed {
    let empty = Changed { start: -1, end: -1 };
    if !has_styles || position < 0 || length <= 0 {
        return empty;
    }
    let lengths = unsafe { notex_cell_split_style_update(total, gap, position, length) };
    if lengths.first <= 0 {
        return empty;
    }
    let first = unsafe { pointer(owner, position) };
    let mut changed = unsafe { update(first, input, lengths.first, position, value, fill) };
    if lengths.second > 0 {
        let next = position + lengths.first;
        let destination = unsafe { pointer(owner, next) };
        let source = if fill {
            std::ptr::null()
        } else {
            unsafe { input.add(lengths.first as usize) }
        };
        let second = unsafe { update(destination, source, lengths.second, next, value, fill) };
        if second.start >= 0 {
            if changed.start < 0 {
                changed = second;
            } else {
                changed.end = second.end;
            }
        }
    }
    changed
}
