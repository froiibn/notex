//! Windows system-caret allocation, lifetime sequencing and IME focus policy.
use std::ffi::c_void;
#[repr(C)]
#[derive(Default)]
struct Reply {
    value: isize,
    x: f64,
    y: f64,
}
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, isize, *mut Reply) -> bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_caret(owner: *mut c_void, native: Native, kind: i32) -> i32 {
    macro_rules! apply {
        ($op:expr,$a:expr,$b:expr) => {{
            let mut reply = Reply::default();
            if !unsafe { native(owner, $op, $a, $b, &mut reply) } {
                return 0;
            }
            reply
        }};
        ($op:expr) => {
            apply!($op, 0, 0)
        };
    }
    match kind {
        0 => {
            let width = apply!(0).value;
            if width != 0 && apply!(1).value != width {
                return 1;
            }
            let height = apply!(2).value;
            i32::from(height != 0 && apply!(3).value != height)
        }
        1 => {
            let width = apply!(0).value as i32;
            apply!(4, if width == 0 { 1 } else { width } as isize, 0);
            let height = apply!(2).value;
            apply!(5, height, 0);
            let width = apply!(1).value as i32;
            let height = apply!(3).value as i32;
            let size = ((width.wrapping_add(15) & !15) >> 3).wrapping_mul(height);
            apply!(6, size as isize, 0);
            let bitmap = apply!(7).value;
            apply!(8, bitmap, 0);
            let result = apply!(9).value as i32;
            if apply!(10).value == 0 {
                apply!(11);
            }
            result
        }
        2 => {
            apply!(12);
            let result = apply!(13).value as i32;
            if apply!(14).value != 0 {
                apply!(15);
                apply!(8, 0, 0);
            }
            result
        }
        3 => {
            if apply!(16).value != 0 {
                if apply!(17).value != 0 {
                    return 0;
                }
                if apply!(18).value != 0 {
                    apply!(19);
                    apply!(20);
                }
                let point = apply!(21);
                apply!(22, (point.x as i32) as isize, (point.y as i32) as isize);
            }
            0
        }
        4 => {
            apply!(23);
            apply!(24);
            0
        }
        _ => 0,
    }
}
