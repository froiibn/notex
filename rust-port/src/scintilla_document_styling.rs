//! Document styling/reentrancy, notification order and lazy styling policy.
use std::ffi::c_void;
#[repr(C)]
struct Reply {
    value: isize,
    start: isize,
    end: isize,
}
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, isize, *mut Reply) -> bool;
unsafe fn call(
    owner: *mut c_void,
    native: Native,
    operation: i32,
    a: isize,
    b: isize,
) -> Option<Reply> {
    let mut reply = Reply {
        value: 0,
        start: -1,
        end: -1,
    };
    unsafe { native(owner, operation, a, b, &mut reply) }.then_some(reply)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_style_dispatch(
    owner: *mut c_void,
    native: Native,
    copy: bool,
    length: isize,
) -> bool {
    macro_rules! apply {
        ($op:expr,$a:expr,$b:expr) => {
            match unsafe { call(owner, native, $op, $a, $b) } {
                Some(value) => value,
                None => return false,
            }
        };
        ($op:expr) => {
            apply!($op, 0, 0)
        };
    }
    let entered = apply!(0).value;
    if entered != 0 {
        return false;
    }
    apply!(1, entered + 1, 0);
    let changed = apply!(2, isize::from(copy), 0);
    if copy {
        let end = apply!(3).value;
        apply!(4, end.wrapping_add(length), 0);
    }
    if changed.start >= 0 {
        apply!(
            5,
            changed.start,
            changed.end.wrapping_sub(changed.start).wrapping_add(1)
        );
    }
    if !copy {
        let end = apply!(3).value;
        apply!(4, end.wrapping_add(length), 0);
    }
    let entered = apply!(0).value;
    apply!(1, entered.wrapping_sub(1), 0);
    true
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_ensure_styled(
    owner: *mut c_void,
    native: Native,
    position: isize,
) {
    macro_rules! apply {
        ($op:expr,$a:expr,$b:expr) => {
            match unsafe { call(owner, native, $op, $a, $b) } {
                Some(value) => value.value,
                None => return,
            }
        };
        ($op:expr) => {
            apply!($op, 0, 0)
        };
    }
    if apply!(0) != 0 || position <= apply!(3) {
        return;
    }
    apply!(12);
    if apply!(6) != 0 && apply!(7) == 0 {
        let end = apply!(3);
        let start = apply!(8, end, 0);
        apply!(9, start, position);
    } else {
        let mut index = 0;
        while position > apply!(3) && index < apply!(10) {
            apply!(11, index, position);
            index += 1;
        }
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_document_style_clock(clock: i32) -> i32 {
    clock.wrapping_add(1) % 0x100000
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_start_styling(end: *mut isize, position: isize) {
    unsafe { *end = position };
}
