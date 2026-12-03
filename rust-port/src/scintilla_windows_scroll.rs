//! Windows scroll-bar diffing and scroll-message dispatch decisions.
use std::ffi::c_void;
#[repr(C)]
struct Reply {
    value: isize,
    a: isize,
    b: isize,
    c: isize,
    width: f64,
}
type Native = unsafe extern "C" fn(*mut c_void, i32, i32, isize, isize, isize, *mut Reply) -> bool;
unsafe fn call(
    owner: *mut c_void,
    native: Native,
    op: i32,
    bar: i32,
    a: isize,
    b: isize,
    c: isize,
) -> Option<Reply> {
    let mut r = Reply {
        value: 0,
        a: 0,
        b: 0,
        c: 0,
        width: 0.0,
    };
    unsafe { native(owner, op, bar, a, b, c, &mut r) }.then_some(r)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_scroll_control(
    owner: *mut c_void,
    native: Native,
    kind: i32,
    a: isize,
    b: isize,
    c: isize,
) -> bool {
    macro_rules! apply {
        ($op:expr,$bar:expr,$a:expr,$b:expr,$c:expr) => {
            match unsafe { call(owner, native, $op, $bar, $a, $b, $c) } {
                Some(v) => v,
                None => return false,
            }
        };
        ($op:expr,$a:expr) => {
            apply!($op, 0, $a, 0, 0)
        };
        ($op:expr) => {
            apply!($op, 0, 0, 0, 0)
        };
    }
    match kind {
        0 => {
            if apply!(0).value == 0 {
                return false;
            }
            apply!(1);
            if apply!(2).value != a {
                apply!(3);
                apply!(4, a);
            }
        }
        1 => {
            apply!(1);
            let previous = apply!(5);
            if previous.a != a || previous.b != b || previous.c != c {
                apply!(6, 0, a, b, c);
                return true;
            }
        }
        2 => {
            if apply!(0).value == 0 {
                return false;
            }
            let mut page = b;
            if apply!(7).value == 0 {
                page = a.wrapping_add(1);
            }
            let mut changed = apply!(8, 1, 0, a, page).value != 0;
            let range = apply!(9);
            if apply!(8, 0, 0, range.b, range.a).value != 0 {
                changed = true;
                if apply!(10).value < range.a {
                    apply!(11, 0);
                }
            }
            return changed;
        }
        3 => {
            apply!(1);
            let mut line = apply!(12).value;
            match a & 0xffff {
                0 => line = line.wrapping_sub(1),
                1 => line = line.wrapping_add(1),
                2 => line = line.wrapping_sub(apply!(13).value),
                3 => line = line.wrapping_add(apply!(13).value),
                6 => line = 0,
                7 => line = apply!(14).value,
                4 | 5 => line = apply!(19).value,
                _ => {}
            }
            apply!(15, line);
        }
        4 => {
            let mut position = apply!(16).value as i32;
            let page = (apply!(17).width * 2.0 / 3.0) as i32;
            match a & 0xffff {
                0 => position = position.wrapping_sub(20),
                1 => position = position.wrapping_add(20),
                2 => position = position.wrapping_sub(page),
                3 => position = position.wrapping_add(page),
                6 => position = 0,
                7 => position = apply!(10).value as i32,
                4 | 5
                    if apply!(1).value != 0 => {
                        position = apply!(19).value as i32;
                    }
                _ => {}
            }
            apply!(18, position as isize);
        }
        _ => {}
    }
    false
}
