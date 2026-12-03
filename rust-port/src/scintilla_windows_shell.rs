//! Windows notification/menu/window creation, unregister and cursor-cache policies.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, *mut isize) -> bool;
#[repr(C)]
struct MenuPlan {
    flags: u32,
    command: usize,
    separator: bool,
}
#[unsafe(no_mangle)]
extern "C" fn notex_windows_menu_plan(first: u8, command: i32, enabled: bool) -> MenuPlan {
    if first == 0 {
        MenuPlan {
            flags: 0x800,
            command: 0,
            separator: true,
        }
    } else {
        MenuPlan {
            flags: if enabled { 0 } else { 3 },
            command: command as isize as usize,
            separator: false,
        }
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_shell(
    owner: *mut c_void,
    native: Native,
    kind: i32,
    parameter: isize,
) -> isize {
    macro_rules! apply {
        ($op:expr,$a:expr) => {{
            let mut reply = 0;
            if !unsafe { native(owner, $op, $a, &mut reply) } {
                return 0;
            }
            reply
        }};
        ($op:expr) => {
            apply!($op, 0)
        };
    }
    match kind {
        0 => {
            if apply!(0) != 0 {
                apply!(1, if parameter != 0 { 512 } else { 256 });
            }
            apply!(2, parameter);
            0
        }
        1 => {
            apply!(3);
            apply!(4, isize::from(parameter & 1 != 0));
            0
        }
        2 => {
            if apply!(5) == 0 {
                let window = apply!(6);
                apply!(7, window);
                apply!(8, window);
            }
            0
        }
        3 => {
            let mut result = true;
            if apply!(9) != 0 {
                if apply!(10) == 0 {
                    result = false;
                }
                apply!(11);
            }
            if apply!(12) != 0 {
                if apply!(13) == 0 {
                    result = false;
                }
                apply!(14);
            }
            isize::from(result)
        }
        4 => {
            let cursor = apply!(15);
            if cursor != 0 {
                if apply!(16) != 0 {
                    return cursor;
                }
                apply!(17);
            }
            apply!(18);
            let cursor = apply!(19);
            apply!(20, cursor);
            if cursor != 0 { cursor } else { apply!(21) }
        }
        _ => 0,
    }
}
