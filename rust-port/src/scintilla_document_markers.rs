//! Change-history marker aggregation and marker/fold/indicator notifications.
use std::ffi::c_void;
#[repr(C)]
struct Reply {
    value: isize,
    position: isize,
    length: isize,
}
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, isize, *mut Reply) -> bool;
unsafe fn call(owner: *mut c_void, native: Native, op: i32, a: isize, b: isize) -> Option<Reply> {
    let mut r = Reply {
        value: 0,
        position: 0,
        length: 0,
    };
    unsafe { native(owner, op, a, b, &mut r) }.then_some(r)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_mark_value(
    owner: *mut c_void,
    native: Native,
    line: isize,
    history: bool,
    shift: u32,
) -> i32 {
    macro_rules! apply {
        ($op:expr,$a:expr) => {
            match unsafe { call(owner, native, $op, $a, 0) } {
                Some(v) => v.value,
                None => return 0,
            }
        };
        ($op:expr) => {
            apply!($op, 0)
        };
    }
    let mut marks = 0i32;
    if history && line < apply!(1) {
        let mut editions = 0i32;
        let start = apply!(2, line);
        let next = apply!(2, line.wrapping_add(1));
        let mut pos = start;
        while pos < next {
            let edition = apply!(4, pos);
            if edition != 0 {
                editions |= 1i32.wrapping_shl(edition.wrapping_sub(1) as u32);
            }
            pos = apply!(5, pos);
        }
        let end = apply!(3, line);
        pos = start;
        while pos <= end {
            editions |= apply!(6, pos) as i32;
            pos = apply!(7, pos);
        }
        marks = editions.wrapping_shl(shift);
    }
    marks | apply!(8, line) as i32
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_marker_change(
    owner: *mut c_void,
    native: Native,
    kind: i32,
    line: isize,
    value: i32,
) -> i32 {
    macro_rules! apply {
        ($op:expr,$a:expr,$b:expr) => {
            match unsafe { call(owner, native, $op, $a, $b) } {
                Some(v) => v,
                None => return -1,
            }
        };
        ($op:expr) => {
            apply!($op, 0, 0)
        };
    }
    match kind {
        0 | 1 => {
            if line < 0 || line >= apply!(1).value {
                return -1;
            }
            if kind == 0 {
                let previous = apply!(9, line, value as isize).value;
                apply!(10, line, 0);
                return previous as i32;
            }
            let mut mask = value as u32;
            let mut bit = 0;
            while mask != 0 {
                if mask & 1 != 0 {
                    apply!(9, line, bit);
                }
                bit += 1;
                mask >>= 1;
            }
            apply!(10, line, 0);
        }
        2 => {
            apply!(11, line, value as isize);
            apply!(10, line, 0);
        }
        3 => {
            apply!(12, value as isize, 0);
            apply!(13);
        }
        4 => {
            let mut changed = false;
            let mut row = 0;
            while row < apply!(1).value {
                changed |= apply!(11, row, value as isize).value != 0;
                row += 1;
            }
            if changed {
                apply!(13);
            }
        }
        5 => {
            let previous = apply!(14, line, value as isize).value;
            if previous != value as isize {
                apply!(15, value as isize, previous);
            }
            return previous as i32;
        }
        6 => {
            let result = apply!(16);
            if result.value != 0 {
                apply!(17, result.position, result.length);
            }
        }
        _ => {}
    }
    0
}
