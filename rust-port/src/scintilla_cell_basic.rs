//! Basic CellBuffer insertion/deletion decisions and native replay ordering.
//! The existing Rust line planners are reused; C++ retains byte/line storage.
use std::{cell::Cell, ffi::c_void};
type Native =
    unsafe extern "C" fn(*mut c_void, i32, isize, isize, *const isize, usize, *mut isize) -> bool;
type ReplayFn = unsafe extern "C" fn(*mut c_void, i32, *const isize, usize) -> bool;
unsafe extern "C" {
    fn notex_cell_plan_insert_lines(
        input: *const u8,
        length: usize,
        position: isize,
        before: u8,
        previous: u8,
        after: u8,
        second: u8,
        unicode: bool,
        context: *mut c_void,
        replay: ReplayFn,
    );
}
unsafe fn call(
    owner: *mut c_void,
    native: Native,
    operation: i32,
    a: isize,
    b: isize,
    positions: *const isize,
    count: usize,
) -> Option<isize> {
    let mut value = 0;
    unsafe { native(owner, operation, a, b, positions, count, &mut value) }.then_some(value)
}
struct Replay {
    owner: *mut c_void,
    native: Native,
    line: Cell<isize>,
    simple: Cell<bool>,
    failed: Cell<bool>,
    at_start: bool,
}
unsafe extern "C" fn replay(
    opaque: *mut c_void,
    operation: i32,
    positions: *const isize,
    count: usize,
) -> bool {
    let state = unsafe { &*opaque.cast::<Replay>() };
    let line = state.line.get();
    let completed = match operation {
        0 => unsafe {
            call(
                state.owner,
                state.native,
                14,
                line,
                isize::from(state.at_start),
                positions,
                count,
            )
        },
        1 => unsafe {
            call(
                state.owner,
                state.native,
                13,
                line,
                *positions,
                positions,
                usize::from(state.at_start),
            )
        },
        2 => unsafe {
            call(
                state.owner,
                state.native,
                16,
                line - 1,
                *positions,
                positions,
                count,
            )
        },
        3 => unsafe { call(state.owner, state.native, 15, line - 1, 0, positions, count) },
        _ => None,
    };
    if completed.is_none() {
        state.failed.set(true);
        return false;
    }
    match operation {
        0 => state.line.set(line.wrapping_add(count as isize)),
        1 => state.line.set(line + 1),
        2 | 3 => state.simple.set(false),
        _ => {}
    }
    true
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_cell_basic_insert(
    owner: *mut c_void,
    native: Native,
    position: isize,
    input: *const u8,
    length: isize,
) {
    if length == 0 {
        return;
    }
    macro_rules! apply {
        ($op:expr,$a:expr,$b:expr,$count:expr) => {
            match unsafe { call(owner, native, $op, $a, $b, std::ptr::null(), $count) } {
                Some(value) => value,
                None => return,
            }
        };
        ($op:expr,$a:expr,$b:expr) => {
            apply!($op, $a, $b, 0)
        };
        ($op:expr) => {
            apply!($op, 0, 0)
        };
    }
    let after = apply!(0, position, 0) as u8;
    let breaking = apply!(1) != 0 && after & 0xc0 == 0x80 && apply!(2, position, 0) != 0;
    let line_position = apply!(3, position, 0);
    let mut line = line_position + 1;
    let maintaining = apply!(4) != 0;
    let simple = apply!(5) != 0 && maintaining && apply!(6, position, 0) != 0 && apply!(7) != 0;
    apply!(8);
    if apply!(9) != 0 {
        apply!(10);
    }
    let at_start = apply!(11, line - 1, 0) == position;
    apply!(12, line - 1, length);
    let before = apply!(0, position - 2, 0) as u8;
    let previous = apply!(0, position - 1, 0) as u8;
    if previous == b'\r' && after == b'\n' {
        apply!(13, line, position, 0);
        line += 1;
    }
    if breaking {
        apply!(15, line, 0);
    }
    let start = line;
    let unicode = apply!(1) != 0;
    let second = if unicode && !after.is_ascii() {
        apply!(0, position + length + 1, 0) as u8
    } else {
        0
    };
    let state = Replay {
        owner,
        native,
        line: Cell::new(line),
        simple: Cell::new(simple),
        failed: Cell::new(false),
        at_start,
    };
    unsafe {
        notex_cell_plan_insert_lines(
            input,
            length as usize,
            position,
            before,
            previous,
            after,
            second,
            unicode,
            (&state as *const Replay).cast_mut().cast(),
            replay,
        )
    };
    if state.failed.get() {
        return;
    }
    if maintaining {
        if state.simple.get() && state.line.get() == start {
            apply!(17);
            apply!(18, line_position, 0);
        } else {
            apply!(19, line_position, state.line.get() - 1);
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_cell_basic_delete(
    owner: *mut c_void,
    native: Native,
    position: isize,
    length: isize,
) {
    if length == 0 {
        return;
    }
    macro_rules! apply {
        ($op:expr,$a:expr,$b:expr) => {
            match unsafe { call(owner, native, $op, $a, $b, std::ptr::null(), 0) } {
                Some(value) => value,
                None => return,
            }
        };
        ($op:expr) => {
            apply!($op, 0, 0)
        };
    }
    let mut recalculate = -1;
    if position == 0 && length == apply!(26) {
        apply!(20);
    } else {
        let line_position = apply!(3, position, 0);
        let mut line = line_position + 1;
        apply!(12, line - 1, -length);
        let before = apply!(0, position - 1, 0) as u8;
        let next = apply!(0, position, 0) as u8;
        if apply!(5) != 0 && apply!(4) != 0 {
            let end = position + length;
            let last_line = apply!(3, end, 0);
            let simple =
                line_position == last_line && apply!(6, position, 0) != 0 && apply!(6, end, 0) != 0;
            if simple && apply!(22) != 0 {
                apply!(23);
                apply!(18, line_position, 1);
            } else {
                recalculate = line_position;
            }
        }
        let ignore = before == b'\r' && next == b'\n';
        if ignore {
            apply!(16, line, position);
            line += 1;
        }
        if apply!(1) != 0 && next & 0xc0 == 0x80 && apply!(2, position, 0) != 0 {
            apply!(15, line, 0);
        }
        let removed = apply!(21, isize::from(ignore), 0);
        for _ in 0..removed {
            apply!(15, line, 0);
        }
        let after = apply!(0, position + length, 0) as u8;
        if before == b'\r' && after == b'\n' {
            apply!(15, line - 1, 0);
            apply!(16, line - 1, position + 1);
        }
    }
    apply!(24);
    if recalculate >= 0 {
        apply!(19, recalculate, recalculate);
    }
    if apply!(9) != 0 {
        apply!(25);
    }
}
