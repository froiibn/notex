//! Windows pointer, context-menu and mouse configuration decisions.
use std::ffi::c_void;
#[repr(C)]
#[derive(Default)]
struct Reply {
    value: isize,
    x: f64,
    y: f64,
}
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, *mut Reply) -> bool;
#[unsafe(no_mangle)]
pub(crate) extern "C" fn notex_windows_mouse_modifiers(flags: usize, alt: bool) -> i32 {
    i32::from(flags & 4 != 0) | (i32::from(flags & 8 != 0) << 1) | (i32::from(alt) << 2)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_cursor(
    owner: *mut c_void,
    native: Native,
    kind: i32,
    parameter: isize,
) -> isize {
    macro_rules! apply {
        ($op:expr,$a:expr) => {{
            let mut reply = Reply::default();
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
            let mode = apply!(0).value;
            let cursor = if mode != -1 { mode } else { parameter };
            if cursor == 7 {
                let dpi = apply!(1).value as u32;
                let scale = apply!(2).x as f32;
                apply!(3, ((dpi as f32 * scale) as u32) as isize);
            } else {
                apply!(30, cursor);
            }
            0
        }
        1 => {
            if apply!(4).value == 2 {
                return 3;
            }
            if apply!(5).value != 0 {
                return apply!(6).value;
            }
            if apply!(7).value != 0 && apply!(8).value == 0 && apply!(9).value != 0 {
                return 2;
            }
            if apply!(19).value != 0 {
                return 8;
            }
            if apply!(20).value != -1 && apply!(21).value != -1 {
                return 8;
            }
            1
        }
        2 => {
            let point = apply!(10);
            if point.x == -1.0 && point.y == -1.0 {
                apply!(11);
                apply!(12);
                apply!(13);
            } else {
                apply!(14);
                apply!(15);
            }
            if apply!(16).value != 0 {
                apply!(17);
                0
            } else {
                apply!(18).value
            }
        }
        3 => {
            apply!(22);
            apply!(23);
            if apply!(24).value == 0 {
                let lines = apply!(25).value as u32;
                apply!(26, if lines == u32::MAX { 3 } else { lines } as isize);
            }
            apply!(27);
            0
        }
        4 => {
            if apply!(28).value == 1 {
                apply!(29).value
            } else {
                1
            }
        }
        _ => 0,
    }
}
