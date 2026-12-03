//! Windows text API lengths, bounds, encoding branches and per-line retrieval.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, isize, *mut isize) -> bool;
unsafe fn call(owner: *mut c_void, native: Native, op: i32, a: isize, b: isize) -> Option<isize> {
    let mut value = 0;
    unsafe { native(owner, op, a, b, &mut value) }.then_some(value)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_text_policy(
    owner: *mut c_void,
    native: Native,
    kind: i32,
    requested: usize,
    output: bool,
) -> isize {
    macro_rules! apply {
        ($op:expr,$a:expr,$b:expr) => {
            match unsafe { call(owner, native, $op, $a, $b) } {
                Some(v) => v,
                None => return 0,
            }
        };
        ($op:expr,$a:expr) => {
            apply!($op, $a, 0)
        };
        ($op:expr) => {
            apply!($op, 0, 0)
        };
    }
    match kind {
        0 => {
            let length = apply!(0);
            if apply!(1) != 0 {
                if output {
                    apply!(2, length);
                }
                return length;
            }
            apply!(3);
            apply!(4);
            let length = apply!(5);
            if output {
                apply!(6, length);
                apply!(7, length);
            }
            return length;
        }
        1 => {
            let known = apply!(33);
            let length = if known >= 0 { known } else { apply!(34) };
            if apply!(1) != 0 {
                if output {
                    apply!(32, length);
                }
                return length;
            }
            let units = apply!(8, length);
            apply!(9, units);
            apply!(10, units);
            let length = apply!(11);
            if output {
                apply!(12, length);
                apply!(7, length);
            }
            return length;
        }
        2 => {
            let page = apply!(13);
            if page == 0 || page == 65001 {
                return apply!(14);
            }
            apply!(15);
            let lines = apply!(16);
            let mut total: isize = 0;
            for line in 0..lines {
                let start = apply!(17, line);
                let end = apply!(17, line.wrapping_add(1));
                apply!(18, start, end.wrapping_sub(start));
                total = total.wrapping_add(apply!(19));
            }
            return total;
        }
        3 => {
            if !output {
                return apply!(20);
            }
            if requested == 0 {
                return 0;
            }
            if apply!(35) == 0 {
                apply!(24, 0);
                return 0;
            }
            let wanted = requested.wrapping_sub(1) as isize;
            if apply!(1) != 0 {
                let mut range = apply!(22, wanted);
                if range < 0 {
                    range = apply!(35);
                }
                apply!(18, 0, range);
                let units = apply!(23, wanted);
                apply!(24, units);
                return units;
            }
            apply!(15);
            let lines = apply!(16);
            let mut total: isize = 0;
            for line in 0..lines {
                if total >= wanted {
                    break;
                }
                let start = apply!(17, line);
                let end = apply!(17, line.wrapping_add(1));
                apply!(18, start, end.wrapping_sub(start));
                let units = apply!(19);
                apply!(25, units);
                let left = wanted.wrapping_sub(total);
                apply!(26);
                let copy = left.min(units);
                apply!(27, total, copy);
                total = total.wrapping_add(copy);
            }
            apply!(24, total);
            return total;
        }
        4 => {
            if apply!(1) != 0 {
                let bytes = apply!(28);
                apply!(29, bytes);
                apply!(30, bytes);
            } else {
                apply!(31);
            }
        }
        _ => {}
    }
    0
}
