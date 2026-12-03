//! SparseVector partition/value sequencing; typed element ownership stays native.
use std::ffi::c_void;
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, isize, *mut isize) -> bool;
unsafe fn call(owner: *mut c_void, native: Native, op: i32, a: isize, b: isize) -> Option<isize> {
    let mut value = 0;
    unsafe { native(owner, op, a, b, &mut value) }.then_some(value)
}
unsafe fn run(
    owner: *mut c_void,
    native: Native,
    kind: i32,
    position: isize,
    length: isize,
) -> Option<isize> {
    let op = |operation, a, b| unsafe { call(owner, native, operation, a, b) };
    let check = || -> Option<()> {
        if op(14, 0, 0)? != 0 {
            op(12, 0, 0)?;
            if op(1, 0, 0)? != op(11, 0, 0)?.wrapping_sub(1) {
                op(13, 0, 0)?;
            }
        }
        Some(())
    };
    match kind {
        0 => Some(if position < op(0, 0, 0)? {
            op(2, position, 0)?
        } else {
            op(1, 0, 0)?
        }),
        1 => {
            let part = op(15, position, 0)?;
            Some(if op(3, part, 0)? == position {
                part
            } else {
                -1
            })
        }
        2 => op(15, position, 0),
        3 => {
            if position > 0 && position < op(1, 0, 0)? {
                op(6, position, 0)?;
                op(7, position, 0)?;
            }
            check()?;
            Some(0)
        }
        4 => {
            let part = op(15, position, 0)?;
            let start = op(3, part, 0)?;
            if op(20, 0, 0)? != 0 {
                if position == 0 || position == op(0, 0, 0)? {
                    op(5, part, 0)?;
                } else if position == start {
                    op(5, part, 0)?;
                    op(6, part, 0)?;
                    op(7, part, 0)?;
                }
            } else if position == start {
                op(5, part, 0)?;
                op(21, part, 0)?;
            } else {
                op(8, part.wrapping_add(1), position)?;
                op(22, part.wrapping_add(1), 0)?;
            }
            Some(0)
        }
        5 => {
            let part = op(2, position, 0)?;
            let start = op(3, part, 0)?;
            if start == position {
                let occupied = op(4, part, 0)? != 0;
                if part == 0 {
                    if occupied {
                        op(8, 1, 0)?;
                        op(9, 0, 1)?;
                    }
                    op(10, part, length)?;
                } else {
                    op(10, part.wrapping_sub(isize::from(occupied)), length)?;
                }
            } else {
                op(10, part, length)?;
            }
            Some(0)
        }
        6 => {
            let mut part = op(2, position, 0)?;
            let start = op(3, part, 0)?;
            if start == position {
                if part == 0 {
                    op(5, 0, 0)?;
                    if op(3, 1, 0)? == 1 && op(1, 0, 0)? > 1 {
                        op(6, part.wrapping_add(1), 0)?;
                        op(7, part, 0)?;
                    }
                } else if part == op(1, 0, 0)? {
                    op(5, part, 0)?;
                    op(13, 1, 0)?;
                } else {
                    op(5, part, 0)?;
                    op(6, part, 0)?;
                    op(7, part, 0)?;
                    part = part.wrapping_sub(1);
                }
            }
            op(10, part, -1)?;
            check()?;
            Some(0)
        }
        7 => {
            op(17, 0, 0)?;
            op(18, 0, 0)?;
            op(9, 0, 2)?;
            Some(0)
        }
        8 => {
            if position > op(0, 0, 0)? || length == 0 {
                return Some(0);
            }
            let end = position.wrapping_add(length);
            op(24, end, 0)?;
            if position == 0 {
                while op(1, 0, 0)? > 1 && op(3, 1, 0)? <= length {
                    op(6, 1, 0)?;
                    op(7, 0, 0)?;
                }
                op(10, 0, length.wrapping_neg())?;
                if op(0, 0, 0)? == 0 {
                    op(5, 0, 0)?;
                }
            } else {
                let part = op(2, position, 0)?;
                let at_start = position == op(3, part, 0)?;
                let deleting = part.wrapping_add(isize::from(!at_start));
                op(24, deleting, 1)?;
                loop {
                    let at = op(3, deleting, 0)?;
                    op(24, at, 2)?;
                    if at >= end {
                        break;
                    }
                    op(24, deleting, 3)?;
                    op(6, deleting, 0)?;
                    op(7, deleting, 0)?;
                }
                op(
                    10,
                    part.wrapping_sub(isize::from(at_start)),
                    length.wrapping_neg(),
                )?;
            }
            check()?;
            Some(0)
        }
        9 => {
            let part = op(15, position, 0)?;
            Some(if part < op(1, 0, 0)? {
                op(3, part.wrapping_add(1), 0)?
            } else {
                op(0, 0, 0)?.wrapping_add(1)
            })
        }
        10 => Some(if position < 0 {
            0
        } else {
            op(2, position, 0)?.wrapping_add(1)
        }),
        11 => {
            check()?;
            Some(0)
        }
        _ => Some(0),
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_sparse_vector(
    owner: *mut c_void,
    native: Native,
    kind: i32,
    position: isize,
    length: isize,
) -> isize {
    unsafe { run(owner, native, kind, position, length) }.unwrap_or(0)
}
