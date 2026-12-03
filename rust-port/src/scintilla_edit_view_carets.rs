//! Caret selection, virtual-space, bidi, blinking and painting orchestration.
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
    rect: Rect,
}
#[repr(C)]
struct Placement {
    left: f64,
    top: f64,
    right: f64,
    invert: bool,
}
type Call = unsafe extern "C" fn(*mut c_void, u32, usize, *mut Value) -> bool;
unsafe extern "C" {
    fn notex_edit_caret_placement(
        x: f64,
        origin: i32,
        top: f64,
        bottom: f64,
        width: f64,
        average: f64,
        line: i32,
        shape: i32,
        drag: bool,
        bar: bool,
        ime: bool,
        invert: bool,
    ) -> Placement;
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
unsafe fn run(c: *mut c_void, f: Call, r: Request) -> Result<(), ()> {
    let drag = unsafe { int(c, f, 0, 0) }? != 0;
    if unsafe { int(c, f, 1, 0) }? == 0 && !drag {
        return Ok(());
    }
    let start = unsafe { int(c, f, 2, 0) }?;
    let mut range = 0usize;
    loop {
        let count = unsafe { get(c, f, 3, 0) }?.length;
        if range >= count && !drag {
            break;
        }
        let main = range == unsafe { get(c, f, 4, 0) }?.length;
        let position = unsafe {
            invoke(
                c,
                f,
                5,
                range,
                Value {
                    integer: drag as isize,
                    ..Value::default()
                },
            )
        }?;
        let mut position_value = position.integer;
        let mut space = position.length as isize;
        if unsafe { int(c, f, 6, 0) }? != 0 && !drag {
            let anchor = unsafe { get(c, f, 7, range) }?;
            if (position_value, space) > (anchor.integer, anchor.length as isize) {
                if space > 0 {
                    space -= 1;
                } else {
                    position_value = unsafe {
                        invoke(
                            c,
                            f,
                            8,
                            0,
                            Value {
                                integer: position_value.wrapping_sub(1),
                                ..Value::default()
                            },
                        )
                    }?
                    .integer;
                }
            }
        }
        let offset = position_value.wrapping_sub(start) as i32;
        let space_width = unsafe { get(c, f, 9, 0) }?.real;
        let virtual_offset = space as f64 * space_width;
        if unsafe {
            invoke(
                c,
                f,
                10,
                0,
                Value {
                    integer: offset as isize,
                    ..Value::default()
                },
            )
        }?
        .integer
            != 0
            && offset as isize <= unsafe { int(c, f, 11, 0) }?
        {
            let line_start = unsafe {
                invoke(
                    c,
                    f,
                    13,
                    0,
                    Value {
                        integer: r.subline as isize,
                        ..Value::default()
                    },
                )
            }?
            .integer;
            let mut x = unsafe {
                invoke(
                    c,
                    f,
                    12,
                    0,
                    Value {
                        integer: offset as isize,
                        length: line_start as usize,
                        ..Value::default()
                    },
                )
            }?
            .real
                + virtual_offset;
            if unsafe { int(c, f, 14, 0) }? != 0 && space == 0 {
                unsafe { get(c, f, 15, 0) }?;
                let line_start = unsafe {
                    invoke(
                        c,
                        f,
                        13,
                        0,
                        Value {
                            integer: r.subline as isize,
                            ..Value::default()
                        },
                    )
                }?
                .integer as i32;
                let caret = offset.wrapping_sub(line_start);
                unsafe { get(c, f, 16, 0) }?;
                x = unsafe {
                    invoke(
                        c,
                        f,
                        17,
                        0,
                        Value {
                            integer: caret as isize,
                            ..Value::default()
                        },
                    )
                }?
                .real
                    + virtual_offset;
                unsafe { get(c, f, 18, 0) }?;
            }
            if unsafe { get(c, f, 19, 0) }?.real != 0.0 {
                let first = unsafe {
                    invoke(
                        c,
                        f,
                        13,
                        0,
                        Value {
                            integer: r.subline as isize,
                            ..Value::default()
                        },
                    )
                }?
                .integer;
                if first != 0 {
                    x += unsafe { get(c, f, 19, 0) }?.real;
                }
            }
            let blink = (unsafe { int(c, f, 20, 0) }? != 0 && unsafe { int(c, f, 21, 0) }? != 0)
                || (unsafe { int(c, f, 22, 0) }? == 0 && !main);
            let visible = unsafe { int(c, f, 23, 0) }? != 0 || main;
            if x >= 0.0
                && unsafe {
                    invoke(
                        c,
                        f,
                        24,
                        0,
                        Value {
                            integer: main as isize,
                            ..Value::default()
                        },
                    )
                }?
                .integer
                    != 0
                && (drag || (blink && visible))
            {
                let mut can_block = true;
                let width = if position_value == unsafe { int(c, f, 25, 0) }?
                    || position_value.wrapping_sub(start) >= unsafe { int(c, f, 26, 0) }? {
                    can_block = false;
                    unsafe { get(c, f, 27, 0) }?.real
                } else {
                    let count = unsafe {
                        invoke(
                            c,
                            f,
                            28,
                            0,
                            Value {
                                integer: position_value,
                                ..Value::default()
                            },
                        )
                    }?
                    .integer as i32;
                    unsafe {
                        invoke(
                            c,
                            f,
                            12,
                            0,
                            Value {
                                integer: offset.wrapping_add(count) as isize,
                                length: offset as usize,
                                ..Value::default()
                            },
                        )
                    }?
                    .real
                };
                let shape = if drag {
                    1
                } else {
                    unsafe {
                        invoke(
                            c,
                            f,
                            29,
                            0,
                            Value {
                                integer: main as isize,
                                ..Value::default()
                            },
                        )
                    }?
                    .integer as i32
                };
                let average = unsafe { get(c, f, 27, 0) }?.real;
                let line_width = unsafe { int(c, f, 33, 0) }? as i32;
                let bar = unsafe { int(c, f, 30, 0) }? != 0;
                let ime = unsafe { int(c, f, 31, 0) }? != 0;
                let block_branch = !drag && !(shape == 3 && bar) && (shape == 2 || ime);
                let mut invert = can_block;
                if block_branch && invert {
                    let ch = unsafe {
                        invoke(
                            c,
                            f,
                            32,
                            0,
                            Value {
                                integer: offset as isize,
                                ..Value::default()
                            },
                        )
                    }?
                    .integer;
                    invert = !((0..=31).contains(&ch) || ch == 127);
                }
                let placement = unsafe {
                    notex_edit_caret_placement(
                        x,
                        r.x,
                        r.rect.top,
                        r.rect.bottom,
                        width,
                        average,
                        line_width,
                        shape,
                        drag,
                        bar,
                        ime,
                        invert,
                    )
                };
                let rect = Rect {
                    left: placement.left,
                    top: placement.top,
                    right: placement.right,
                    ..r.rect
                };
                let colour = unsafe {
                    invoke(
                        c,
                        f,
                        34,
                        0,
                        Value {
                            integer: main as isize,
                            ..Value::default()
                        },
                    )
                }?
                .integer;
                unsafe {
                    invoke(
                        c,
                        f,
                        if placement.invert { 35 } else { 36 },
                        offset as usize,
                        Value {
                            integer: colour,
                            length: position_value as usize,
                            rect,
                            ..Value::default()
                        },
                    )
                }?;
            }
        }
        if drag {
            break;
        }
        range += 1;
    }
    Ok(())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_carets(
    c: *mut c_void,
    f: Call,
    request: *const Request,
) -> bool {
    unsafe { run(c, f, *request) }.is_ok()
}
