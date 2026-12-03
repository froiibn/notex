//! Visible-line layout/painting passes, buffering, braces and beyond-EOF policy.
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
    area: Rect,
    client: Rect,
}
#[repr(C)]
struct Line {
    document: isize,
    visible: isize,
    x: i32,
    subline: i32,
    phase: u32,
    pad: u32,
    rect: Rect,
}
#[repr(C)]
struct Braces {
    start: isize,
    end: isize,
    highlight: i32,
    ignore: u32,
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
unsafe fn field(c: *mut c_void, f: Call, index: usize) -> Result<isize, ()> {
    Ok(unsafe { get(c, f, 0, index) }?.integer)
}
unsafe fn number(c: *mut c_void, f: Call, index: usize) -> Result<f64, ()> {
    Ok(unsafe { get(c, f, 0, index) }?.real)
}
unsafe fn at(c: *mut c_void, f: Call, op: u32, position: isize) -> Result<isize, ()> {
    Ok(unsafe {
        invoke(
            c,
            f,
            op,
            0,
            Value {
                integer: position,
                ..Value::default()
            },
        )
    }?
    .integer)
}
unsafe fn paint(
    c: *mut c_void,
    f: Call,
    window: bool,
    rect: Rect,
    colour: isize,
) -> Result<(), ()> {
    unsafe {
        invoke(
            c,
            f,
            if window { 32 } else { 22 },
            0,
            Value {
                rect,
                integer: colour,
                ..Value::default()
            },
        )
    }?;
    Ok(())
}
unsafe fn draw(c: *mut c_void, f: Call, op: u32, line: &Line) -> Result<(), ()> {
    unsafe {
        invoke(
            c,
            f,
            op,
            0,
            Value {
                data: (line as *const Line).cast_mut().cast(),
                ..Value::default()
            },
        )
    }?;
    Ok(())
}
unsafe fn run(c: *mut c_void, f: Call, r: Request) -> Result<(), ()> {
    let overlap = if unsafe { field(c, f, 0) }? == 0 && unsafe { field(c, f, 1) }? > 0 {
        1i32
    } else {
        0
    };
    if r.area.right.partial_cmp(&(unsafe { field(c, f, 2) }? as f64 - overlap as f64)) != Some(std::cmp::Ordering::Greater) {
        return Ok(());
    }
    let buffered = unsafe { field(c, f, 3) }? != 0;
    unsafe { get(c, f, 1, buffered as usize) }?;
    unsafe { get(c, f, 2, 0) }?;
    let origin = unsafe { get(c, f, 3, 0) }?.real;
    let first = (r.area.top as i32) / (unsafe { field(c, f, 4) }? as i32);
    let x = (unsafe { field(c, f, 2) }? as i32)
        .wrapping_sub(unsafe { field(c, f, 0) }? as i32)
        .wrapping_add(origin as i32);
    let drag = unsafe { get(c, f, 4, 0) }?.integer != 0;
    let caret = unsafe { get(c, f, 5, drag as usize) }?.integer;
    let caret_line = unsafe { at(c, f, 6, caret) }?;
    let caret_offset = caret.wrapping_sub(unsafe { at(c, f, 7, caret_line) }?) as i32;
    let mut text = r.client;
    if unsafe { field(c, f, 5) }? != 0 {
        text.left += unsafe { field(c, f, 2) }? as f64;
        text.right -= unsafe { field(c, f, 6) }? as f64;
    } else {
        text = r.area;
    }
    let clipping = unsafe { field(c, f, 3) }? == 0 && unsafe { field(c, f, 5) }? != 0;
    if clipping {
        let rect = Rect {
            left: text.left - overlap as f64,
            ..text
        };
        unsafe {
            invoke(
                c,
                f,
                8,
                0,
                Value {
                    rect,
                    ..Value::default()
                },
            )
        }?;
    }
    unsafe { get(c, f, 35, 0) }?;
    let ignore = (unsafe { field(c, f, 8) }? != 0 && unsafe { field(c, f, 9) }? == 34)
        || (unsafe { field(c, f, 10) }? != 0 && unsafe { field(c, f, 9) }? == 35);
    let mut previous = -1isize;
    let mut phase = if unsafe { field(c, f, 7) }? == 2 && unsafe { field(c, f, 3) }? == 0 {
        1u32
    } else {
        511
    };
    loop {
        let mut screen = first.wrapping_mul(unsafe { field(c, f, 4) }? as i32);
        let mut y = if unsafe { field(c, f, 3) }? != 0 {
            0
        } else {
            screen
        };
        let mut visible = unsafe { get(c, f, 10, 0) }?
            .integer
            .wrapping_add(first as isize);
        while visible < unsafe { get(c, f, 11, 0) }?.integer && (screen as f64) < r.area.bottom {
            let document = unsafe { at(c, f, 12, visible) }?;
            unsafe { at(c, f, 13, document) }?;
            let display_start = unsafe { at(c, f, 14, document) }?;
            let subline = visible.wrapping_sub(display_start) as i32;
            unsafe { get(c, f, 36, 0) }?;
            if document != previous {
                unsafe { at(c, f, 15, document) }?;
                unsafe { get(c, f, 16, 0) }?;
                previous = document;
                if unsafe { field(c, f, 11) }? != 0 && unsafe { get(c, f, 17, 0) }?.integer != 0 {
                    unsafe { get(c, f, 18, 0) }?;
                }
            }
            unsafe { get(c, f, 37, 0) }?;
            if unsafe { field(c, f, 11) }? != 0 {
                let contains = unsafe { field(c, f, 12) }? != 0
                    && document == caret_line
                    && (unsafe { field(c, f, 13) }? == 1
                        || unsafe { field(c, f, 14) }? == 0
                        || unsafe {
                            invoke(
                                c,
                                f,
                                19,
                                subline as usize,
                                Value {
                                    integer: caret_offset as isize,
                                    ..Value::default()
                                },
                            )
                        }?
                        .integer
                            != 0);
                unsafe {
                    invoke(
                        c,
                        f,
                        20,
                        0,
                        Value {
                            integer: contains as isize,
                            ..Value::default()
                        },
                    )
                }?;
                let rect = Rect {
                    top: y as f64,
                    bottom: y.wrapping_add(unsafe { field(c, f, 4) }? as i32) as f64,
                    ..text
                };
                let start = unsafe { at(c, f, 7, document) }?;
                let end = start.wrapping_add(unsafe { field(c, f, 15) }?);
                let highlight =
                    (unsafe { field(c, f, 16) }? as f64 * unsafe { number(c, f, 17) }?) as i32;
                let braces = Braces {
                    start,
                    end,
                    highlight,
                    ignore: ignore as u32,
                };
                unsafe {
                    invoke(
                        c,
                        f,
                        21,
                        0,
                        Value {
                            data: (&braces as *const Braces).cast_mut().cast(),
                            ..Value::default()
                        },
                    )
                }?;
                if overlap != 0
                    && (unsafe { field(c, f, 3) }? != 0
                        || (unsafe { field(c, f, 7) }? < 2 && phase & 1 != 0))
                {
                    let spacer = Rect {
                        right: rect.left,
                        left: rect.left - 1.0,
                        ..rect
                    };
                    let colour = unsafe { field(c, f, 18) }?;
                    unsafe { paint(c, f, false, spacer, colour) }?;
                }
                let line = Line {
                    document,
                    visible,
                    x,
                    subline,
                    phase,
                    pad: 0,
                    rect,
                };
                unsafe { draw(c, f, 23, &line) }?;
                unsafe { get(c, f, 38, 0) }?;
                unsafe {
                    invoke(
                        c,
                        f,
                        24,
                        0,
                        Value {
                            data: (&braces as *const Braces).cast_mut().cast(),
                            ..Value::default()
                        },
                    )
                }?;
                if phase & 128 != 0 {
                    unsafe { draw(c, f, 25, &line) }?;
                }
                if phase & 256 != 0 {
                    unsafe { draw(c, f, 26, &line) }?;
                }
                if unsafe { field(c, f, 3) }? != 0 {
                    let from = (unsafe { field(c, f, 2) }? as i32).wrapping_sub(overlap);
                    let copy = Rect {
                        left: (unsafe { field(c, f, 2) }? as i32).wrapping_sub(overlap) as f64,
                        top: screen as f64,
                        right: (r.client.right - unsafe { field(c, f, 6) }? as f64) as i32 as f64,
                        bottom: screen.wrapping_add(unsafe { field(c, f, 4) }? as i32) as f64,
                    };
                    unsafe { get(c, f, 27, 0) }?;
                    unsafe {
                        invoke(
                            c,
                            f,
                            28,
                            0,
                            Value {
                                rect: copy,
                                real: from as f64,
                                ..Value::default()
                            },
                        )
                    }?;
                }
                unsafe { get(c, f, 29, 0) }?;
                unsafe { get(c, f, 39, 0) }?;
            }
            if unsafe { field(c, f, 3) }? == 0 {
                y = y.wrapping_add(unsafe { field(c, f, 4) }? as i32);
            }
            screen = screen.wrapping_add(unsafe { field(c, f, 4) }? as i32);
            visible = visible.wrapping_add(1);
        }
        if phase >= 256 {
            break;
        }
        phase = phase.wrapping_mul(2);
    }
    unsafe { get(c, f, 30, 0) }?;
    let duration = unsafe { get(c, f, 40, 0) }?.real;
    if duration < 0.00000001 {
        unsafe {
            invoke(
                c,
                f,
                42,
                0,
                Value {
                    real: 0.00000001,
                    ..Value::default()
                },
            )
        }?;
    }
    let mut beyond = if unsafe { field(c, f, 5) }? != 0 {
        r.client
    } else {
        r.area
    };
    beyond.left = unsafe { field(c, f, 2) }? as f64;
    beyond.right -= if unsafe { field(c, f, 5) }? != 0 {
        unsafe { field(c, f, 6) }? as f64
    } else {
        0.0
    };
    let displayed = unsafe { get(c, f, 11, 0) }?.integer;
    let top = unsafe { get(c, f, 10, 0) }?.integer;
    beyond.top = displayed
        .wrapping_sub(top)
        .wrapping_mul(unsafe { field(c, f, 4) }?) as f64;
    if beyond.top < beyond.bottom {
        let colour = unsafe { field(c, f, 18) }?;
        unsafe { paint(c, f, true, beyond, colour) }?;
        if unsafe { field(c, f, 19) }? == 1 {
            let edge = (unsafe { field(c, f, 20) }? as f64 * unsafe { number(c, f, 17) }?) as i32;
            let left = edge.wrapping_add(x) as f64;
            beyond.left = left;
            beyond.right = left + 1.0;
            let colour = unsafe { field(c, f, 22) }?;
            unsafe { paint(c, f, true, beyond, colour) }?;
        } else if unsafe { field(c, f, 19) }? == 3 {
            let mut edge = 0usize;
            while edge < unsafe { get(c, f, 0, 21) }?.length {
                let entry = unsafe { get(c, f, 31, edge) }?;
                if entry.integer >= 0 {
                    let column = unsafe { get(c, f, 31, edge) }?.integer;
                    let at = (column as f64 * unsafe { number(c, f, 17) }?) as i32;
                    let left = at.wrapping_add(x) as f64;
                    beyond.left = left;
                    beyond.right = left + 1.0;
                    let colour = unsafe { get(c, f, 31, edge) }?.length as isize;
                    unsafe { paint(c, f, true, beyond, colour) }?;
                }
                edge += 1;
            }
        }
    }
    if clipping {
        unsafe { get(c, f, 33, 0) }?;
    }
    unsafe { get(c, f, 41, 0) }?;
    Ok(())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_paint(
    c: *mut c_void,
    f: Call,
    request: *const Request,
) -> bool {
    unsafe { run(c, f, *request) }.is_ok()
}
