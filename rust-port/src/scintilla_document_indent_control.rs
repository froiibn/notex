//! Indentation mutation grouping and multi-line sequencing.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, isize, *mut isize) -> bool;
unsafe fn call(owner: *mut c_void, native: Native, op: i32, a: isize, b: isize) -> Option<isize> {
    let mut value = 0;
    unsafe { native(owner, op, a, b, &mut value) }.then_some(value)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_set_indentation(
    owner: *mut c_void,
    native: Native,
    line: isize,
    indent: isize,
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
    }
    let previous = apply!(0, line);
    let indent = indent.max(0);
    if indent != previous {
        apply!(1, indent);
        let start = apply!(2, line);
        let end = apply!(3, line);
        apply!(4, 0);
        apply!(5, start, end.wrapping_sub(start));
        let inserted = apply!(6, start);
        return start.wrapping_add(inserted);
    }
    apply!(3, line)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_indent_lines(
    owner: *mut c_void,
    native: Native,
    forwards: bool,
    mut line: isize,
    top: isize,
) {
    macro_rules! apply {
        ($op:expr,$a:expr,$b:expr) => {
            match unsafe { call(owner, native, $op, $a, $b) } {
                Some(v) => v,
                None => return,
            }
        };
        ($op:expr,$a:expr) => {
            apply!($op, $a, 0)
        };
    }
    while line >= top {
        let previous = apply!(0, line);
        if forwards {
            if apply!(2, line) < apply!(8, line) {
                let width = apply!(7, 0);
                apply!(9, line, previous.wrapping_add(width));
            }
        } else {
            let width = apply!(7, 0);
            apply!(9, line, previous.wrapping_sub(width));
        }
        line = line.wrapping_sub(1);
    }
}
