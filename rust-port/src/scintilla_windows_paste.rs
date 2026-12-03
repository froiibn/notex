//! Clipboard read scope, line/column shape and copy/paste edit sequencing.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, *mut isize) -> bool;
unsafe fn call(owner: *mut c_void, native: Native, op: i32, a: isize) -> Option<isize> {
    let mut value = 0;
    unsafe { native(owner, op, a, &mut value) }.then_some(value)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_paste(owner: *mut c_void, native: Native) {
    macro_rules! apply {
        ($op:expr,$a:expr) => {
            match unsafe { call(owner, native, $op, $a) } {
                Some(v) => v,
                None => return,
            }
        };
        ($op:expr) => {
            apply!($op, 0)
        };
    }
    if apply!(0) == 0 {
        return;
    }
    let line = apply!(1) != 0 && (apply!(2) != 0 || apply!(3) != 0);
    let mut rectangular = apply!(4) != 0;
    if !rectangular {
        apply!(5);
        if apply!(6) != 0 {
            rectangular = apply!(7) == 1 && apply!(8) == 2;
            apply!(9);
        }
        apply!(10);
    }
    apply!(11);
    let text = apply!(12) != 0;
    if text {
        apply!(13);
        apply!(14);
    }
    apply!(15);
    apply!(16);
    if text {
        apply!(17);
        let each = apply!(18);
        apply!(19, each);
        let shape = if rectangular {
            1
        } else if line {
            2
        } else {
            0
        };
        apply!(20, shape);
        apply!(21);
    }
    apply!(22);
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_copy(owner: *mut c_void, native: Native) {
    if unsafe { call(owner, native, 20, 0) } != Some(0) {
        return;
    }
    for op in [21, 22, 23] {
        if unsafe { call(owner, native, op, 0) }.is_none() {
            return;
        }
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_can_paste(owner: *mut c_void, native: Native) -> bool {
    unsafe { call(owner, native, 30, 0) }.is_some_and(|v| v != 0)
        && unsafe { call(owner, native, 31, 0) }.is_some_and(|v| v != 0)
}
