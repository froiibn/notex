//! Complete fold/hidden boundary painting policy, preserving conditional lookup order.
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
    subline: i32,
    pad: u32,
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
unsafe fn paint(c: *mut c_void, f: Call, rect: Rect, colour: isize) -> Result<(), ()> {
    unsafe {
        invoke(
            c,
            f,
            6,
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
fn min(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
}
fn max(a: f64, b: f64) -> f64 {
    if a < b { b } else { a }
}
unsafe fn run(c: *mut c_void, f: Call, r: Request) -> Result<(), ()> {
    let last = r.subline as isize == unsafe { get(c, f, 0, 0) }?.integer - 1;
    let expanded = unsafe { get(c, f, 1, 0) }?.integer != 0;
    let level = unsafe { get(c, f, 2, 0) }?.integer as i32;
    let next = unsafe { get(c, f, 2, 1) }?.integer as i32;
    if level & 0x2000 != 0 && (level & 0xfff) < (next & 0xfff) {
        let colour = unsafe { get(c, f, 3, 0) }?.integer;
        if r.subline == 0
            && unsafe { get(c, f, 4, 0) }?.integer & (if expanded { 2 } else { 4 }) != 0
        {
            let rect = Rect {
                bottom: min(r.rect.top + 1.0, r.rect.bottom),
                ..r.rect
            };
            unsafe { paint(c, f, rect, colour) }?;
        }
        if last && unsafe { get(c, f, 4, 0) }?.integer & (if expanded { 8 } else { 16 }) != 0 {
            let rect = Rect {
                top: max(r.rect.top, r.rect.bottom - 1.0),
                ..r.rect
            };
            unsafe { paint(c, f, rect, colour) }?;
            if !expanded {
                return Ok(());
            }
        }
    }
    if last && unsafe { get(c, f, 5, 0) }?.integer != 0 && unsafe { get(c, f, 5, 1) }?.integer == 0
    {
        let colour = unsafe { get(c, f, 7, 0) }?;
        if colour.length != 0 {
            let rect = Rect {
                top: max(r.rect.top, r.rect.bottom - 1.0),
                ..r.rect
            };
            unsafe { paint(c, f, rect, colour.integer) }?;
        }
    }
    Ok(())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_fold_lines(
    c: *mut c_void,
    f: Call,
    request: *const Request,
) -> bool {
    unsafe { run(c, f, *request) }.is_ok()
}
