//! LexInterface recursion guard, range and ILexer call sequencing.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, isize, i32, *mut isize) -> bool;
unsafe fn call(
    owner: *mut c_void,
    native: Native,
    operation: i32,
    a: isize,
    b: isize,
    style: i32,
) -> Option<isize> {
    let mut value = 0;
    unsafe { native(owner, operation, a, b, style, &mut value) }.then_some(value)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_lex_interface_colourise(
    owner: *mut c_void,
    native: Native,
    start: isize,
    mut end: isize,
) {
    macro_rules! apply {
        ($op:expr,$a:expr,$b:expr,$style:expr) => {
            match unsafe { call(owner, native, $op, $a, $b, $style) } {
                Some(value) => value,
                None => return,
            }
        };
        ($op:expr,$a:expr,$b:expr) => {
            apply!($op, $a, $b, 0)
        };
        ($op:expr) => {
            apply!($op, 0, 0)
        };
    }
    if apply!(0) == 0 || apply!(1) == 0 || apply!(2) != 0 {
        return;
    }
    apply!(3, 1, 0);
    let length_doc = apply!(4);
    if end == -1 {
        end = length_doc;
    }
    let length = end.wrapping_sub(start);
    apply!(5, length, start.wrapping_add(length));
    let style = if start > 0 {
        apply!(6, start - 1, 0) as i32
    } else {
        0
    };
    if length > 0 {
        apply!(7, start, length, style);
        apply!(8, start, length, style);
    }
    // Preserve the original sticky guard if a lexer throws before this point.
    apply!(3, 0, 0);
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_lex_interface_line_ends(owner: *mut c_void, native: Native) -> i32 {
    let Some(present) = (unsafe { call(owner, native, 1, 0, 0, 0) }) else {
        return 0;
    };
    if present != 0 {
        unsafe { call(owner, native, 9, 0, 0, 0) }.unwrap_or(0) as i32
    } else {
        0
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_lex_interface_container(present: bool) -> bool {
    !present
}
