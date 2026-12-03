//! LineVector ordering and UTF-16/32 index policy over native storage callbacks.
//! Original: scintilla/src/CellBuffer.cxx, Neil Hodgson, Scintilla license.
use std::ffi::c_void;
type Native =
    unsafe extern "C" fn(*mut c_void, i32, isize, isize, *const isize, usize, *mut isize) -> bool;
#[repr(C)]
struct Result {
    value: isize,
    active: i32,
    reserved: i32,
}
unsafe fn call(
    owner: *mut c_void,
    native: Native,
    operation: i32,
    a: isize,
    b: isize,
    positions: *const isize,
    count: usize,
) -> Option<isize> {
    let mut value = 0;
    unsafe { native(owner, operation, a, b, positions, count, &mut value) }.then_some(value)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_cell_line_vector(
    owner: *mut c_void,
    native: Native,
    operation: i32,
    line: isize,
    value: isize,
    extra: isize,
    request: i32,
    active: i32,
    per_line: bool,
    line_start: bool,
    positions: *const isize,
    count: usize,
) -> Result {
    let mut result = Result {
        value: 0,
        active,
        reserved: 0,
    };
    macro_rules! apply {
        ($op:expr,$a:expr,$b:expr) => {
            match unsafe { call(owner, native, $op, $a, $b, positions, count) } {
                Some(value) => value,
                None => return result,
            }
        };
    }
    macro_rules! indexed {
        ($utf32:expr,$utf16:expr,$a:expr,$b:expr) => {{
            if active & 1 != 0 {
                apply!($utf32, $a, $b);
            }
            if active & 2 != 0 {
                apply!($utf16, $a, $b);
            }
        }};
    }
    match operation {
        0 => {
            apply!(0, 0, 0);
            if per_line {
                apply!(1, 0, 0);
            }
            apply!(2, 0, 0);
            apply!(3, 0, 0);
        }
        1 | 2 => {
            apply!(if operation == 1 { 4 } else { 5 }, line, value);
            indexed!(6, 7, line, if operation == 1 { 1 } else { count as isize });
            if per_line {
                apply!(
                    if operation == 1 { 8 } else { 9 },
                    line - isize::from(line > 0 && line_start),
                    count as isize
                );
            }
        }
        3 => {
            apply!(10, line, 0);
            indexed!(11, 12, line, 0);
            if per_line {
                apply!(13, line, 0);
            }
        }
        4 => {
            let lines = apply!(14, 0, 0);
            if line > lines {
                apply!(15, line, 0);
                indexed!(16, 17, line, 0);
            }
        }
        5 | 6 => {
            let width32 = value.wrapping_add(extra);
            let width16 = value.wrapping_add(extra.wrapping_mul(2));
            if active & 1 != 0 {
                apply!(if operation == 5 { 18 } else { 20 }, line, width32);
            }
            if active & 2 != 0 {
                apply!(if operation == 5 { 19 } else { 21 }, line, width16);
            }
        }
        7 | 8 => {
            if request & 1 != 0 {
                apply!(if operation == 7 { 22 } else { 24 }, line, 0);
            }
            if request & 2 != 0 {
                apply!(if operation == 7 { 23 } else { 25 }, line, 0);
            }
            let refs32 = apply!(26, 0, 0);
            let refs16 = apply!(27, 0, 0);
            result.active = i32::from(refs32 > 0) | (i32::from(refs16 > 0) * 2);
            result.value = isize::from(active != result.active);
        }
        9 => {
            result.value = apply!(if request == 1 { 28 } else { 29 }, line, 0);
        }
        10 => {
            result.value = apply!(if request == 1 { 30 } else { 31 }, line, 0);
        }
        _ => {}
    }
    result
}
