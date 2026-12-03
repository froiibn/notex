//! Lazy backward-character, indentation and paragraph wrapper decisions.
use std::ffi::c_void;
#[repr(C)]
#[derive(Default)]
struct Reply {
    value: isize,
    second: isize,
}
type Native = unsafe extern "C" fn(*const c_void, i32, isize, isize, *mut Reply) -> bool;
#[unsafe(no_mangle)]
extern "C" fn notex_document_guard_condition(a: isize, b: isize) -> bool {
    a >= b
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_guards(
    owner: *const c_void,
    native: Native,
    kind: i32,
    parameter: isize,
) -> Reply {
    macro_rules! apply {
        ($op:expr,$a:expr,$b:expr) => {{
            let mut r = Reply::default();
            if !unsafe { native(owner, $op, $a, $b, &mut r) } {
                return Reply::default();
            }
            r
        }};
        ($op:expr) => {
            apply!($op, 0, 0)
        };
    }
    let value = match kind {
        0 => {
            if parameter <= 0 {
                return Reply {
                    value: 0xfffd,
                    second: 0,
                };
            }
            let previous = apply!(0, parameter.wrapping_sub(1), 0).value;
            let page = apply!(1).value;
            return if page == 0 || (page == 65001 && previous < 128) {
                Reply {
                    value: previous,
                    second: 1,
                }
            } else {
                apply!(2, parameter, 0)
            };
        }
        1 => {
            if parameter < 0 || parameter >= apply!(3).value {
                return Reply::default();
            }
            let start = apply!(4, parameter, 0).value;
            let tab = apply!(5).value;
            apply!(6, start, if tab != 0 { tab } else { 1 }).value
        }
        2 => {
            if parameter < 0 {
                return Reply::default();
            }
            let start = apply!(7, parameter, 0).value;
            start.wrapping_add(apply!(6, start, 0).second)
        }
        3 => {
            let start = apply!(4, parameter, 0).value;
            let end = apply!(8, parameter, 0).value;
            isize::from(apply!(9, start, end).value >= end)
        }
        _ => 0,
    };
    Reply { value, second: 0 }
}
