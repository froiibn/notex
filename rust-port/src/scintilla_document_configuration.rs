//! Encoding/line-end configuration and per-line observer sequencing.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, isize, *mut isize) -> bool;
unsafe fn call(owner: *mut c_void, native: Native, op: i32, a: isize, b: isize) -> Option<isize> {
    let mut value = 0;
    unsafe { native(owner, op, a, b, &mut value) }.then_some(value)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_configure(
    owner: *mut c_void,
    native: Native,
    operation: i32,
    value: i32,
    utf8: i32,
) -> i32 {
    macro_rules! apply {
        ($op:expr,$a:expr) => {
            match unsafe { call(owner, native, $op, $a, 0) } {
                Some(v) => v,
                None => return 0,
            }
        };
        ($op:expr) => {
            apply!($op, 0)
        };
    }
    match operation {
        0 => {
            if apply!(0) == utf8 as isize && apply!(8) != 0 {
                return apply!(9) as i32;
            }
        }
        1 => {
            if apply!(0) != value as isize {
                apply!(1, value as isize);
                apply!(2);
                let bits = apply!(3);
                let supported = apply!(4);
                apply!(5, bits & supported);
                let unicode = apply!(0) == utf8 as isize;
                apply!(6, isize::from(unicode));
                apply!(7);
                return 1;
            }
        }
        2
            if apply!(3) != value as isize => {
                apply!(10, value as isize);
                let bits = apply!(3);
                let supported = apply!(4);
                let active = bits & supported;
                if active != apply!(11) {
                    apply!(7);
                    apply!(5, active);
                    return 1;
                }
            }
        _ => {}
    }
    0
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_per_line(owner: *mut c_void, native: Native) {
    let Some(count) = (unsafe { call(owner, native, 20, 0, 0) }) else {
        return;
    };
    for index in 0..count {
        let Some(present) = (unsafe { call(owner, native, 21, index, 0) }) else {
            return;
        };
        if present != 0 && unsafe { call(owner, native, 22, index, 0) }.is_none() {
            return;
        }
    }
}
