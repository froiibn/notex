//! Windows key routing, consumed-key state and UTF16/UTF32 input sequencing.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32, usize, *mut isize) -> bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_message_key(
    owner: *mut c_void,
    native: Native,
    message: u32,
    wparam: usize,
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
        0x104 | 0x100 => {
            apply!(0);
            let alt = apply!(1) != 0;
            if alt && apply!(2) != 0 {
                return apply!(5);
            }
            let result = apply!(3, usize::from(alt));
            if result == 0 && apply!(4) == 0 {
                return apply!(5);
            }
        }
        0x101 => return apply!(5),
        0x102 => {
            apply!(6);
            let character = wparam as u16;
            if apply!(7, usize::from(character)) != 0 || apply!(4) == 0 {
                if (0xd800..=0xdbff).contains(&character) {
                    apply!(8, usize::from(character));
                } else {
                    apply!(9, usize::from(character));
                    if (0xdc00..=0xdfff).contains(&character) {
                        let high = apply!(10) as usize;
                        apply!(11, high);
                    }
                    apply!(12);
                    apply!(13);
                }
            }
            return 0;
        }
        0x109 => {
            if wparam == 0xffff {
                return 1;
            }
            if apply!(4) != 0 {
                return 1;
            }
            apply!(14);
            return 0;
        }
        _ => {}
    }
    0
}
