//! Margin/annotation edit validation, line accounting and clear sequencing.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, isize, *mut isize) -> bool;
unsafe fn call(owner: *mut c_void, native: Native, op: i32, a: isize, b: isize) -> Option<isize> {
    let mut value = 0;
    unsafe { native(owner, op, a, b, &mut value) }.then_some(value)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_annotation(
    owner: *mut c_void,
    native: Native,
    kind: i32,
    operation: i32,
    line: isize,
) {
    macro_rules! apply {
        ($op:expr,$a:expr,$b:expr) => {
            match unsafe { call(owner, native, $op, $a, $b) } {
                Some(v) => v,
                None => return,
            }
        };
        ($op:expr) => {
            apply!($op, 0, 0)
        };
    }
    if operation == 3 {
        if kind != 0 && apply!(1) != 0 {
            return;
        }
        let maximum = apply!(0);
        for row in 0..maximum {
            apply!(8, row, 0);
        }
        apply!(7);
        return;
    }
    if kind != 0 && (line < 0 || line >= apply!(0)) {
        return;
    }
    let before = if kind == 1 && operation == 0 {
        apply!(2, line, 0)
    } else {
        0
    };
    apply!(3 + operation, line, 0);
    if kind == 1 && operation == 2 {
        return;
    }
    let added = if kind == 1 && operation == 0 {
        apply!(2, line, 0).wrapping_sub(before)
    } else {
        0
    };
    apply!(6, line, added);
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_line_state(
    owner: *mut c_void,
    native: Native,
    line: isize,
    state: i32,
) -> i32 {
    let Some(previous) = (unsafe { call(owner, native, 9, line, state as isize) }) else {
        return 0;
    };
    if previous != state as isize {
        unsafe { call(owner, native, 10, line, 0) };
    }
    previous as i32
}
