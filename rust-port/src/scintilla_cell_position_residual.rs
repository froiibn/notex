// Remaining cell line-end read scheduling and wrapped-line point coordinates.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.
use std::ffi::c_void;

type CellRead = unsafe extern "C" fn(*const c_void, u32, isize) -> isize;
type WidthRead = unsafe extern "C" fn(*const c_void, i32, i32) -> f64;

#[repr(C)]
pub struct Point { x: f64, y: f64 }

#[inline]
fn separator(a: u8, b: u8, c: u8) -> bool { a == 0xe2 && b == 0x80 && matches!(c, 0xa8 | 0xa9) }
#[inline]
fn nel(a: u8, b: u8) -> bool { a == 0xc2 && b == 0x85 }

#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_cell_position_residual(context: *const c_void, read: CellRead,
    method: u32, position: isize) -> isize {
    let read = |operation, index| unsafe { read(context, operation, index) };
    if method == 1 {
        let a = read(6, position.wrapping_sub(2)) as u8;
        let b = read(6, position.wrapping_sub(1)) as u8;
        let c = read(6, position) as u8;
        let d = read(6, position.wrapping_add(1)) as u8;
        return isize::from(separator(a, b, c) || separator(b, c, d) || nel(b, c));
    }
    if position < 0 { return -1; }
    if position >= read(0, 0).wrapping_sub(1) { return read(1, 0); }
    let mut end = read(2, position.wrapping_add(1));
    if read(3, 0) == 1 {
        let a = read(4, end.wrapping_sub(3)) as u8;
        let b = read(4, end.wrapping_sub(2)) as u8;
        let c = read(4, end.wrapping_sub(1)) as u8;
        if separator(a, b, c) { return end.wrapping_sub(3); }
        if nel(b, c) { return end.wrapping_sub(2); }
    }
    end = end.wrapping_sub(1);
    if end > read(2, position) && read(5, end.wrapping_sub(1)) as u8 == b'\r' {
        end = end.wrapping_sub(1);
    }
    end
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_cell_position_point(context: *const c_void, width: WidthRead,
    starts: *const i32, lines: i32, before_eol: i32, total: i32, position: i32,
    line_height: i32, point_end: i32, indent: f64) -> Point {
    let mut result = Point { x: 0.0, y: 0.0 };
    for row in 0..lines {
        let anchor = if row == 0 { 0 } else if starts.is_null() { total } else { unsafe { *starts.add(row as usize) } };
        let end = if row >= lines - 1 || starts.is_null() { before_eol } else { unsafe { *starts.add((row + 1) as usize) } };
        if position < anchor { break; }
        result.y = row.wrapping_mul(line_height) as f64;
        if position <= end {
            result.x = unsafe { width(context, position, anchor) };
            if anchor != 0 { result.x += indent; }
            if point_end & 2 != 0 { break; }
        } else if point_end & 1 != 0 && row == lines - 1 {
            result.x = unsafe { width(context, total, anchor) };
            if anchor != 0 { result.x += indent; }
        }
    }
    result
}
