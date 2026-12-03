//! Margin-independent editor frame, marker, edge and wrap-indentation painting policies.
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
    x: i32,
    subline: i32,
    layer: i32,
    flags: u32,
    background: u32,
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
unsafe fn int(c: *mut c_void, f: Call, op: u32, index: usize) -> Result<isize, ()> {
    Ok(unsafe { get(c, f, op, index) }?.integer)
}
unsafe fn real(c: *mut c_void, f: Call, op: u32) -> Result<f64, ()> {
    Ok(unsafe { get(c, f, op, 0) }?.real)
}
unsafe fn paint(c: *mut c_void, f: Call, rect: Rect, colour: u32) -> Result<(), ()> {
    unsafe {
        invoke(
            c,
            f,
            0,
            0,
            Value {
                integer: colour as isize,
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
fn side(rect: Rect, edge: u32, width: f64) -> Rect {
    match edge {
        0 => Rect {
            right: min(rect.left + width, rect.right),
            ..rect
        },
        1 => Rect {
            bottom: min(rect.top + width, rect.bottom),
            ..rect
        },
        2 => Rect {
            left: max(rect.left, rect.right - width),
            ..rect
        },
        _ => Rect {
            top: max(rect.top, rect.bottom - width),
            ..rect
        },
    }
}
unsafe fn frame(c: *mut c_void, f: Call, r: Request) -> Result<(), ()> {
    let colour = unsafe { get(c, f, 1, 0) }?;
    if colour.length == 0 {
        return Ok(());
    }
    let colour = if unsafe { int(c, f, 2, 0) }? == 0 {
        colour.integer as u32 | 0xff000000
    } else {
        colour.integer as u32
    };
    let width = unsafe { int(c, f, 3, 0) }? as f64;
    let without = Rect {
        left: r.rect.left + width,
        right: r.rect.right - width,
        ..r.rect
    };
    if r.subline == 0
        || unsafe { real(c, f, 4) }? == 0.0
        || unsafe { int(c, f, 2, 0) }? != 0
        || unsafe { int(c, f, 5, 0) }? != 0
    {
        unsafe { paint(c, f, side(r.rect, 0, width), colour) }?;
    }
    if r.subline == 0 || unsafe { int(c, f, 5, 0) }? != 0 {
        unsafe { paint(c, f, side(without, 1, width), colour) }?;
    }
    if r.subline as isize == unsafe { int(c, f, 6, 0) }? - 1
        || unsafe { int(c, f, 2, 0) }? != 0
        || unsafe { int(c, f, 5, 0) }? != 0
    {
        unsafe { paint(c, f, side(r.rect, 2, width), colour) }?;
    }
    if r.subline as isize == unsafe { int(c, f, 6, 0) }? - 1 || unsafe { int(c, f, 5, 0) }? != 0 {
        unsafe { paint(c, f, side(without, 3, width), colour) }?;
    }
    Ok(())
}
unsafe fn run(c: *mut c_void, f: Call, op: u32, r: Request) -> Result<(), ()> {
    match op {
        0 => {
            if unsafe { int(c, f, 7, 0) }? == 1 {
                let edge = (unsafe { real(c, f, 8) }? * unsafe { real(c, f, 9) }?) as i32;
                let mut rect = Rect {
                    left: edge.wrapping_add(r.x) as f64,
                    ..r.rect
                };
                if unsafe { real(c, f, 4) }? != 0.0 && r.first != 0 {
                    rect.left -= unsafe { real(c, f, 4) }?;
                }
                rect.right = rect.left + 1.0;
                let colour = unsafe { int(c, f, 10, 0) }? as u32;
                unsafe { paint(c, f, rect, colour) }?;
            } else if unsafe { int(c, f, 7, 0) }? == 3 {
                let mut index = 0usize;
                while index < unsafe { get(c, f, 11, 0) }?.length {
                    if unsafe { int(c, f, 12, index) }? >= 0 {
                        let edge = (unsafe { int(c, f, 12, index) }? as f64
                            * unsafe { real(c, f, 9) }?) as i32;
                        let mut rect = Rect {
                            left: edge.wrapping_add(r.x) as f64,
                            ..r.rect
                        };
                        if unsafe { real(c, f, 4) }? != 0.0 && r.first != 0 {
                            rect.left -= unsafe { real(c, f, 4) }?;
                        }
                        rect.right = rect.left + 1.0;
                        let colour = unsafe { int(c, f, 13, index) }? as u32;
                        unsafe { paint(c, f, rect, colour) }?;
                    }
                    index += 1;
                }
            }
            Ok(())
        }
        1 => {
            let mut marks = unsafe {
                invoke(
                    c,
                    f,
                    14,
                    0,
                    Value {
                        integer: r.line,
                        ..Value::default()
                    },
                )
            }?
            .integer as i32;
            let mut bit = 0;
            while bit <= 31 && marks != 0 {
                if marks & 1 != 0
                    && unsafe { int(c, f, 15, bit) }? == 29
                    && unsafe { int(c, f, 16, bit) }? == 0
                {
                    let rect = Rect {
                        top: r.rect.bottom - 2.0,
                        ..r.rect
                    };
                    let colour = unsafe { int(c, f, 17, bit) }? as u32;
                    unsafe { paint(c, f, rect, colour) }?;
                }
                marks >>= 1;
                bit += 1;
            }
            Ok(())
        }
        2 => unsafe { frame(c, f, r) },
        3 => {
            if (unsafe { int(c, f, 18, 0) }? != 0 || unsafe { int(c, f, 19, 0) }? != 0)
                && unsafe { get(c, f, 1, 0) }?.length != 0
                && unsafe { int(c, f, 20, 0) }? != 0
                && unsafe { int(c, f, 2, 0) }? == r.layer as isize
            {
                if unsafe { int(c, f, 21, 0) }? != 0 {
                    unsafe { frame(c, f, r) }?;
                } else {
                    let colour = unsafe { int(c, f, 22, 0) }? as u32;
                    unsafe { paint(c, f, r.rect, colour) }?;
                }
            }
            let marks = unsafe {
                invoke(
                    c,
                    f,
                    14,
                    0,
                    Value {
                        integer: r.line,
                        ..Value::default()
                    },
                )
            }?
            .integer as i32;
            let mut text = marks & unsafe { int(c, f, 23, 0) }? as i32;
            let mut bit = 0;
            while bit <= 31 && text != 0 {
                if text & 1 != 0 && unsafe { int(c, f, 16, bit) }? == r.layer as isize {
                    if unsafe { int(c, f, 15, bit) }? == 22 {
                        let colour = unsafe { int(c, f, 24, bit) }? as u32;
                        unsafe { paint(c, f, r.rect, colour) }?;
                    } else if unsafe { int(c, f, 15, bit) }? == 29 {
                        let rect = Rect {
                            top: r.rect.bottom - 2.0,
                            ..r.rect
                        };
                        let colour = unsafe { int(c, f, 24, bit) }? as u32;
                        unsafe { paint(c, f, rect, colour) }?;
                    }
                }
                text >>= 1;
                bit += 1;
            }
            let mut line = marks & unsafe { int(c, f, 25, 0) }? as i32;
            let mut bit = 0;
            while bit <= 31 && line != 0 {
                if line & 1 != 0 && unsafe { int(c, f, 16, bit) }? == r.layer as isize {
                    let colour = unsafe { int(c, f, 24, bit) }? as u32;
                    unsafe { paint(c, f, r.rect, colour) }?;
                }
                line >>= 1;
                bit += 1;
            }
            Ok(())
        }
        4 => {
            let back = if r.flags & 1 != 0 {
                r.background
            } else {
                unsafe { int(c, f, 26, 0) }? as u32
            };
            unsafe { paint(c, f, r.rect, back) }?;
            if unsafe {
                invoke(
                    c,
                    f,
                    27,
                    0,
                    Value {
                        integer: (r.flags & 2 != 0) as isize,
                        ..Value::default()
                    },
                )
            }?
            .integer
                != 0
            {
                let arguments = unsafe { get(c, f, 34, 0) }?;
                let width = arguments.real;
                let colour = arguments.integer as u32 | 0xff000000;
                unsafe { paint(c, f, side(r.rect, 0, width), colour) }?;
            }
            if unsafe { int(c, f, 28, 0) }? & 2 != 0 {
                let mut rect = Rect {
                    left: r.x as f64,
                    right: r.x as f64 + unsafe { real(c, f, 4) }?,
                    ..r.rect
                };
                if unsafe { int(c, f, 29, 0) }? & 2 != 0 {
                    rect.left = rect.right - unsafe { real(c, f, 30) }?;
                } else {
                    rect.right = rect.left + unsafe { real(c, f, 30) }?;
                }
                let colour = unsafe { int(c, f, 31, 0) }? as u32;
                unsafe {
                    invoke(
                        c,
                        f,
                        if r.flags & 4 != 0 { 33 } else { 32 },
                        0,
                        Value {
                            integer: colour as isize,
                            rect,
                            ..Value::default()
                        },
                    )
                }?;
            }
            Ok(())
        }
        _ => Err(()),
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_decoration(
    c: *mut c_void,
    f: Call,
    op: u32,
    request: *const Request,
) -> bool {
    unsafe { run(c, f, op, *request) }.is_ok()
}
