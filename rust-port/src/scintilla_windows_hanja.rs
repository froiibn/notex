//! Korean dictionary fallback, COM success predicates and Hanja conversion traversal.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32, usize, *mut isize) -> bool;
#[unsafe(no_mangle)]
extern "C" fn notex_windows_hanja_result(result: i32, kind: i32, value: i32) -> bool {
    result >= 0 && (kind == 0 || value > 0)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_hanja_control(
    owner: *mut c_void,
    native: Native,
    kind: i32,
) -> bool {
    macro_rules! apply {
        ($op:expr,$a:expr) => {{
            let mut reply = 0;
            if !unsafe { native(owner, $op, $a, &mut reply) } {
                return false;
            }
            reply
        }};
        ($op:expr) => {
            apply!($op, 0)
        };
    }
    match kind {
        0 => {
            if apply!(0) >= 0 && apply!(1) >= 0 && apply!(2) != 0 {
                apply!(3);
                return apply!(4) >= 0;
            }
            false
        }
        1 => apply!(5) != 0 || apply!(6) != 0,
        2 => {
            let mut changed = false;
            if apply!(7) != 0 {
                let length = apply!(8) as usize;
                for index in 0..length {
                    let character = apply!(9, index) as usize;
                    if apply!(10, character) != 0 {
                        if apply!(11, character) != 0 {
                            changed = true;
                            apply!(12, index);
                        }
                        apply!(13);
                    }
                }
                apply!(14);
            }
            changed
        }
        _ => false,
    }
}
