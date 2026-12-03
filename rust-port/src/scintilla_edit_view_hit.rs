//! EditView document/display coordinate and hit-testing decisions.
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
    position: isize,
    space: isize,
    line: isize,
    top: isize,
    x: f64,
    y: f64,
    flags: u32,
    client: Rect,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ResultValue {
    position: isize,
    space: isize,
    start: isize,
    end: isize,
    x: f64,
    y: f64,
}
type Call = unsafe extern "C" fn(*mut c_void, u32, usize, *mut Value) -> bool;
unsafe fn invoke(
    context: *mut c_void,
    call: Call,
    operation: u32,
    index: usize,
    mut value: Value,
) -> Result<Value, ()> {
    if unsafe { call(context, operation, index, &mut value) } {
        Ok(value)
    } else {
        Err(())
    }
}
unsafe fn query(
    context: *mut c_void,
    call: Call,
    operation: u32,
    value: isize,
) -> Result<Value, ()> {
    unsafe {
        invoke(
            context,
            call,
            operation,
            0,
            Value {
                integer: value,
                ..Value::default()
            },
        )
    }
}
unsafe fn field(context: *mut c_void, call: Call, index: usize) -> Result<Value, ()> {
    unsafe { invoke(context, call, 19, index, Value::default()) }
}
unsafe fn delta_x(context: *mut c_void, call: Call) -> Result<f64, ()> {
    Ok((unsafe { field(context, call, 1)? }.integer as i32)
        .wrapping_sub(unsafe { field(context, call, 2)? }.integer as i32) as f64)
}
unsafe fn position(context: *mut c_void, call: Call, input: isize) -> Result<f64, ()> {
    Ok(unsafe { query(context, call, 17, input)? }.real)
}
unsafe fn retrieve(context: *mut c_void, call: Call, line: isize) -> Result<bool, ()> {
    let available = unsafe { query(context, call, 4, line)? }.integer != 0;
    Ok(unsafe { query(context, call, 5, 0)? }.integer != 0 && available)
}
unsafe fn subrange(context: *mut c_void, call: Call, line: i32) -> Result<(isize, isize), ()> {
    let range = unsafe { query(context, call, 12, line as isize)? };
    Ok((range.integer, range.length as isize))
}
unsafe fn move_forward(context: *mut c_void, call: Call, value: isize) -> Result<isize, ()> {
    Ok(unsafe { query(context, call, 20, value)? }.integer)
}
unsafe fn drop_screen(context: *mut c_void, call: Call) -> Result<(), ()> {
    unsafe { query(context, call, 16, 0)? };
    Ok(())
}
unsafe fn screen(context: *mut c_void, call: Call, subline: i32, client: f64) -> Result<(), ()> {
    unsafe {
        invoke(
            context,
            call,
            13,
            0,
            Value {
                integer: subline as isize,
                real: client,
                ..Value::default()
            },
        )?
    };
    Ok(())
}
unsafe fn locate(context: *mut c_void, call: Call, request: Request) -> Result<ResultValue, ()> {
    let mut output = ResultValue::default();
    if request.position == -1 {
        return Ok(output);
    }
    let mut document = unsafe { query(context, call, 0, request.position)? }.integer;
    let mut start = unsafe { query(context, call, 1, document)? }.integer;
    if request.flags & 1 != 0 && document > 0 && request.position == start {
        document -= 1;
        start = unsafe { query(context, call, 1, document)? }.integer;
    }
    let visible = unsafe { query(context, call, 2, document)? }.integer;
    let y = visible
        .wrapping_sub(request.top)
        .wrapping_mul(unsafe { field(context, call, 0)? }.integer) as f64;
    let within = request.position.wrapping_sub(start) as i32;
    if within == 0 && request.space == 0 {
        output.x = unsafe { delta_x(context, call)? };
        output.y = y;
        return Ok(output);
    }
    if unsafe { retrieve(context, call, document)? } {
        unsafe {
            query(context, call, 6, 0)?;
        }
        let point = unsafe {
            invoke(
                context,
                call,
                7,
                0,
                Value {
                    integer: within as isize,
                    length: request.flags as usize,
                    ..Value::default()
                },
            )?
        };
        output.x = point.rect.left + unsafe { delta_x(context, call)? };
        output.y = point.real;
        if unsafe { query(context, call, 8, 0)? }.integer != 0 {
            unsafe {
                query(context, call, 9, 0)?;
            }
            let subline = unsafe {
                invoke(
                    context,
                    call,
                    10,
                    0,
                    Value {
                        integer: within as isize,
                        length: request.flags as usize,
                        ..Value::default()
                    },
                )?
            }
            .integer as i32;
            let caret = within.wrapping_sub(
                unsafe { query(context, call, 11, subline as isize)? }.integer as i32,
            );
            unsafe {
                screen(context, call, subline, request.client.right)?;
            }
            output.x = unsafe { query(context, call, 14, caret as isize)? }.real;
            output.x += unsafe { delta_x(context, call)? };
            output.y = 0.;
            if within >= unsafe { query(context, call, 11, subline as isize)? }.integer as i32 {
                output.y =
                    subline.wrapping_mul(unsafe { field(context, call, 0)? }.integer as i32) as f64;
            }
            unsafe {
                drop_screen(context, call)?;
            }
        }
        output.y += y;
        output.x += request.space as f64 * unsafe { query(context, call, 18, 0)? }.real;
    }
    Ok(output)
}
unsafe fn display_range(
    context: *mut c_void,
    call: Call,
    request: Request,
) -> Result<ResultValue, ()> {
    let mut result = ResultValue::default();
    if request.line < 0 {
        return Ok(result);
    }
    let document = unsafe { query(context, call, 3, request.line)? }.integer;
    let start = unsafe { query(context, call, 1, document)? }.integer;
    if unsafe { retrieve(context, call, document)? } {
        unsafe {
            query(context, call, 6, 0)?;
        }
        let first = unsafe { query(context, call, 2, document)? }.integer;
        let subline = request.line.wrapping_sub(first) as i32;
        if subline < (unsafe { field(context, call, 5)? }.integer as i32) {
            (result.start, result.end) = unsafe { subrange(context, call, subline)? };
            if subline == (unsafe { field(context, call, 5)? }.integer as i32).wrapping_sub(1) {
                result.end = unsafe { query(context, call, 1, document.wrapping_add(1))? }
                    .integer
                    .wrapping_sub(start);
            }
        }
    }
    result.start = result.start.wrapping_add(start);
    result.end = result.end.wrapping_add(start);
    Ok(result)
}
unsafe fn hit_location(
    context: *mut c_void,
    call: Call,
    request: Request,
) -> Result<ResultValue, ()> {
    let invalid = request.flags & 1 != 0;
    let character = request.flags & 2 != 0;
    let virtual_space = request.flags & 4 != 0;
    let mut x = request.x - unsafe { field(context, call, 1)? }.integer as f64;
    let height = unsafe { field(context, call, 0)? }.integer as f64;
    let mut visible = (request.y / height).floor() as i32 as isize;
    if !invalid && visible < 0 {
        visible = 0;
    }
    let document = unsafe { query(context, call, 3, visible)? }.integer;
    if invalid && document < 0 {
        return Ok(ResultValue {
            position: -1,
            ..ResultValue::default()
        });
    }
    if document >= unsafe { field(context, call, 3)? }.integer {
        return Ok(ResultValue {
            position: if invalid {
                -1
            } else {
                unsafe { field(context, call, 4)? }.integer
            },
            ..ResultValue::default()
        });
    }
    let start = unsafe { query(context, call, 1, document)? }.integer;
    if unsafe { retrieve(context, call, document)? } {
        unsafe {
            query(context, call, 6, 0)?;
        }
        let first = unsafe { query(context, call, 2, document)? }.integer;
        let subline = visible.wrapping_sub(first) as i32;
        if subline < (unsafe { field(context, call, 5)? }.integer as i32) {
            let (begin, end) = unsafe { subrange(context, call, subline)? };
            let sub_start = unsafe { position(context, call, begin)? };
            if subline > 0 {
                x -= unsafe { field(context, call, 6)? }.real;
            }
            let within;
            if unsafe { query(context, call, 8, 0)? }.integer != 0 {
                unsafe {
                    query(context, call, 9, 0)?;
                    screen(context, call, subline, request.client.right)?;
                }
                within = unsafe {
                    invoke(
                        context,
                        call,
                        15,
                        0,
                        Value {
                            integer: character as isize,
                            real: x,
                            ..Value::default()
                        },
                    )?
                }
                .integer
                .wrapping_add(begin);
                unsafe {
                    drop_screen(context, call)?;
                }
            } else {
                within = unsafe {
                    invoke(
                        context,
                        call,
                        21,
                        character as usize,
                        Value {
                            integer: begin,
                            length: end as usize,
                            real: x + sub_start,
                            ..Value::default()
                        },
                    )?
                }
                .integer;
            }
            if within < end {
                return Ok(ResultValue {
                    position: unsafe { move_forward(context, call, within.wrapping_add(start))? },
                    ..ResultValue::default()
                });
            }
            if virtual_space {
                let width = unsafe { query(context, call, 18, 0)? }.real;
                let end_x = unsafe { position(context, call, end)? };
                let offset = ((x + sub_start - end_x + (width / 2.)) / width) as i32;
                return Ok(ResultValue {
                    position: end.wrapping_add(start),
                    space: offset as isize,
                    ..ResultValue::default()
                });
            }
            if invalid {
                if x < unsafe { position(context, call, end)? } - sub_start {
                    return Ok(ResultValue {
                        position: unsafe { move_forward(context, call, end.wrapping_add(start))? },
                        ..ResultValue::default()
                    });
                }
            } else {
                return Ok(ResultValue {
                    position: end.wrapping_add(start),
                    ..ResultValue::default()
                });
            }
        }
        if !invalid {
            return Ok(ResultValue {
                position: unsafe { field(context, call, 7)? }
                    .integer
                    .wrapping_add(start),
                ..ResultValue::default()
            });
        }
    }
    Ok(ResultValue {
        position: if invalid { -1 } else { start },
        ..ResultValue::default()
    })
}
unsafe fn hit_line_x(
    context: *mut c_void,
    call: Call,
    request: Request,
) -> Result<ResultValue, ()> {
    if !unsafe { retrieve(context, call, request.line)? } {
        return Ok(ResultValue::default());
    }
    let start = unsafe { query(context, call, 1, request.line)? }.integer;
    unsafe {
        query(context, call, 6, 0)?;
    }
    let (begin, end) = unsafe { subrange(context, call, 0)? };
    let sub_start = unsafe { position(context, call, begin)? };
    let within = unsafe {
        invoke(
            context,
            call,
            21,
            0,
            Value {
                integer: begin,
                length: end as usize,
                real: request.x + sub_start,
                ..Value::default()
            },
        )?
    }
    .integer;
    if within < end {
        return Ok(ResultValue {
            position: unsafe { move_forward(context, call, within.wrapping_add(start))? },
            ..ResultValue::default()
        });
    }
    let width = unsafe { query(context, call, 18, 0)? }.real;
    let end_x = unsafe { position(context, call, end)? };
    let offset = ((request.x + sub_start - end_x + (width / 2.)) / width) as i32;
    Ok(ResultValue {
        position: end.wrapping_add(start),
        space: offset as isize,
        ..ResultValue::default()
    })
}
unsafe fn display_position(
    context: *mut c_void,
    call: Call,
    request: Request,
) -> Result<ResultValue, ()> {
    let document = unsafe { query(context, call, 0, request.position)? }.integer;
    let mut display = unsafe { query(context, call, 2, document)? }.integer;
    let start = unsafe { query(context, call, 1, document)? }.integer;
    let within = request.position.wrapping_sub(start);
    if within == 0 {
        return Ok(ResultValue {
            position: display,
            ..ResultValue::default()
        });
    }
    if unsafe { retrieve(context, call, document)? } {
        unsafe {
            query(context, call, 6, 0)?;
        }
        display = display.wrapping_sub(1);
        let mut subline = 0;
        while subline < (unsafe { field(context, call, 5)? }.integer as i32) {
            if within >= unsafe { query(context, call, 11, subline as isize)? }.integer {
                display = display.wrapping_add(1);
            }
            subline += 1;
        }
    }
    Ok(ResultValue {
        position: display,
        ..ResultValue::default()
    })
}
unsafe fn display_endpoint(
    context: *mut c_void,
    call: Call,
    request: Request,
) -> Result<ResultValue, ()> {
    let document = unsafe { query(context, call, 0, request.position)? }.integer;
    let mut result = -1;
    if unsafe { retrieve(context, call, document)? } {
        let start = unsafe { query(context, call, 1, document)? }.integer;
        unsafe {
            query(context, call, 6, 0)?;
        }
        let within = request.position.wrapping_sub(start);
        if within <= unsafe { field(context, call, 7)? }.integer {
            let mut subline = 0;
            while subline < (unsafe { field(context, call, 5)? }.integer as i32) {
                if within >= unsafe { query(context, call, 11, subline as isize)? }.integer
                    && within
                        <= unsafe { query(context, call, 11, subline.wrapping_add(1) as isize)? }
                            .integer
                    && within <= unsafe { field(context, call, 8)? }.integer
                {
                    if request.flags & 1 != 0 {
                        result = unsafe { query(context, call, 11, subline as isize)? }
                            .integer
                            .wrapping_add(start);
                    } else if subline
                        == (unsafe { field(context, call, 5)? }.integer as i32).wrapping_sub(1)
                    {
                        result = unsafe { field(context, call, 8)? }
                            .integer
                            .wrapping_add(start);
                    } else {
                        let value =
                            unsafe { query(context, call, 11, subline.wrapping_add(1) as isize)? }
                                .integer
                                .wrapping_add(start)
                                .wrapping_sub(1);
                        result = unsafe {
                            invoke(
                                context,
                                call,
                                20,
                                1,
                                Value {
                                    integer: value,
                                    ..Value::default()
                                },
                            )?
                        }
                        .integer;
                    }
                }
                subline += 1;
            }
        }
    }
    Ok(ResultValue {
        position: result,
        ..ResultValue::default()
    })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_hit(
    context: *mut c_void,
    operation: u32,
    request: *const Request,
    call: Call,
    result: *mut ResultValue,
) -> bool {
    let request = unsafe { *request };
    let value = match operation {
        0 => unsafe { locate(context, call, request) },
        1 => unsafe { display_range(context, call, request) },
        2 => unsafe { hit_location(context, call, request) },
        3 => unsafe { hit_line_x(context, call, request) },
        4 => unsafe { display_position(context, call, request) },
        5 => unsafe { display_endpoint(context, call, request) },
        _ => Err(()),
    };
    match value {
        Ok(value) => {
            unsafe { *result = value };
            true
        }
        Err(()) => false,
    }
}
