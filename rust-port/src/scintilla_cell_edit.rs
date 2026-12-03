//! CellBuffer edit/undo/redo sequencing over native ownership callbacks.
//! Original: scintilla/src/CellBuffer.cxx, Neil Hodgson, Scintilla license.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, isize, *mut isize) -> bool;
unsafe fn call(
    owner: *mut c_void,
    native: Native,
    operation: i32,
    a: isize,
    b: isize,
) -> Option<isize> {
    let mut value = 0;
    unsafe { native(owner, operation, a, b, &mut value) }.then_some(value)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_cell_buffer_edit(
    owner: *mut c_void,
    native: Native,
    operation: i32,
    action: i32,
    length: isize,
) -> i32 {
    macro_rules! apply {
        ($op:expr,$a:expr,$b:expr) => {
            match unsafe { call(owner, native, $op, $a, $b) } {
                Some(value) => value,
                None => return 0,
            }
        };
        ($op:expr) => {
            apply!($op, 0, 0)
        };
    }
    match operation {
        0 => {
            if apply!(0) != 0 {
                return 0;
            }
            if apply!(1) != 0 {
                apply!(3);
            }
            apply!(4);
            if apply!(2) != 0 {
                let collecting = apply!(1);
                let before = apply!(5);
                apply!(6, collecting, before);
            }
        }
        1 => {
            if apply!(0) != 0 {
                return 0;
            }
            if apply!(1) != 0 {
                apply!(7);
                apply!(8);
            }
            if apply!(2) != 0 {
                let before = apply!(5);
                let detach = apply!(9);
                apply!(10, before, detach);
            }
            apply!(11);
        }
        2 => {
            if apply!(2) != 0 && apply!(12) != 0 {
                apply!(13);
            }
            if action == 0 {
                if apply!(14) < length {
                    return 1;
                }
                if apply!(2) != 0 {
                    let before = apply!(12) != 0;
                    let restore = before && apply!(15) == 0;
                    apply!(16, isize::from(restore), 0);
                }
                apply!(11);
            } else if action == 1 {
                apply!(4);
                if apply!(2) != 0 {
                    let detach = apply!(15);
                    apply!(17, detach, 0);
                }
            }
            apply!(18);
        }
        3 => {
            if action == 0 {
                apply!(4);
                if apply!(2) != 0 {
                    let collecting = apply!(1);
                    let before = apply!(19) != 0 && apply!(9) == 0;
                    apply!(6, collecting, isize::from(before));
                }
            } else if action == 1 {
                if apply!(2) != 0 {
                    let before = apply!(5);
                    let detach = apply!(9);
                    apply!(10, before, detach);
                }
                apply!(11);
            }
            if apply!(2) != 0 && apply!(20) != 0 {
                apply!(21);
            }
            apply!(22);
        }
        _ => {}
    }
    0
}
