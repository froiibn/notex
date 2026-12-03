//! Clipboard encoding/allocation and multi-format transfer sequencing.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32, usize, *mut usize) -> bool;
unsafe fn call(owner: *mut c_void, native: Native, op: i32, a: usize) -> Option<usize> {
    let mut value = 0;
    unsafe { native(owner, op, a, &mut value) }.then_some(value)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_copy_global(owner: *mut c_void, native: Native) {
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
    apply!(0);
    if apply!(1) != 0 {
        let units = apply!(2);
        apply!(3, units.wrapping_mul(2));
        if apply!(4) != 0 {
            apply!(5, units);
        }
    } else {
        apply!(6);
        let units = apply!(7);
        apply!(3, units.wrapping_mul(2));
        if apply!(4) != 0 {
            apply!(8, units);
        }
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_copy_clipboard(owner: *mut c_void, native: Native) {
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
    if apply!(10) == 0 {
        return;
    }
    apply!(11);
    apply!(12);
    if apply!(4) != 0 {
        apply!(13, 13);
    }
    if apply!(14) != 0 {
        apply!(15);
        apply!(16, 1);
        if apply!(17) != 0 {
            apply!(18, 2);
            apply!(19);
        }
        apply!(23);
    }
    if apply!(20) != 0 {
        apply!(21);
        apply!(22);
    }
}
