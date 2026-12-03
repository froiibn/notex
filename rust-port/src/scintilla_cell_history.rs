//! Change-history reconstruction and undo-position acceptance policy.
//! Native storage construction/destruction and all exception transport stay C++.
use std::ffi::c_void;
type Restore =
    unsafe extern "C" fn(*mut c_void, i32, isize, isize, isize, bool, bool, *mut isize) -> bool;
#[expect(clippy::too_many_arguments, reason = "Native adapter keeps pointer ownership and call arguments explicit")]
unsafe fn restore_call(
    owner: *mut c_void,
    native: Restore,
    operation: i32,
    index: isize,
    position: isize,
    length: isize,
    a: bool,
    b: bool,
) -> Option<isize> {
    let mut value = 0;
    unsafe { native(owner, operation, index, position, length, a, b, &mut value) }.then_some(value)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_cell_restore_history(
    owner: *mut c_void,
    native: Restore,
    coalesce: i32,
) {
    macro_rules! apply {
        ($op:expr,$index:expr,$position:expr,$length:expr,$a:expr,$b:expr) => {
            match unsafe { restore_call(owner, native, $op, $index, $position, $length, $a, $b) } {
                Some(value) => value,
                None => return,
            }
        };
        ($op:expr) => {
            apply!($op, 0, 0, 0, false, false)
        };
    }
    let save = apply!(0);
    let detach = apply!(1);
    let current = apply!(2);
    let mut index = 0;
    while index < apply!(3) {
        let kind = ((apply!(4, index, 0, 0, false, false) as i32 & !coalesce) as u8) as i32;
        let position = apply!(5, index, 0, 0, false, false);
        let length = apply!(6, index, 0, 0, false, false);
        let before = index < save || (detach >= 0 && detach > index);
        let after = detach >= 0 && detach < index;
        match kind {
            0 => {
                apply!(7, index, position, length, true, before);
            }
            1 => {
                apply!(8, index, position, length, before, after);
            }
            _ => {}
        }
        apply!(9);
        index += 1;
    }
    let mut index = apply!(3) - 1;
    while index >= current {
        let kind = ((apply!(4, index, 0, 0, false, false) as i32 & !coalesce) as u8) as i32;
        let position = apply!(5, index, 0, 0, false, false);
        let length = apply!(6, index, 0, 0, false, false);
        let before = index < save;
        let after = detach >= 0 && detach < index;
        if before {
            apply!(10);
        }
        match kind {
            0 => {
                apply!(11, index, position, length, before && !after, false);
            }
            1 => {
                apply!(12, index, position, length, after, false);
            }
            _ => {}
        }
        apply!(9);
        index -= 1;
    }
}

type Native = unsafe extern "C" fn(*mut c_void, i32, isize, *mut isize) -> bool;
unsafe fn call(owner: *mut c_void, native: Native, operation: i32, a: isize) -> Option<isize> {
    let mut value = 0;
    unsafe { native(owner, operation, a, &mut value) }.then_some(value)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_cell_history_policy(
    owner: *mut c_void,
    native: Native,
    operation: i32,
    action: isize,
) -> i32 {
    macro_rules! apply {
        ($op:expr,$a:expr) => {
            match unsafe { call(owner, native, $op, $a) } {
                Some(value) => value,
                None => return 0,
            }
        };
        ($op:expr) => {
            apply!($op, 0)
        };
    }
    if operation == 1 {
        if action != 0 {
            if apply!(1) == 0 && apply!(11) == 0 {
                let length = apply!(6);
                apply!(7, length);
            }
        } else {
            apply!(5);
        }
        return 0;
    }
    apply!(0, action);
    if apply!(1) == 0 {
        return 0;
    }
    if apply!(2) >= 0 && apply!(3) >= 0 {
        apply!(4);
        apply!(5);
        return 1;
    }
    let delta = apply!(10, action);
    let length = apply!(6);
    apply!(7, length.wrapping_sub(delta));
    apply!(8);
    let length = apply!(6);
    let history_length = apply!(9);
    if length != history_length {
        apply!(4);
        apply!(5);
        return 1;
    }
    0
}
