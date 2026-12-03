//! Focus/IME/idle Windows message routing and timer fairness arithmetic.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, isize, *mut isize) -> bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_message_lifecycle(
    owner: *mut c_void,
    native: Native,
    kind: i32,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    macro_rules! apply {
        ($op:expr,$a:expr,$b:expr) => {{
            let mut reply = 0;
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
        0 => match message {
            8 => {
                apply!(0);
                if wparam == 0 || (apply!(1) == 0 && apply!(2) == 0) {
                    apply!(3, 0, 0);
                    apply!(4);
                }
                if apply!(6) != 0 {
                    apply!(7);
                }
            }
            7 => {
                apply!(3, 1, 0);
                apply!(4);
                apply!(5);
            }
            _ => {}
        },
        1 => match message {
            0x51 | 0x50 | 0x282 => return apply!(8, lparam, 0),
            0x290 => {
                if wparam == 0x19 {
                    apply!(9);
                }
                return apply!(8, lparam, 0);
            }
            0x288 => {
                if wparam == 4 {
                    return apply!(10);
                }
                if wparam == 7 {
                    return apply!(11);
                }
                return apply!(8, lparam, 0);
            }
            0x10d => {
                if apply!(12) != 0 || apply!(13) == 1 {
                    return 0;
                }
                apply!(14);
                return apply!(8, lparam, 0);
            }
            0x10e => {
                apply!(15);
                return apply!(8, lparam, 0);
            }
            0x10f => {
                return if apply!(12) != 0 || apply!(13) == 1 {
                    apply!(16)
                } else {
                    apply!(17)
                };
            }
            0x281 => {
                let inline = apply!(12) != 0 || apply!(13) == 1;
                let parameter = if inline && wparam != 0 {
                    lparam & 0x7fff_ffff
                } else {
                    lparam
                };
                return apply!(8, parameter, 0);
            }
            _ => {}
        },
        2 => match message {
            5001 => {
                if apply!(18) != 0 && (lparam != 0 || apply!(19) == 258) {
                    if apply!(20) != 0 {
                        let current = apply!(21) as u32;
                        let start = if wparam != 0 { wparam as u32 } else { current };
                        if current >= start && current > 50 && current - 50 < start {
                            apply!(22, start as isize, 0);
                        }
                    } else {
                        apply!(23);
                    }
                }
            }
            5002 => {
                apply!(24);
            }
            _ => {}
        },
        _ => {}
    }
    0
}
