//! Windows-specific Scintilla protocol, rendering mode and regex error-buffer policy.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, *mut isize) -> bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_message_sci(
    owner: *mut c_void,
    native: Native,
    message: u32,
    wparam: usize,
    lparam: isize,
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
    match message {
        2184 => return apply!(0),
        2772 => return apply!(1),
        2185 => return apply!(2),
        5000 => {
            if apply!(3) == 0 {
                return 0;
            }
            let length = apply!(4);
            if lparam == 0 {
                return length.wrapping_add(1);
            }
            if wparam == 0 {
                return 0;
            }
            let copied = (wparam.wrapping_sub(1) as isize).min(length);
            apply!(5, copied);
            return copied;
        }
        2400 => {
            apply!(6);
        }
        2630 => {
            let technology = wparam as i32;
            if (0..=4).contains(&technology) && apply!(7) != technology as isize {
                if technology > 0 {
                    if apply!(8) == 0 {
                        return 0;
                    }
                    apply!(9);
                } else {
                    apply!(10);
                }
                apply!(11);
                apply!(12, technology as isize);
                apply!(13, isize::from(technology == 0));
                apply!(14);
            }
        }
        2709 => {
            if apply!(7) == 0 {
                apply!(15, 0);
            } else {
                let direction = wparam as i32;
                if direction <= 2 {
                    apply!(15, direction as isize);
                }
            }
        }
        2447 => return apply!(16),
        2449 => return apply!(17),
        _ => {}
    }
    0
}
