//! EditView state, cache-preparation and tab/pixmap orchestration policy.
use std::ffi::{c_char, c_void};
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
unsafe fn get(context: *mut c_void, call: Call, operation: u32, index: usize) -> Result<Value, ()> {
    unsafe { invoke(context, call, operation, index, Value::default()) }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_valid_styled(
    multiple: bool,
    offset: usize,
    style: usize,
    styles: *const u8,
    length: usize,
    count: usize,
) -> bool {
    if multiple {
        for index in 0..length {
            if offset.wrapping_add(unsafe { *styles.add(index) } as usize) >= count {
                return false;
            }
        }
        true
    } else {
        offset.wrapping_add(style) < count
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_edit_view_text_phase(phase: i32) -> i32 {
    if phase & 1 != 0 {
        if phase & 4 != 0 { 1 } else { 2 }
    } else if phase & 4 != 0 {
        3
    } else {
        0
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_edit_view_scalar(operation: u32, first: isize, second: isize) -> isize {
    match operation {
        0 => isize::from(first != second),
        1 => isize::from(first != 0),
        2 => isize::from(first == 2),
        3 => (first as u32).clamp(1, (second as u32).max(1)) as isize,
        4 => isize::from(first != 0),
        5 => isize::from(first == 0),
        6 => first.wrapping_add(1),
        7 => second.wrapping_sub(first) as i32 as isize,
        _ => 0,
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_edit_view_tab_query(x: f64, minimum: i32) -> i32 {
    (x + minimum as f64) as i32
}
#[unsafe(no_mangle)]
extern "C" fn notex_edit_view_next_tab(x: f64, width: f64, minimum: i32, next: i32) -> f64 {
    if next > 0 {
        next as f64
    } else {
        (((x + minimum as f64) / width) as i32).wrapping_add(1) as f64 * width
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_edit_view_case_force(operation: i32, ch: c_char, previous: c_char) -> c_char {
    let ch = ch as u8;
    (match operation {
        0 => ch,
        1 => ch.to_ascii_uppercase(),
        2 => ch.to_ascii_lowercase(),
        _ => {
            if ch.is_ascii_alphabetic() && !(previous as u8).is_ascii_alphabetic() {
                ch.to_ascii_uppercase()
            } else {
                ch.to_ascii_lowercase()
            }
        }
    }) as c_char
}
unsafe fn pixmaps(context: *mut c_void, call: Call) -> Result<(), ()> {
    if unsafe { get(context, call, 9, 0)? }.integer != 0 {
        return Ok(());
    }
    for index in 0..2 {
        let height = (unsafe { get(context, call, 10, 0)? }.integer as i32).wrapping_add(1);
        unsafe {
            invoke(
                context,
                call,
                11,
                index,
                Value {
                    integer: height as isize,
                    ..Value::default()
                },
            )?;
        }
    }
    let height = unsafe { get(context, call, 10, 0)? }.integer;
    let rectangle = Rect {
        left: 0.,
        top: 0.,
        right: 1.,
        bottom: height as f64,
    };
    for (index, style) in [(0, 37), (1, 34)] {
        let color = unsafe { invoke(context, call, 13, style, Value::default())? }.integer;
        unsafe {
            invoke(
                context,
                call,
                12,
                index,
                Value {
                    integer: color,
                    rect: rectangle,
                    ..Value::default()
                },
            )?;
        }
    }
    let mut stripe = 1_i32;
    loop {
        let bottom = (unsafe { get(context, call, 10, 0)? }.integer as i32).wrapping_add(1);
        if stripe >= bottom {
            break;
        }
        let pixel = Rect {
            left: 0.,
            top: stripe as f64,
            right: 1.,
            bottom: stripe.wrapping_add(1) as f64,
        };
        for (index, style) in [(0, 37), (1, 34)] {
            let color = unsafe {
                invoke(
                    context,
                    call,
                    13,
                    style,
                    Value {
                        integer: 1,
                        ..Value::default()
                    },
                )?
            }
            .integer;
            unsafe {
                invoke(
                    context,
                    call,
                    12,
                    index,
                    Value {
                        integer: color,
                        rect: pixel,
                        ..Value::default()
                    },
                )?;
            }
        }
        stripe = stripe.wrapping_add(2);
    }
    unsafe {
        get(context, call, 14, 0)?;
        get(context, call, 14, 1)?;
    }
    Ok(())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_lines(
    context: *mut c_void,
    present: bool,
    line: isize,
    added: isize,
    call: Call,
) -> bool {
    let result = (|| -> Result<(), ()> {
        if !present {
            return Ok(());
        }
        if added > 0 {
            let end = line.wrapping_add(added);
            let mut current = line;
            while current < end {
                unsafe {
                    invoke(
                        context,
                        call,
                        15,
                        0,
                        Value {
                            integer: current,
                            ..Value::default()
                        },
                    )?;
                }
                current = current.wrapping_add(1);
            }
        } else if added < 0 {
            let count = added.checked_neg().ok_or(())?;
            let mut current = line.wrapping_add(count).wrapping_sub(1);
            while current >= line {
                unsafe {
                    invoke(
                        context,
                        call,
                        16,
                        0,
                        Value {
                            integer: current,
                            ..Value::default()
                        },
                    )?;
                }
                if current == line {
                    break;
                }
                current -= 1;
            }
        }
        Ok(())
    })();
    result.is_ok()
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_pixmaps(context: *mut c_void, call: Call) -> bool {
    unsafe { pixmaps(context, call) }.is_ok()
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_singles(
    context: *mut c_void,
    singles: *mut f32,
    length: usize,
    call: Call,
) -> bool {
    let result = (|| -> Result<(), ()> {
        if unsafe { get(context, call, 0, 0)? }.integer != 0 {
            return Ok(());
        }
        unsafe { std::ptr::write_bytes(singles, 0, length) };
        for index in 0..unsafe { get(context, call, 1, 0)? }.integer as usize {
            if unsafe { get(context, call, 2, index)? }.integer == 0 {
                unsafe {
                    get(context, call, 3, 2)?;
                }
                return Ok(());
            }
        }
        let mut positions = [0_f64; 201];
        for ch in 0..32 {
            if ch == 9 {
                continue;
            }
            if unsafe { get(context, call, 4, ch)? }.integer == 0 {
                return Err(());
            }
            let input_length = unsafe { get(context, call, 6, 0)? }.integer as usize;
            if input_length == 0 || input_length > positions.len() {
                return Err(());
            }
            unsafe {
                invoke(
                    context,
                    call,
                    5,
                    0,
                    Value {
                        data: positions.as_mut_ptr().cast(),
                        length: positions.len(),
                        ..Value::default()
                    },
                )?;
            }
            let size = unsafe { get(context, call, 6, 0)? }.integer as usize;
            if size == 0 || size > positions.len() || ch >= length {
                return Err(());
            }
            let mut width = positions[size - 1] as f32;
            if unsafe { get(context, call, 7, 0)? }.integer & 1 != 0 {
                width += unsafe { get(context, call, 8, 0)? }.integer as f32;
            }
            unsafe { *singles.add(ch) = width };
        }
        unsafe {
            get(context, call, 3, 1)?;
        }
        Ok(())
    })();
    result.is_ok()
}
