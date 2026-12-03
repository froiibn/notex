//! Editor line drawing phase and clipping orchestration.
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
    visible: isize,
    x: i32,
    subline: i32,
    phase: u32,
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
unsafe fn draw(c: *mut c_void, f: Call, op: u32, x: i32, phase: u32) -> Result<(), ()> {
    unsafe {
        invoke(
            c,
            f,
            op,
            phase as usize,
            Value {
                integer: x as isize,
                ..Value::default()
            },
        )
    }?;
    Ok(())
}
unsafe fn run(c: *mut c_void, f: Call, r: Request) -> Result<(), ()> {
    let mut phase = r.phase;
    if r.subline as isize >= unsafe { get(c, f, 0, 0) }?.integer {
        unsafe { draw(c, f, 1, r.x, phase) }?;
        return Ok(());
    }
    let clip = unsafe { get(c, f, 2, 0) }?.integer == 0 && unsafe { get(c, f, 3, 0) }?.integer == 0;
    if clip {
        unsafe { get(c, f, 4, 0) }?;
    }
    let mark = unsafe { get(c, f, 5, 0) }?.integer;
    unsafe {
        invoke(
            c,
            f,
            6,
            0,
            Value {
                integer: mark,
                ..Value::default()
            },
        )
    }?;
    unsafe { get(c, f, 7, 0) }?;
    unsafe { get(c, f, 8, 0) }?;
    unsafe { get(c, f, 8, 1) }?;
    unsafe { get(c, f, 9, 0) }?;
    if unsafe { get(c, f, 10, 0) }?.real != 0.0 && r.subline > 0 && phase & 1 != 0 {
        unsafe { draw(c, f, 11, r.x, 0) }?;
    }
    let x = r.x.wrapping_add(if r.subline > 0 {
        unsafe { get(c, f, 10, 0) }?.real as i32
    } else {
        0
    });
    if unsafe { get(c, f, 12, 0) }?.integer != 0 {
        if phase & 1 != 0 {
            unsafe { draw(c, f, 13, x, 0) }?;
            unsafe { draw(c, f, 14, x, 1) }?;
            unsafe { draw(c, f, 15, x, 1) }?;
            phase &= !1;
            unsafe { draw(c, f, 16, x, 0) }?;
            if unsafe { get(c, f, 17, 0) }?.integer != 0 {
                unsafe { draw(c, f, 18, x, 0) }?;
            }
        }
        if phase & 2 != 0 {
            unsafe { draw(c, f, 19, x, 1) }?;
            unsafe { draw(c, f, 20, x, 0) }?;
            unsafe { draw(c, f, 21, x, 0) }?;
        }
    }
    if phase & 4 != 0 {
        if unsafe { get(c, f, 22, 0) }?.integer != 0 {
            unsafe { draw(c, f, 23, x, 1) }?;
        }
        unsafe { draw(c, f, 24, x, 1) }?;
        unsafe { draw(c, f, 25, x, 0) }?;
    }
    if phase & 8 != 0 {
        unsafe { draw(c, f, 26, x, 0) }?;
    }
    if phase & 16 != 0 {
        unsafe { draw(c, f, 19, x, 0) }?;
    }
    unsafe { draw(c, f, 14, x, phase) }?;
    unsafe { draw(c, f, 15, x, phase) }?;
    if unsafe { get(c, f, 12, 0) }?.integer == 0 {
        unsafe { draw(c, f, 16, x, 0) }?;
        if unsafe { get(c, f, 17, 0) }?.integer != 0 {
            unsafe { draw(c, f, 18, x, 0) }?;
        }
        unsafe { draw(c, f, 20, x, 0) }?;
        unsafe { draw(c, f, 21, x, 0) }?;
    }
    if unsafe { get(c, f, 22, 0) }?.integer != 0 && phase & 32 != 0 {
        unsafe { draw(c, f, 23, x, 2) }?;
    }
    if phase & 64 != 0 {
        unsafe { draw(c, f, 24, x, 2) }?;
    }
    if clip {
        unsafe { get(c, f, 27, 0) }?;
    }
    Ok(())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_line(
    c: *mut c_void,
    f: Call,
    request: *const Request,
) -> bool {
    unsafe { run(c, f, *request) }.is_ok()
}
