//! Translucent selection clipping, virtual space and bidirectional interval drawing.
use std::ffi::c_void;
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rect {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Value {
    integer: isize,
    real: f64,
    rect: Rect,
    data: *mut c_void,
    length: usize,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Request {
    line: isize,
    first: isize,
    last: isize,
    x: i32,
    subline: i32,
    minimum: i32,
    layer: i32,
    rect: Rect,
}
type Call = unsafe extern "C" fn(*mut c_void, u32, usize, *mut Value) -> bool;
unsafe fn invoke(
    c: *mut c_void,
    f: Call,
    op: u32,
    index: usize,
    mut v: Value,
) -> Result<Value, ()> {
    if unsafe { f(c, op, index, &mut v) } {
        Ok(v)
    } else {
        Err(())
    }
}
unsafe fn get(c: *mut c_void, f: Call, op: u32, index: usize) -> Result<Value, ()> {
    unsafe { invoke(c, f, op, index, Value::default()) }
}
unsafe fn int(c: *mut c_void, f: Call, op: u32, index: usize) -> Result<isize, ()> {
    Ok(unsafe { get(c, f, op, index) }?.integer)
}
unsafe fn fill(c: *mut c_void, f: Call, rect: Rect, colour: isize) -> Result<(), ()> {
    unsafe {
        invoke(
            c,
            f,
            20,
            0,
            Value {
                integer: colour,
                rect,
                ..Value::default()
            },
        )
    }?;
    Ok(())
}
unsafe fn run(c: *mut c_void, f: Call, r: Request) -> Result<(), ()> {
    if unsafe { int(c, f, 0, 0) }? != r.layer as isize {
        return Ok(());
    }
    unsafe { get(c, f, 1, 0) }?;
    let first = unsafe { get(c, f, 2, 0) }?.real;
    let offset = r.x as f64 - first;
    let spaces = if r.subline as isize == unsafe { int(c, f, 3, 0) }? - 1 {
        unsafe { int(c, f, 4, 0) }?
    } else {
        0
    };
    unsafe {
        invoke(
            c,
            f,
            5,
            0,
            Value {
                integer: spaces,
                ..Value::default()
            },
        )
    }?;
    let mut range = 0usize;
    while range < unsafe { get(c, f, 6, 0) }?.length {
        if unsafe { int(c, f, 7, range) }? != 0 {
            unsafe { get(c, f, 8, 0) }?;
            let kind = unsafe { int(c, f, 9, range) }?;
            let back = unsafe {
                invoke(
                    c,
                    f,
                    10,
                    0,
                    Value {
                        integer: kind,
                        ..Value::default()
                    },
                )
            }?
            .integer;
            let width = unsafe { get(c, f, 11, 0) }?.real;
            let virtuals = unsafe { get(c, f, 12, 0) }?;
            let virtual_left = virtuals.integer as f64 * width;
            let virtual_right = virtuals.length as isize as f64 * width;
            if unsafe { int(c, f, 13, 0) }? != 0 {
                if unsafe { int(c, f, 14, 0) }? != 0 {
                    let count = unsafe { get(c, f, 15, 0) }?.length;
                    for index in 0..count {
                        let interval = unsafe { get(c, f, 16, index) }?.rect;
                        let rect = Rect {
                            left: interval.left + r.x as f64,
                            right: interval.right + r.x as f64,
                            ..r.rect
                        };
                        unsafe { fill(c, f, rect, back) }?;
                    }
                    unsafe { get(c, f, 17, 0) }?;
                }
                if unsafe { int(c, f, 18, 0) }? != 0 {
                    let end = unsafe { get(c, f, 19, 0) }?.real + offset;
                    let rect = Rect {
                        left: virtual_left + end,
                        right: virtual_right + end,
                        ..r.rect
                    };
                    unsafe { fill(c, f, rect, back) }?;
                }
                unsafe { get(c, f, 21, 0) }?;
            } else {
                let interval = unsafe { get(c, f, 22, 0) }?.rect;
                let mut left = interval.left + offset + virtual_left;
                let right = interval.right + offset + virtual_right;
                if unsafe { get(c, f, 23, 0) }?.real != 0.0
                    && r.first != 0
                    && unsafe { int(c, f, 24, 0) }? == r.first
                    && unsafe { int(c, f, 25, range) }? != 0
                {
                    left -= unsafe { get(c, f, 23, 0) }?.real as i32 as f64;
                }
                let left = if r.rect.left < left {
                    left
                } else {
                    r.rect.left
                };
                let minimum = if right < r.rect.right {
                    right
                } else {
                    r.rect.right
                };
                let right = if minimum >= left { minimum } else { left };
                let rect = Rect {
                    left,
                    right,
                    ..r.rect
                };
                if rect.right > r.rect.left {
                    unsafe { fill(c, f, rect, back) }?;
                }
            }
        }
        range += 1;
    }
    Ok(())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_selection_paint(
    c: *mut c_void,
    f: Call,
    request: *const Request,
) -> bool {
    unsafe { run(c, f, *request) }.is_ok()
}
