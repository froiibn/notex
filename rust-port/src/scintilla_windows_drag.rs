//! OLE drag lifecycle decisions; native callbacks retain COM/Win32 ABI.
use std::ffi::c_void;
#[repr(C)]
struct Reply {
    value: isize,
    effect: u32,
}
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, *mut Reply) -> bool;
unsafe fn call(owner: *mut c_void, native: Native, op: i32, a: isize) -> Option<Reply> {
    let mut r = Reply {
        value: 0,
        effect: 0,
    };
    unsafe { native(owner, op, a, &mut r) }.then_some(r)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_drag_lifecycle(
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
    match kind {
        0 => {
            apply!(0);
            apply!(1);
            let result = apply!(2, 3);
            if result.value >= 0
                && result.value == 0x40100
                && result.effect == 2
                && apply!(3).value != 0
            {
                apply!(4);
            }
            apply!(5);
            apply!(6);
        }
        1 => {
            if apply!(7).value == 0 {
                unsafe { *effect = 0 };
                return 0;
            }
            if apply!(8).value == 0 {
                return 0x80004003u32 as i32;
            }
            let text = apply!(9).value == 0;
            apply!(10, isize::from(text));
            let chosen = if text { apply!(11).effect } else { 0 };
            unsafe { *effect = chosen };
        }
        2 => {
            if apply!(7).value == 0 || apply!(12).value == 0 || apply!(13).value != 0 {
                unsafe { *effect = 0 };
                return 0;
            }
            let chosen = apply!(11).effect;
            unsafe { *effect = chosen };
            apply!(14);
            apply!(15);
            apply!(16);
        }
        3 => {
            apply!(6);
        }
        _ => {}
    }
    0
}
#[unsafe(no_mangle)]
extern "C" fn notex_windows_drag_failure_status() -> i32 {
    1
}
