//! Combining-character block-caret extent and inverted text painting policy.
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
    offset: isize,
    position: isize,
    x: i32,
    subline: i32,
    colour: u32,
    pad: u32,
    rect: Rect,
}
type Call = unsafe extern "C" fn(*mut c_void, u32, usize, *mut Value) -> bool;
unsafe fn invoke(c: *mut c_void, f: Call, op: u32, mut v: Value) -> Result<Value, ()> {
    if unsafe { f(c, op, 0, &mut v) } {
        Ok(v)
    } else {
        Err(())
    }
}
unsafe fn get(c: *mut c_void, f: Call, op: u32) -> Result<Value, ()> {
    unsafe { invoke(c, f, op, Value::default()) }
}
unsafe fn move_position(
    c: *mut c_void,
    f: Call,
    position: isize,
    forward: bool,
) -> Result<isize, ()> {
    Ok(unsafe {
        invoke(
            c,
            f,
            1,
            Value {
                integer: position,
                length: forward as usize,
                ..Value::default()
            },
        )
    }?
    .integer)
}
unsafe fn width(c: *mut c_void, f: Call, end: isize, start: isize) -> Result<f64, ()> {
    Ok(unsafe {
        invoke(
            c,
            f,
            2,
            Value {
                integer: end,
                length: start as usize,
                ..Value::default()
            },
        )
    }?
    .real)
}
unsafe fn run(c: *mut c_void, f: Call, r: Request) -> Result<(), ()> {
    let start = unsafe {
        invoke(
            c,
            f,
            0,
            Value {
                integer: r.subline as isize,
                ..Value::default()
            },
        )
    }?
    .integer;
    let mut before = r.position;
    let mut after = unsafe { move_position(c, f, r.position.wrapping_add(1), true) }?;
    let mut count = after.wrapping_sub(r.position);
    let mut first = r.offset;
    let mut last = r.offset.wrapping_add(count);
    while before > 0 && last.wrapping_sub(count) >= start {
        if unsafe { width(c, f, last, last.wrapping_sub(count)) }? > 0.0 {
            break;
        }
        before = unsafe { move_position(c, f, before.wrapping_sub(1), false) }?;
        count = after.wrapping_sub(before);
        first = r.offset.wrapping_sub(r.position.wrapping_sub(before));
    }
    first = first.max(0);
    count = last.wrapping_sub(first);
    while last
        < unsafe {
            invoke(
                c,
                f,
                0,
                Value {
                    integer: (r.subline as isize).wrapping_add(1),
                    ..Value::default()
                },
            )
        }?
        .integer
        && last <= unsafe { get(c, f, 3) }?.integer
    {
        before = after;
        after = unsafe { move_position(c, f, after.wrapping_add(1), true) }?;
        last = r.offset.wrapping_add(after.wrapping_sub(r.position));
        if unsafe { width(c, f, last, last.wrapping_sub(after.wrapping_sub(before))) }? > 0.0 {
            break;
        }
        count = last.wrapping_sub(first);
    }
    let left = unsafe { width(c, f, first, start) }? + r.x as f64;
    let right = unsafe { width(c, f, first.wrapping_add(count), start) }? + r.x as f64;
    let mut rect = Rect {
        left,
        right,
        ..r.rect
    };
    if unsafe { get(c, f, 4) }?.real != 0.0 && start != 0 {
        let indent = unsafe { get(c, f, 4) }?.real;
        rect.left += indent;
        rect.right += indent;
    }
    unsafe {
        invoke(
            c,
            f,
            5,
            Value {
                integer: first,
                length: count as usize,
                ..Value::default()
            },
        )
    }?;
    unsafe {
        invoke(
            c,
            f,
            6,
            Value {
                integer: r.colour as isize,
                rect,
                ..Value::default()
            },
        )
    }?;
    Ok(())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_block_caret(
    c: *mut c_void,
    f: Call,
    request: *const Request,
) -> bool {
    unsafe { run(c, f, *request) }.is_ok()
}
