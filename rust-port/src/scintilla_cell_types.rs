//! Count-width arithmetic and split-view/changed-range header policies.
use std::ffi::c_char;
#[repr(C)]
struct Pair {
    first: isize,
    second: isize,
}
#[unsafe(no_mangle)]
extern "C" fn notex_cell_width_negate(base: isize, other: isize) -> Pair {
    Pair {
        first: base.wrapping_neg(),
        second: other.wrapping_neg(),
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_cell_width_units(base: isize, other: isize, utf16: bool) -> isize {
    base.wrapping_add(if utf16 { other.wrapping_mul(2) } else { other })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_cell_width_character(base: *mut isize, other: *mut isize, length: i32) {
    if length == 4 {
        unsafe { *other = (*other).wrapping_add(1) };
    } else {
        unsafe { *base = (*base).wrapping_add(1) };
    }
}
#[repr(C)]
#[derive(Clone, Copy)]
struct View {
    left: *const c_char,
    first: usize,
    right: *const c_char,
    length: usize,
}
#[unsafe(no_mangle)]
extern "C" fn notex_cell_view_equal(a: View, b: View) -> bool {
    a.left == b.left && a.first == b.first && a.right == b.right && a.length == b.length
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_cell_view_at(view: View, position: usize) -> c_char {
    if position < view.first {
        unsafe { *view.left.add(position) }
    } else if position < view.length {
        unsafe { *view.right.wrapping_add(position) }
    } else {
        0
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_cell_changed_empty(start: isize) -> bool {
    start < 0
}
#[unsafe(no_mangle)]
extern "C" fn notex_cell_changed_merge(
    start: isize,
    end: isize,
    next_start: isize,
    next_end: isize,
) -> Pair {
    if next_start >= 0 {
        if start < 0 {
            Pair {
                first: next_start,
                second: next_end,
            }
        } else {
            Pair {
                first: start,
                second: next_end,
            }
        }
    } else {
        Pair {
            first: start,
            second: end,
        }
    }
}
