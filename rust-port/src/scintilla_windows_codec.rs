//! Windows codec buffer sizing and document case/encoding selection policy.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, *mut isize) -> bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_codec(
    owner: *mut c_void,
    native: Native,
    kind: i32,
    parameter: i32,
) {
    macro_rules! apply {
        ($op:expr,$a:expr) => {{
            let mut reply = 0;
            if !unsafe { native(owner, $op, $a, &mut reply) } {
                return;
            }
            reply
        }};
        ($op:expr) => {
            apply!($op, 0)
        };
    }
    if kind < 3 {
        let length = if kind == 2 || apply!(0) == 0 {
            apply!(1)
        } else {
            0
        };
        apply!(2, length);
        if length != 0 {
            apply!(3, length);
        }
        return;
    }
    match kind {
        3 | 4 => {
            if apply!(4) != 0 {
                apply!(5);
            } else if kind == 3 {
                let page = apply!(6);
                apply!(7, page);
                apply!(8, 65001);
            } else {
                apply!(7, 65001);
                let page = apply!(6);
                apply!(8, page);
            }
        }
        5 => {
            if apply!(0) != 0 || parameter == 0 {
                apply!(5);
                return;
            }
            let page = apply!(6);
            if page == 65001 {
                apply!(9, isize::from(parameter == 1));
            } else {
                apply!(7, page);
                let flags = 0x01000000 | if parameter == 1 { 0x200 } else { 0x100 };
                apply!(10, flags);
                apply!(11, page);
            }
        }
        _ => {}
    }
}

