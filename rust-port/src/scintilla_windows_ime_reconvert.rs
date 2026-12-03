//! IME reconversion/document-feed range, ABI-record and selection policies.
use std::ffi::c_void;
#[repr(C)]
struct Record {
    size: u32,
    version: u32,
    string_length: u32,
    string_offset: u32,
    composition_length: u32,
    composition_offset: u32,
    target_length: u32,
    target_offset: u32,
}
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, isize, *mut isize) -> bool;
unsafe fn call(owner: *mut c_void, native: Native, op: i32, a: isize, b: isize) -> Option<isize> {
    let mut value = 0;
    unsafe { native(owner, op, a, b, &mut value) }.then_some(value)
}
unsafe fn record(pointer: *mut Record, length: usize, composition: u32, offset: u32) {
    unsafe {
        std::ptr::addr_of_mut!((*pointer).version).write(0);
        std::ptr::addr_of_mut!((*pointer).string_length).write(length as u32);
        std::ptr::addr_of_mut!((*pointer).string_offset).write(32);
        std::ptr::addr_of_mut!((*pointer).composition_length).write(composition);
        std::ptr::addr_of_mut!((*pointer).composition_offset).write(offset);
        std::ptr::addr_of_mut!((*pointer).target_length).write(composition);
        std::ptr::addr_of_mut!((*pointer).target_offset).write(offset);
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_ime_reconvert(
    owner: *mut c_void,
    native: Native,
    feed: bool,
    output: *mut Record,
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
    let current = if feed { apply!(24) } else { apply!(0) };
    let end = if feed { current } else { apply!(1) };
    let line = apply!(2, current);
    if !feed && line != apply!(3, end) {
        return 0;
    }
    let start_line = apply!(4, line);
    let end_line = apply!(5, line);
    if !feed && (start_line == end_line || end > end_line) {
        return 0;
    }
    if feed {
        apply!(25, start_line, end_line);
    } else {
        apply!(6);
        apply!(7, start_line, end_line);
    }
    let length = apply!(8) as usize;
    let bytes = (length as i32).wrapping_mul(2);
    let size = bytes.wrapping_add(34);
    if output.is_null() {
        return size as isize;
    }
    apply!(9, bytes as isize);
    if feed {
        if apply!(13) == 0 {
            return 0;
        }
        let mut composition = 0u32;
        let mut comp_start = current;
        if apply!(26) != 0 {
            composition = apply!(27) as u32;
            let caret = apply!(28) as i32;
            comp_start = apply!(29, current, caret.wrapping_neg() as isize);
        }
        let offset = (apply!(30, start_line, comp_start) as u32).wrapping_mul(2);
        unsafe { record(output, length, composition, offset) };
    } else {
        let comp_length = apply!(10, current, end) as u32;
        let prefix = apply!(11, start_line, current) as u32;
        unsafe { record(output, length, comp_length, prefix.wrapping_mul(2)) };
        if apply!(13) == 0 || apply!(14, size as isize) == 0 {
            return 0;
        }
        let target_start = (unsafe { (*output).target_offset } / 2) as isize;
        let target_length = unsafe { (*output).target_length } as isize;
        let before = apply!(15, target_start);
        let selected = apply!(16, target_start, target_length) as i32;
        let prefix = apply!(17);
        let adjust = before.wrapping_sub(prefix) as i32;
        let mut index = 0;
        while index < apply!(18) {
            let base = apply!(19, index);
            let start = base.wrapping_add(adjust as isize);
            if apply!(20) != 0 {
                apply!(21, index, start);
            } else {
                let end = apply!(22, base);
                let overflow = start.wrapping_add(selected as isize).wrapping_sub(end);
                let delete = if overflow > 0 {
                    (selected as isize).wrapping_sub(overflow)
                } else {
                    selected as isize
                };
                apply!(23, start, delete);
            }
            index += 1;
        }
    }
    size as isize
}
