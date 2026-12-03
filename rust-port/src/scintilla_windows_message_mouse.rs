//! Windows button/motion/wheel routing and scroll/zoom arithmetic.
use std::ffi::c_void;
#[repr(C)]
#[derive(Default)]
struct Reply {
    value: isize,
    real: f64,
}
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, *mut Reply) -> bool;
fn round_long(value: f64) -> i32 {
    let rounded = value.round();
    if !rounded.is_finite() || rounded < i32::MIN as f64 || rounded > i32::MAX as f64 {
        i32::MIN
    } else {
        rounded as i32
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_message_mouse(
    owner: *mut c_void,
    native: Native,
    message: u32,
    wparam: usize,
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
    match message {
        0x201 => {
            if apply!(0).value != 0 {
                apply!(1);
            }
            apply!(2);
            apply!(3);
            apply!(4);
        }
        0x202 => {
            apply!(5);
        }
        0x204 => {
            apply!(3);
            if apply!(6).value == 0 {
                apply!(7);
                apply!(8);
            }
            apply!(9);
        }
        0x207 => {
            apply!(3);
        }
        0x200 => {
            apply!(10);
            if apply!(11).value != 0 {
                apply!(12, 1);
                apply!(13);
            }
        }
        0x2a3 => {
            apply!(12, 0);
            apply!(14);
            return apply!(15).value;
        }
        0x20a | 0x20e => {
            if apply!(16).value == 0 && apply!(17).value == 0 {
                return apply!(15).value;
            }
            if apply!(18).value != 0 {
                apply!(19);
                return 0;
            }
            if message == 0x20e || wparam & 4 != 0 {
                if apply!(20).value != 0 || apply!(21).value == 0 {
                    return apply!(15).value;
                }
                let horizontal = isize::from(message == 0x20e);
                if apply!(22, horizontal).value != 0 {
                    let chars = apply!(21).value as u32;
                    let actions = apply!(23, horizontal).value as i32;
                    let mut count = chars.wrapping_mul(actions as u32) as i32;
                    if horizontal != 0 {
                        count = count.wrapping_neg();
                    }
                    let width = round_long(count as f64 * apply!(24).real);
                    let offset = (apply!(25).value as i32).wrapping_add(width);
                    apply!(26, offset as isize);
                }
                return horizontal;
            }
            if apply!(27).value != 0 && apply!(22, 0).value != 0 {
                let mut lines = apply!(27).value as u32 as isize;
                if apply!(27).value as u32 == u32::MAX {
                    lines = apply!(28).value.wrapping_sub(1);
                }
                if lines == 0 {
                    lines = 1;
                }
                lines = lines.wrapping_mul(apply!(23, 0).value);
                if wparam & 8 != 0 {
                    apply!(29, if lines < 0 { 2333 } else { 2334 });
                } else {
                    let top = apply!(30).value;
                    apply!(31, top.wrapping_add(lines));
                }
            }
        }
        _ => {}
    }
    0
}
