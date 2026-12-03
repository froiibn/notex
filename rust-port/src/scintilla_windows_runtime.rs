//! Windows timer/idle/capture/cursor and system-colour refresh decisions.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32, usize, usize, *mut usize) -> bool;
unsafe fn call(owner: *mut c_void, native: Native, op: i32, a: usize, b: usize) -> Option<usize> {
    let mut value = 0;
    unsafe { native(owner, op, a, b, &mut value) }.then_some(value)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_runtime(
    owner: *mut c_void,
    native: Native,
    kind: i32,
    parameter: isize,
    second: isize,
) -> bool {
    macro_rules! apply {
        ($op:expr,$a:expr,$b:expr) => {
            match unsafe { call(owner, native, $op, $a, $b) } {
                Some(v) => v,
                None => return false,
            }
        };
        ($op:expr,$a:expr) => {
            apply!($op, $a, 0)
        };
        ($op:expr) => {
            apply!($op, 0, 0)
        };
    }
    let on = parameter != 0;
    match kind {
        0 => {
            apply!(0);
            let event = 3usize.wrapping_add(apply!(2));
            let id = if apply!(1) != 0 && second != 0 {
                apply!(3, event)
            } else {
                apply!(4, event)
            };
            apply!(5, id);
        }
        1 => {
            let id = apply!(6);
            if id != 0 {
                apply!(7, id);
                apply!(8);
            }
        }
        2 => {
            if (apply!(9) != 0) != on {
                if on {
                    let id = if apply!(10) != 0 { 2 } else { 0 };
                    apply!(11, id);
                } else {
                    let id = apply!(12);
                    apply!(7, id);
                    apply!(11, 0);
                }
                let active = apply!(12) != 0;
                apply!(14, usize::from(active));
            }
            return apply!(9) != 0;
        }
        3 => {
            apply!(15);
            if apply!(16) == 0 && apply!(17) != 0 {
                apply!(18, 1);
            }
        }
        4 => {
            apply!(18, 0);
            apply!(19);
        }
        5 => {
            if apply!(20) != 0 {
                apply!(if on { 21 } else { 22 });
            }
            apply!(23, usize::from(on));
        }
        6 => {
            if on && apply!(24) == 0 {
                apply!(25, 2, 0xffffffff);
            }
            apply!(26, usize::from(on));
        }
        7 => {
            if apply!(27) != 0 && apply!(28) == 0 {
                apply!(29);
                apply!(30, 1);
            }
        }
        8 => {
            let mut changed = false;
            for (element, index) in [(0, 8), (1, 5), (2, 14), (3, 13)] {
                changed |= apply!(31, element, index) != 0;
            }
            if changed {
                apply!(32);
            }
        }
        _ => {}
    }
    false
}
