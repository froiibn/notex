//! End-of-line annotation stadium padding and rendering-phase orchestration.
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
    x: i32,
    subline: i32,
    sub_start: f64,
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
unsafe fn int(c: *mut c_void, f: Call, op: u32) -> Result<isize, ()> {
    Ok(unsafe { get(c, f, op, 0) }?.integer)
}
fn end_padding(end: i32, height: f64) -> f64 {
    match end {
        1 | 0x10 => 1.0,
        2 | 0x20 => height / 2.0,
        _ => height / 3.0,
    }
}
unsafe fn draw(
    c: *mut c_void,
    f: Call,
    op: u32,
    ends: i32,
    rect: Rect,
    back: isize,
    fore: isize,
) -> Result<(), ()> {
    unsafe {
        invoke(
            c,
            f,
            op,
            ends as usize,
            Value {
                integer: back,
                length: fore as usize,
                rect,
                ..Value::default()
            },
        )
    }?;
    Ok(())
}
unsafe fn run(c: *mut c_void, f: Call, r: Request) -> Result<(), ()> {
    if r.subline as isize != unsafe { int(c, f, 0) }? - 1 {
        return Ok(());
    }
    if unsafe { int(c, f, 1) }? == 0 {
        return Ok(());
    }
    unsafe { get(c, f, 2, 0) }?;
    if unsafe { int(c, f, 3) }? == 0 || unsafe { int(c, f, 4) }? == 0 {
        return Ok(());
    }
    unsafe { get(c, f, 5, 0) }?;
    let ends = unsafe { int(c, f, 1) }? as i32 & 255;
    let visible = unsafe { int(c, f, 1) }?;
    let (padding_left, padding_right) = if visible >= 2 {
        if visible == 2 {
            (1.0, 1.0)
        } else {
            (
                end_padding(visible as i32 & 15, r.rect.bottom - r.rect.top),
                end_padding(visible as i32 & 0xf0, r.rect.bottom - r.rect.top),
            )
        }
    } else {
        (0.0, 0.0)
    };
    let width = (unsafe { get(c, f, 6, 0) }?.real + padding_left + padding_right) as i32;
    let space = unsafe { get(c, f, 7, 0) }?.real;
    let virtuals = unsafe { int(c, f, 8) }? as f64 * space;
    let mut left = r.x as f64 + unsafe { get(c, f, 9, 0) }?.real - r.sub_start
        + virtuals
        + unsafe { get(c, f, 10, 0) }?.real;
    if unsafe { int(c, f, 11) }? != 0 {
        left +=
            (unsafe { get(c, f, 12, 0) }?.real as i32) as f64 + unsafe { get(c, f, 10, 0) }?.real;
    }
    let rect = Rect {
        left,
        right: left + width as f64,
        ..r.rect
    };
    let mark = unsafe { int(c, f, 13) }?;
    unsafe {
        invoke(
            c,
            f,
            14,
            0,
            Value {
                integer: mark,
                ..Value::default()
            },
        )
    }?;
    let fore = unsafe { int(c, f, 15) }?;
    let back = unsafe { int(c, f, 16) }?;
    if unsafe { int(c, f, 17) }? != 0 {
        unsafe {
            invoke(
                c,
                f,
                18,
                0,
                Value {
                    real: rect.right + 1.0,
                    ..Value::default()
                },
            )
        }?;
    }
    if r.phase & 1 != 0 {
        unsafe { draw(c, f, 19, 0, rect, back, 0) }?;
        unsafe {
            invoke(
                c,
                f,
                20,
                0,
                Value {
                    real: rect.right,
                    ..Value::default()
                },
            )
        }?;
    }
    let text = Rect {
        left: rect.left + padding_left,
        right: rect.right - padding_right,
        ..rect
    };
    if r.phase & 4 != 0 && unsafe { int(c, f, 21) }? == 0 {
        unsafe { draw(c, f, 22, 0, text, back, fore) }?;
    }
    if r.phase & 2 != 0 {
        let boxed = Rect {
            left: rect.left.round(),
            top: rect.top.floor(),
            right: rect.right.round(),
            bottom: rect.bottom.floor(),
        };
        match unsafe { int(c, f, 1) }? {
            1 => {
                if unsafe { int(c, f, 21) }? != 0 {
                    unsafe { draw(c, f, 23, 0, boxed, back, 0) }?;
                }
            }
            2 => {
                if unsafe { int(c, f, 21) }? == 0 {
                    unsafe { draw(c, f, 24, 0, boxed, fore, 0) }?;
                } else {
                    unsafe { draw(c, f, 25, 0, boxed, back, fore) }?;
                }
            }
            _ => {
                let fill = if unsafe { int(c, f, 21) }? == 0 {
                    back as u32 & 0x00ffffff
                } else {
                    back as u32
                };
                unsafe { draw(c, f, 26, ends, boxed, fill as isize, fore) }?;
            }
        }
    }
    if r.phase & 4 != 0 && unsafe { int(c, f, 21) }? != 0 {
        unsafe { draw(c, f, 27, 0, text, back, fore) }?;
    }
    Ok(())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_eol_annotation(
    c: *mut c_void,
    f: Call,
    request: *const Request,
) -> bool {
    unsafe { run(c, f, *request) }.is_ok()
}
