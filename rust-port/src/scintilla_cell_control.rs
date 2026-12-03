//! Remaining CellBuffer range, index, allocation and metadata sequencing.
use std::{cell::Cell, ffi::c_void};
#[repr(C)]
struct View {
    left: *const u8,
    left_length: usize,
    right: *const u8,
    right_length: usize,
    unicode: bool,
}
#[repr(C)]
struct LineEnd {
    position: isize,
    patch: bool,
}
type Native = unsafe extern "C" fn(*mut c_void, i32, isize, isize, *mut isize, *mut View) -> bool;
type ReplayFn = unsafe extern "C" fn(*mut c_void, *const LineEnd, usize) -> bool;
unsafe extern "C" {
    fn notex_cell_rebuild_line_ends(
        left: *const u8,
        left_length: usize,
        right: *const u8,
        right_length: usize,
        unicode: bool,
        owner: *mut c_void,
        replay: ReplayFn,
    );
}
#[repr(C)]
struct Result {
    value: isize,
    status: i32,
    reserved: i32,
}
unsafe fn call(
    owner: *mut c_void,
    native: Native,
    op: i32,
    a: isize,
    b: isize,
    view: *mut View,
) -> Option<isize> {
    let mut value = 0;
    unsafe { native(owner, op, a, b, &mut value, view) }.then_some(value)
}
struct Replay {
    owner: *mut c_void,
    native: Native,
    line: Cell<isize>,
}
unsafe extern "C" fn replay(opaque: *mut c_void, events: *const LineEnd, count: usize) -> bool {
    let state = unsafe { &*opaque.cast::<Replay>() };
    for index in 0..count {
        let event = unsafe { &*events.add(index) };
        let line = state.line.get();
        let result = unsafe {
            call(
                state.owner,
                state.native,
                if event.patch { 31 } else { 32 },
                if event.patch { line - 1 } else { line },
                event.position,
                std::ptr::null_mut(),
            )
        };
        if result.is_none() {
            return false;
        }
        if !event.patch {
            state.line.set(line + 1);
        }
    }
    true
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_cell_control(
    owner: *mut c_void,
    native: Native,
    operation: i32,
    argument: isize,
) -> Result {
    let mut result = Result {
        value: 0,
        status: 0,
        reserved: 0,
    };
    macro_rules! apply {
        ($op:expr,$a:expr,$b:expr) => {
            match unsafe { call(owner, native, $op, $a, $b, std::ptr::null_mut()) } {
                Some(value) => value,
                None => return result,
            }
        };
        ($op:expr) => {
            apply!($op, 0, 0)
        };
    }
    match operation {
        0 => {
            if apply!(0) != argument {
                let indexes = apply!(1);
                apply!(2, argument, 0);
                apply!(3);
                apply!(4, indexes, 0);
            }
        }
        1 => {
            if apply!(5) != 0 {
                let lines = apply!(6);
                if apply!(7, argument, lines) != 0 {
                    let lines = apply!(6);
                    apply!(8, 0, lines - 1);
                }
            }
        }
        2 => {
            apply!(9);
            if apply!(10) != 0 {
                apply!(11);
            }
        }
        3 => {
            if apply!(14) == 0 && argument > i32::MAX as isize {
                result.status = 1;
                return result;
            }
            apply!(15, argument, 0);
            if apply!(16) != 0 {
                apply!(17, argument, 0);
            }
        }
        4 => {
            if argument >= 0 {
                let lines = apply!(6);
                result.value = if argument >= lines {
                    apply!(12)
                } else {
                    apply!(13, argument, 0)
                };
            }
        }
        5 => {
            if apply!(10) != 0 {
                result.value = apply!(18, argument, 0);
            }
        }
        6 => {
            result.value = if apply!(10) != 0 {
                apply!(19, argument, 0)
            } else {
                apply!(12)
            };
        }
        7 => {
            if apply!(10) != 0 {
                result.value = apply!(20, argument, 0);
            }
        }
        8 => {
            result.value = if apply!(10) != 0 {
                apply!(21, argument, 0)
            } else {
                apply!(12).wrapping_add(1)
            };
        }
        9 => {
            apply!(23, argument, 0);
            apply!(22);
            result.value = apply!(24);
        }
        10 => {
            let lines = apply!(6);
            apply!(27);
            apply!(28, lines, 0);
            let length = apply!(12);
            apply!(29, 0, length);
            if length == 0 {
                return result;
            }
            let mut view = View {
                left: std::ptr::null(),
                left_length: 0,
                right: std::ptr::null(),
                right_length: 0,
                unicode: false,
            };
            if unsafe { call(owner, native, 30, 0, 0, &mut view) }.is_none() {
                return result;
            }
            let state = Replay {
                owner,
                native,
                line: Cell::new(1),
            };
            unsafe {
                notex_cell_rebuild_line_ends(
                    view.left,
                    view.left_length,
                    view.right,
                    view.right_length,
                    view.unicode,
                    (&state as *const Replay).cast_mut().cast(),
                    replay,
                )
            };
        }
        _ => {}
    }
    result
}
#[unsafe(no_mangle)]
extern "C" fn notex_cell_range_request(
    position: isize,
    length: isize,
    total: isize,
    styles: bool,
    has_styles: bool,
) -> i32 {
    if position < 0 || length < 0 || (!styles && length == 0) {
        return -1;
    }
    if styles && !has_styles {
        return 1;
    }
    if position.checked_add(length).is_none_or(|end| end > total) {
        return -2;
    }
    0
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_cell_zero_style_range(output: *mut u8, length: usize) {
    if length > 0 {
        unsafe { std::ptr::write_bytes(output, 0, length) };
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_cell_view_length(total: usize, gap: usize) -> usize {
    if gap == 0 { total } else { gap }
}
