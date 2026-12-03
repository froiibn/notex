//! Document text mutation gates, observer order and reentrancy policy.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, isize, *mut isize) -> bool;
unsafe fn call(owner: *mut c_void, native: Native, op: i32, a: isize, b: isize) -> Option<isize> {
    let mut value = 0;
    unsafe { native(owner, op, a, b, &mut value) }.then_some(value)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_mutate(
    owner: *mut c_void,
    native: Native,
    insert: bool,
    position: isize,
    mut length: isize,
) -> isize {
    macro_rules! apply {
        ($op:expr,$a:expr,$b:expr) => {
            match unsafe { call(owner, native, $op, $a, $b) } {
                Some(v) => v,
                None => return 0,
            }
        };
        ($op:expr) => {
            apply!($op, 0, 0)
        };
    }
    if length <= 0 {
        return 0;
    }
    if insert {
        apply!(1);
    } else if position < 0 || position.wrapping_add(length) > apply!(0) {
        return 0;
    }
    apply!(2);
    if insert && apply!(3) != 0 {
        return 0;
    }
    let entered = apply!(4);
    if entered != 0 {
        return 0;
    }
    apply!(5, entered.wrapping_add(1), 0);
    if insert || apply!(3) == 0 {
        if insert {
            apply!(25);
            apply!(20);
            if apply!(26) != 0 {
                if apply!(27) != 0 {
                    let entered = apply!(4);
                    apply!(5, entered.wrapping_sub(1), 0);
                    return 0;
                }
                length = apply!(28);
            }
        }
        if apply!(6) != 0 && apply!(7) != 0 {
            apply!(8);
        }
        apply!(if insert { 21 } else { 22 });
        let lines = apply!(11);
        let saved = apply!(12) != 0;
        apply!(if insert { 30 } else { 13 });
        if saved && apply!(6) != 0 {
            apply!(14);
        }
        let modified = if insert || position < apply!(0) || position == 0 {
            position
        } else {
            apply!(17, position, 0)
        };
        apply!(16, modified, 0);
        let added = apply!(11).wrapping_sub(lines);
        apply!(if insert { 23 } else { 24 }, 0, added);
        if insert && apply!(26) != 0 {
            apply!(29);
        }
    }
    let entered = apply!(4);
    apply!(5, entered.wrapping_sub(1), 0);
    if insert {
        length
    } else {
        isize::from(apply!(3) == 0)
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_readonly_check(owner: *mut c_void, native: Native) {
    macro_rules! apply {
        ($op:expr,$a:expr) => {
            match unsafe { call(owner, native, $op, $a, 0) } {
                Some(v) => v,
                None => return,
            }
        };
        ($op:expr) => {
            apply!($op, 0)
        };
    }
    if apply!(3) != 0 && apply!(33) == 0 {
        let entered = apply!(33);
        apply!(34, entered.wrapping_add(1));
        apply!(35);
        let entered = apply!(33);
        apply!(34, entered.wrapping_sub(1));
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_document_modified_at(end: isize, position: isize) -> isize {
    end.min(position)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_savepoint(owner: *mut c_void, native: Native) {
    if unsafe { call(owner, native, 32, 0, 0) }.is_some() {
        unsafe { call(owner, native, 31, 0, 0) };
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_end_undo(owner: *mut c_void, native: Native) {
    if unsafe { call(owner, native, 36, 0, 0) }.is_none() {
        return;
    }
    if unsafe { call(owner, native, 37, 0, 0) } == Some(0) {
        unsafe { call(owner, native, 38, 0, 0) };
    }
}
