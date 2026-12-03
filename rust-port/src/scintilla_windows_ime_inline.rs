//! Inline IME tentative editing, indicator insertion and caret decisions.
use std::ffi::c_void;
#[repr(C)]
struct Reply {
    value: isize,
    length: usize,
    pointer: *const c_void,
}
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, isize, *mut Reply) -> bool;
unsafe fn call(owner: *mut c_void, native: Native, op: i32, a: isize, b: isize) -> Option<Reply> {
    let mut value = Reply {
        value: 0,
        length: 0,
        pointer: std::ptr::null(),
    };
    unsafe { native(owner, op, a, b, &mut value) }.then_some(value)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_inline_composition(
    owner: *mut c_void,
    native: Native,
    flags: isize,
) -> isize {
    macro_rules! apply {
        ($op:expr,$a:expr,$b:expr) => {
            match unsafe { call(owner, native, $op, $a, $b) } {
                Some(v) => v,
                None => return 0,
            }
        };
        ($op:expr,$a:expr) => {
            apply!($op, $a, 0)
        };
        ($op:expr) => {
            apply!($op, 0, 0)
        };
    }
    if apply!(0).value == 0 {
        return 0;
    }
    if apply!(1).value != 0 || apply!(2).value != 0 {
        apply!(3, 0);
        return 0;
    }
    let initial = if apply!(4).value != 0 {
        apply!(5);
        false
    } else {
        true
    };
    apply!(6, 0);
    apply!(7);
    if flags & 0x800 != 0 {
        apply!(8);
        apply!(9, 2);
    }
    if flags & 8 != 0 {
        let composition = apply!(10);
        if composition.length == 0 {
            apply!(11);
            return 0;
        }
        if initial {
            apply!(12);
        }
        apply!(13);
        apply!(14);
        let attributes = apply!(15);
        apply!(16);
        let mut index = 0usize;
        while index < composition.length {
            let unit = unsafe { *composition.pointer.cast::<u16>().add(index) };
            let width = if matches!(unit, 0xd800..=0xdfff) {
                2
            } else {
                1
            };
            apply!(17, index as isize, width);
            apply!(18, 1);
            apply!(19, index as isize);
            apply!(32);
            index += width as usize;
        }
        let mut only_target = true;
        for i in 0..attributes.length {
            if unsafe { *attributes.pointer.cast::<i32>().add(i) } != 33 {
                only_target = false;
                break;
            }
        }
        if !only_target {
            let mut offset = (composition.length as isize).wrapping_neg();
            if flags & 0x4000 == 0 && flags & 0x80 != 0 {
                offset = offset.wrapping_add(apply!(20).value);
            }
            if offset != 0 {
                let current = apply!(21).value;
                let caret = apply!(22, current, offset).value;
                apply!(23, caret.wrapping_sub(current));
            }
        }
        if apply!(24).value != 0 {
            apply!(6, 1);
        }
        apply!(30);
    }
    apply!(25);
    apply!(11);
    0
}
