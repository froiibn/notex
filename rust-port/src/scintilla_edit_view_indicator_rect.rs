//! Bidirectional indicator rectangles and first-character extent painting policy.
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
    start: isize,
    end: isize,
    second: isize,
    x: i32,
    subline: i32,
    indicator: i32,
    state: i32,
    value: i32,
    minimum: i32,
    flags: u32,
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
unsafe fn x(c: *mut c_void, f: Call, position: isize) -> Result<f64, ()> {
    Ok(unsafe {
        invoke(
            c,
            f,
            2,
            0,
            Value {
                integer: position,
                ..Value::default()
            },
        )
    }?
    .real)
}
unsafe fn run(c: *mut c_void, f: Call, r: Request) -> Result<(), ()> {
    let first = unsafe { get(c, f, 0, 0) }?.integer;
    let start = unsafe {
        invoke(
            c,
            f,
            1,
            0,
            Value {
                integer: first,
                ..Value::default()
            },
        )
    }?
    .real;
    let offset = r.x as f64 - start;
    let left = unsafe { x(c, f, r.start) }? + offset;
    let right = unsafe { x(c, f, r.end) }? + offset;
    let top = r.rect.top + unsafe { get(c, f, 3, 0) }?.real;
    let base = r.rect.top + unsafe { get(c, f, 3, 0) }?.real + 3.0;
    let rect = Rect {
        left,
        top,
        right,
        bottom: if base < r.rect.bottom {
            r.rect.bottom
        } else {
            base
        },
    };
    if r.flags & 1 != 0 {
        unsafe { get(c, f, 5, 0) }?;
        let first = unsafe { get(c, f, 6, 0) }?.integer;
        unsafe { get(c, f, 7, 0) }?;
        let count = unsafe {
            invoke(
                c,
                f,
                8,
                0,
                Value {
                    integer: r.start.wrapping_sub(first),
                    length: r.end.wrapping_sub(first) as usize,
                    ..Value::default()
                },
            )
        }?
        .length;
        for index in 0..count {
            let interval = unsafe { get(c, f, 10, index) }?.rect;
            let rect = Rect {
                left: interval.left + r.x as f64,
                right: interval.right + r.x as f64,
                ..rect
            };
            unsafe {
                invoke(
                    c,
                    f,
                    9,
                    0,
                    Value {
                        rect,
                        ..Value::default()
                    },
                )
            }?;
        }
        unsafe { get(c, f, 11, 0) }?;
    } else {
        unsafe {
            invoke(
                c,
                f,
                9,
                0,
                Value {
                    rect,
                    ..Value::default()
                },
            )
        }?;
    }
    let count = unsafe { get(c, f, 12, 0) }?.length;
    for index in 0..count {
        let rect = unsafe { get(c, f, 13, index) }?.rect;
        let bottom =
            r.rect.top + unsafe { get(c, f, 3, 0) }?.real + unsafe { get(c, f, 4, 0) }?.real;
        let right = if r.second >= 0 {
            unsafe { x(c, f, r.second) }? + offset
        } else {
            rect.left
        };
        let first = Rect {
            bottom,
            right,
            ..rect
        };
        unsafe {
            invoke(
                c,
                f,
                14,
                index,
                Value {
                    rect: first,
                    ..Value::default()
                },
            )
        }?;
    }
    Ok(())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_indicator_rect(
    c: *mut c_void,
    f: Call,
    request: *const Request,
) -> bool {
    unsafe { run(c, f, *request) }.is_ok()
}
