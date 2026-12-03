//! OLE drop/data-transfer and clipboard-open retry policies.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, *mut isize) -> bool;
unsafe fn call(owner: *mut c_void, native: Native, op: i32, a: isize) -> Option<isize> {
    let mut value = 0;
    unsafe { native(owner, op, a, &mut value) }.then_some(value)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_drop_data(
    owner: *mut c_void,
    native: Native,
    kind: i32,
    effect: *mut u32,
) -> i32 {
    macro_rules! apply {
        ($op:expr,$a:expr) => {
            match unsafe { call(owner, native, $op, $a) } {
                Some(v) => v,
                None => return 0x80004005u32 as i32,
            }
        };
        ($op:expr) => {
            apply!($op, 0)
        };
    }
    if kind == 0 {
        let chosen = apply!(0) as u32;
        unsafe { *effect = chosen };
        if apply!(1) == 0 {
            unsafe { *effect = 0 };
            return 0;
        }
        if apply!(2) == 0 {
            return 0x80004003u32 as i32;
        }
        apply!(3);
        let result = apply!(4) as i32;
        if result < 0 {
            return result;
        }
        if apply!(5) != 0 {
            apply!(6);
            if apply!(7) != 0 {
                apply!(8);
            }
            apply!(9);
        }
        apply!(10);
        if apply!(11) != 0 {
            return 0;
        }
        let rectangular = apply!(12) == 0;
        apply!(13);
        apply!(14);
        let moving = unsafe { *effect } == 2;
        apply!(15, isize::from(moving) | (isize::from(rectangular) << 1));
    } else {
        if apply!(20) == 0 {
            return 0x80040064u32 as i32;
        }
        apply!(21);
        apply!(22);
        if apply!(23) != 0 {
            apply!(24);
        } else {
            apply!(25);
        }
        apply!(26);
    }
    0
}
type Clipboard = unsafe extern "C" fn(*mut c_void, i32, u32) -> bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_open_clipboard(owner: *mut c_void, native: Clipboard) -> bool {
    for attempt in 0..8u32 {
        if attempt > 0 {
            unsafe { native(owner, 1, 1 << (attempt - 1)) };
        }
        if unsafe { native(owner, 0, 0) } {
            return true;
        }
    }
    false
}
