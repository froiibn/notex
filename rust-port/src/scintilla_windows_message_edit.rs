//! Windows edit-control selection and line messages, preserving 32-bit ABI fields.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, isize, *mut isize) -> bool;
#[repr(C)]
struct CharRange {
    minimum: i32,
    maximum: i32,
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_message_edit(
    owner: *mut c_void,
    native: Native,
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
    match message {
        0xc9 => {
            let position = if (wparam as isize) < 0 {
                apply!(0)
            } else {
                wparam as isize
            };
            return apply!(3, position, 0);
        }
        0x436 => return apply!(3, lparam, 0),
        0xb0 => {
            if wparam != 0 {
                let start = apply!(0) as u32;
                unsafe { (wparam as *mut u32).write(start) };
            }
            if lparam != 0 {
                let end = apply!(1) as u32;
                unsafe { (lparam as *mut u32).write(end) };
            }
            let start = apply!(0) as u16 as u32;
            let end = apply!(1) as u16 as u32;
            return (start | (end << 16)) as isize;
        }
        0x434 => {
            if lparam == 0 {
                return 0;
            }
            let pointer = lparam as *mut CharRange;
            let start = apply!(0) as i32;
            unsafe { std::ptr::addr_of_mut!((*pointer).minimum).write(start) };
            let end = apply!(1) as i32;
            unsafe { std::ptr::addr_of_mut!((*pointer).maximum).write(end) };
        }
        0xb1 => {
            let mut start = wparam as isize;
            let mut end = lparam;
            if start == 0 && end == -1 {
                end = apply!(2);
            }
            if start == -1 {
                start = end;
            }
            apply!(4, end, start);
            apply!(5);
        }
        0x437 => {
            if lparam == 0 {
                return 0;
            }
            let pointer = lparam as *const CharRange;
            apply!(6);
            let minimum = unsafe { std::ptr::addr_of!((*pointer).minimum).read() };
            let maximum = unsafe { std::ptr::addr_of!((*pointer).maximum).read() };
            if minimum == 0 && maximum == -1 {
                let length = apply!(2);
                let minimum = unsafe { std::ptr::addr_of!((*pointer).minimum).read() } as isize;
                apply!(4, minimum, length);
            } else {
                apply!(4, minimum as isize, maximum as isize);
            }
            apply!(5);
            let start = apply!(0);
            return apply!(3, start, 0);
        }
        _ => {}
    }
    0
}

