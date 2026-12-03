//! CellBuffer character boundaries and per-line index recalculation order.
use std::ffi::c_void;
#[unsafe(no_mangle)]
extern "C" fn notex_cell_character_boundary(byte: u8) -> bool {
    // On every valid position the old backward scan ultimately rejects a
    // current trail byte and accepts any other byte (including end sentinel 0).
    byte & 0xc0 != 0x80
}
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, isize, *mut isize) -> bool;
unsafe fn call(
    owner: *mut c_void,
    native: Native,
    operation: i32,
    a: isize,
    b: isize,
) -> Option<isize> {
    let mut value = 0;
    unsafe { native(owner, operation, a, b, &mut value) }.then_some(value)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_cell_recalculate_index(
    owner: *mut c_void,
    native: Native,
    first: isize,
    last: isize,
) {
    let Some(mut end) = (unsafe { call(owner, native, 0, first, 0) }) else {
        return;
    };
    let mut line = first;
    while line <= last {
        let start = end;
        let Some(following) = (unsafe { call(owner, native, 0, line.wrapping_add(1), 0) }) else {
            return;
        };
        end = following;
        if unsafe { call(owner, native, 1, start, end.wrapping_sub(start)) }.is_none() {
            return;
        }
        if unsafe { call(owner, native, 2, line, 0) }.is_none() {
            return;
        }
        if line == last {
            break;
        }
        line += 1;
    }
}
