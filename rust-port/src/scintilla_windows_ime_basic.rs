//! IME/windowed composition, UTF16 character insertion and Hanja controllers.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, isize, *mut isize) -> bool;
unsafe fn call(owner: *mut c_void, native: Native, op: i32, a: isize, b: isize) -> Option<isize> {
    let mut value = 0;
    unsafe { native(owner, op, a, b, &mut value) }.then_some(value)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_add_wide(
    owner: *mut c_void,
    native: Native,
    text: *const u16,
    length: usize,
) {
    if length == 0 {
        return;
    }
    if unsafe { call(owner, native, 0, 0, 0) }.is_none() {
        return;
    }
    let mut index = 0;
    while index < length {
        let width = if matches!(unsafe { *text.add(index) }, 0xd800..=0xdfff) {
            2
        } else {
            1
        };
        if unsafe { call(owner, native, 1, index as isize, width) }.is_none() {
            return;
        }
        if unsafe { call(owner, native, 2, 0, 0) }.is_none() {
            return;
        }
        index += width as usize;
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_ime_basic(
    owner: *mut c_void,
    native: Native,
    kind: i32,
    flags: isize,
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
            if flags & 0x800 != 0 {
                if apply!(3) != 0 {
                    apply!(4);
                    apply!(5, 2);
                    apply!(6);
                    apply!(7);
                }
                return 0;
            }
            return apply!(8);
        }
        1 => {
            if apply!(9) != 0 {
                if apply!(3) == 0 {
                    return 0;
                }
                apply!(7);
                if apply!(10) != 0 {
                    apply!(11);
                }
                apply!(12);
            }
        }
        2 => {
            apply!(13, 0);
            apply!(14);
            apply!(15);
        }
        3 => {
            let start = apply!(16);
            let length = apply!(17);
            let end = start.wrapping_add(length);
            if apply!(18, start, end) > 0 {
                apply!(19, start, end);
                apply!(20);
                if apply!(21) != 0 {
                    apply!(22);
                    apply!(23);
                    apply!(24);
                    apply!(25);
                }
            }
        }
        4 => {
            let current = apply!(26);
            let length = apply!(27, current);
            if length < 2 {
                return 0;
            }
            apply!(28, current, current.wrapping_add(length));
            apply!(20);
            apply!(29, 4);
            if apply!(30) != 0 {
                apply!(31);
                if apply!(32) != 0 {
                    apply!(33, current, current.wrapping_add(length));
                }
            }
        }
        5 => {
            if apply!(34) > 1 {
                return 0;
            }
            if apply!(35) != 0 {
                apply!(36);
            } else {
                apply!(37);
            }
        }
        _ => {}
    }
    0
}
