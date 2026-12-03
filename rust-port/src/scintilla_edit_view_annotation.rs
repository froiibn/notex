//! Fold-display text and multiline annotation placement and rendering decisions.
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
unsafe extern "C" {
    fn notex_styled_text_line_length(text: *const u8, length: usize, start: usize) -> usize;
}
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
unsafe fn draw(
    c: *mut c_void,
    f: Call,
    op: u32,
    index: usize,
    rect: Rect,
    back: isize,
    fore: isize,
) -> Result<(), ()> {
    unsafe {
        invoke(
            c,
            f,
            op,
            index,
            Value {
                rect,
                integer: back,
                length: fore as usize,
                ..Value::default()
            },
        )
    }?;
    Ok(())
}
unsafe fn fold(c: *mut c_void, f: Call, r: Request) -> Result<(), ()> {
    if r.subline as isize != unsafe { int(c, f, 0, 0) }? - 1 {
        return Ok(());
    }
    if unsafe { int(c, f, 1, 0) }? == 0 {
        return Ok(());
    }
    let width = unsafe { get(c, f, 2, 0) }?.real as i32;
    let selected = if unsafe { int(c, f, 3, 0) }? != 0 {
        unsafe { int(c, f, 4, 0) }?
    } else {
        0
    };
    let space = unsafe { get(c, f, 5, 0) }?.real;
    let virtuals = unsafe { int(c, f, 6, 0) }? as f64 * space;
    let position = unsafe { get(c, f, 7, 0) }?.real;
    let average = unsafe { get(c, f, 8, 0) }?.real;
    let left = r.x as f64 + position - r.sub_start + virtuals + average;
    let rect = Rect {
        left,
        right: left + width as f64,
        ..r.rect
    };
    let mark = unsafe { int(c, f, 9, 0) }?;
    unsafe {
        invoke(
            c,
            f,
            10,
            0,
            Value {
                integer: mark,
                ..Value::default()
            },
        )
    }?;
    let selection = unsafe {
        invoke(
            c,
            f,
            11,
            0,
            Value {
                integer: selected,
                ..Value::default()
            },
        )
    }?;
    let fore = if selection.length != 0 {
        selection.integer
    } else {
        unsafe { int(c, f, 12, 39) }?
    };
    let back = unsafe {
        invoke(
            c,
            f,
            13,
            39,
            Value {
                integer: selected,
                ..Value::default()
            },
        )
    }?
    .integer;
    if unsafe { int(c, f, 14, 0) }? != 0 {
        unsafe {
            invoke(
                c,
                f,
                15,
                0,
                Value {
                    real: rect.right + 1.0,
                    ..Value::default()
                },
            )
        }?;
    }
    if r.phase & 1 != 0 {
        unsafe { draw(c, f, 16, 0, rect, back, 0) }?;
        unsafe {
            invoke(
                c,
                f,
                17,
                0,
                Value {
                    real: rect.right,
                    ..Value::default()
                },
            )
        }?;
    }
    if r.phase & 4 != 0 {
        let op = if unsafe { int(c, f, 18, 0) }? != 0 {
            19
        } else {
            20
        };
        unsafe { draw(c, f, op, 0, rect, back, fore) }?;
    }
    if r.phase & 16 != 0 && unsafe { int(c, f, 21, 0) }? == 2 {
        let boxed = Rect {
            left: rect.left.round(),
            right: rect.right.round(),
            ..rect
        };
        unsafe { draw(c, f, 22, 0, boxed, fore, 0) }?;
    }
    if r.phase & 32 != 0
        && selected != 0
        && r.line < unsafe { int(c, f, 23, 0) }? - 1
        && unsafe { int(c, f, 24, 0) }? != 0
    {
        let colour = unsafe {
            invoke(
                c,
                f,
                25,
                0,
                Value {
                    integer: selected,
                    ..Value::default()
                },
            )
        }?
        .integer;
        unsafe { draw(c, f, 16, 0, rect, colour, 0) }?;
    }
    Ok(())
}
fn boxed(mode: isize) -> bool {
    mode == 2 || mode == 3
}
fn min(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
}
fn max(a: f64, b: f64) -> f64 {
    if a < b { b } else { a }
}
fn side(rect: Rect, edge: usize) -> Rect {
    match edge {
        0 => Rect {
            right: min(rect.left + 1.0, rect.right),
            ..rect
        },
        1 => Rect {
            left: max(rect.left, rect.right - 1.0),
            ..rect
        },
        2 => Rect {
            bottom: min(rect.top + 1.0, rect.bottom),
            ..rect
        },
        _ => Rect {
            top: max(rect.top, rect.bottom - 1.0),
            ..rect
        },
    }
}
unsafe fn annotation(c: *mut c_void, f: Call, r: Request) -> Result<(), ()> {
    let indentation = unsafe { int(c, f, 30, 0) }? as f64;
    let indent = (indentation * unsafe { get(c, f, 31, 0) }?.real) as i32;
    let annotation_line = r.subline.wrapping_sub(unsafe { int(c, f, 0, 0) }? as i32);
    unsafe { get(c, f, 32, 0) }?;
    if unsafe { int(c, f, 33, 0) }? != 0 && unsafe { int(c, f, 34, 0) }? != 0 {
        if r.phase & 1 != 0 {
            let back = unsafe { int(c, f, 35, 0) }?;
            unsafe { draw(c, f, 16, 0, r.rect, back, 0) }?;
        }
        let mut rect = Rect {
            left: r.x as f64,
            ..r.rect
        };
        if unsafe { int(c, f, 14, 0) }? != 0 || boxed(unsafe { int(c, f, 36, 0) }?) {
            let mut width = unsafe { int(c, f, 37, 0) }? as i32;
            if boxed(unsafe { int(c, f, 36, 0) }?) {
                width = width.wrapping_add((unsafe { get(c, f, 31, 0) }?.real * 2.0) as i32);
                rect.left = r.x.wrapping_add(indent) as f64;
                rect.right = rect.left + width as f64;
            }
            unsafe {
                invoke(
                    c,
                    f,
                    15,
                    0,
                    Value {
                        real: width as f64,
                        ..Value::default()
                    },
                )
            }?;
        }
        let count = unsafe { int(c, f, 38, 0) }? as i32;
        let mut start = 0usize;
        let bytes = unsafe { get(c, f, 39, 0) }?;
        let mut length =
            unsafe { notex_styled_text_line_length(bytes.data.cast(), bytes.length, start) };
        let mut current = 0i32;
        while current < annotation_line && start < bytes.length {
            start = start.wrapping_add(length).wrapping_add(1);
            length =
                unsafe { notex_styled_text_line_length(bytes.data.cast(), bytes.length, start) };
            current += 1;
        }
        let mut text = rect;
        if r.phase & 1 != 0 && boxed(unsafe { int(c, f, 36, 0) }?) {
            let colour = unsafe {
                invoke(
                    c,
                    f,
                    40,
                    0,
                    Value {
                        length: start,
                        ..Value::default()
                    },
                )
            }?
            .integer;
            unsafe { draw(c, f, 16, 0, text, colour, 0) }?;
            text.left += unsafe { get(c, f, 31, 0) }?.real;
        }
        unsafe {
            invoke(
                c,
                f,
                41,
                0,
                Value {
                    integer: start as isize,
                    length,
                    rect: text,
                    ..Value::default()
                },
            )
        }?;
        if r.phase & 1 != 0 && unsafe { int(c, f, 36, 0) }? == 2 {
            let colour = unsafe { int(c, f, 42, 0) }?;
            let divisions = unsafe { int(c, f, 43, 0) }? as f64;
            let border = Rect {
                left: (rect.left * divisions).floor() / divisions,
                top: (rect.top * divisions).floor() / divisions,
                right: (rect.right * divisions).ceil() / divisions,
                bottom: (rect.bottom * divisions).floor() / divisions,
            };
            unsafe { draw(c, f, 44, 0, side(border, 0), colour, 0) }?;
            unsafe { draw(c, f, 44, 0, side(border, 1), colour, 0) }?;
            if r.subline as isize == unsafe { int(c, f, 0, 0) }? {
                unsafe { draw(c, f, 44, 0, side(border, 2), colour, 0) }?;
            }
            if r.subline
                == ((unsafe { int(c, f, 0, 0) }? as i32)
                    .wrapping_add(count)
                    .wrapping_sub(1))
            {
                unsafe { draw(c, f, 44, 0, side(border, 3), colour, 0) }?;
            }
        }
    } else if r.phase & 1 != 0 {
        unsafe { draw(c, f, 44, 0, r.rect, 0xfffe00ffu32 as isize, 0) }?;
    }
    Ok(())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_annotation(
    c: *mut c_void,
    f: Call,
    operation: u32,
    request: *const Request,
) -> bool {
    if operation == 0 {
        unsafe { fold(c, f, *request) }.is_ok()
    } else {
        unsafe { annotation(c, f, *request) }.is_ok()
    }
}
