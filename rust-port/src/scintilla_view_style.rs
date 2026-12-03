//! ViewStyle and font-realisation policy over native Font/Surface ownership.
use std::ffi::{c_long, c_void};

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Value {
    integer: isize,
    real: f64,
    data: *mut c_void,
}
type Call = unsafe extern "C" fn(*mut c_void, u32, usize, *mut Value) -> bool;
unsafe fn invoke(
    context: *mut c_void,
    call: Call,
    operation: u32,
    index: usize,
    integer: isize,
    real: f64,
) -> Result<Value, ()> {
    let mut value = Value {
        integer,
        real,
        data: std::ptr::null_mut(),
    };
    if unsafe { call(context, operation, index, &mut value) } {
        Ok(value)
    } else {
        Err(())
    }
}
unsafe fn integer(context: *mut c_void, call: Call, field: usize) -> Result<isize, ()> {
    unsafe { invoke(context, call, 0, field, 0, 0.) }.map(|value| value.integer)
}
unsafe fn number(context: *mut c_void, call: Call, field: usize) -> Result<f64, ()> {
    unsafe { invoke(context, call, 2, field, 0, 0.) }.map(|value| value.real)
}
unsafe fn set_integer(
    context: *mut c_void,
    call: Call,
    field: usize,
    value: isize,
) -> Result<(), ()> {
    unsafe { invoke(context, call, 1, field, value, 0.) }.map(|_| ())
}
unsafe fn set_number(context: *mut c_void, call: Call, field: usize, value: f64) -> Result<(), ()> {
    unsafe { invoke(context, call, 3, field, 0, value) }.map(|_| ())
}
fn maximum(first: f64, second: f64) -> f64 {
    if first < second { second } else { first }
}
const HAS: isize = 1 << 32;
const EXISTS: isize = 1 << 33;
fn has(value: isize) -> bool {
    value & HAS != 0
}
fn color(value: isize) -> u32 {
    value as u32
}
fn present(value: u32) -> isize {
    HAS | value as isize
}
unsafe extern "C" {
    fn lround(value: f64) -> c_long;
}

unsafe fn masks(context: *mut c_void, call: Call) -> Result<(), ()> {
    let inside = unsafe { integer(context, call, 4)? } != 0;
    let mut width = if inside {
        (unsafe { integer(context, call, 5)? }) as i32
    } else {
        0
    };
    unsafe {
        set_integer(context, call, 6, width as isize)?;
        set_integer(context, call, 13, -1)?;
    }
    let mut mask = u32::MAX;
    let mut defined = 0_u32;
    for index in 0..unsafe { integer(context, call, 0)? } as usize {
        let margin = unsafe { invoke(context, call, 4, index, 0, 0.)? };
        width = width.wrapping_add(margin.real as i32);
        unsafe {
            set_integer(context, call, 6, width as isize)?;
        }
        if margin.real > 0. {
            mask &= !(margin.integer as u32);
            unsafe {
                set_integer(context, call, 13, mask as i32 as isize)?;
            }
        }
        defined |= margin.integer as u32;
    }
    let mut draw = 0_u32;
    unsafe {
        set_integer(context, call, 22, 0)?;
    }
    for index in 0..32 {
        let kind = unsafe { invoke(context, call, 5, index, 0, 0.)? }.integer;
        let bit = 1_u32 << index;
        match kind {
            5 => {
                mask &= !bit;
                unsafe {
                    set_integer(context, call, 13, mask as i32 as isize)?;
                }
            }
            22 | 29 => {
                mask &= !bit;
                draw |= defined & bit;
                unsafe {
                    set_integer(context, call, 13, mask as i32 as isize)?;
                    set_integer(context, call, 22, draw as i32 as isize)?;
                }
            }
            _ => {}
        }
    }
    let mut wrapped = 0_u32;
    unsafe {
        set_integer(context, call, 23, 0)?;
    }
    for index in 0..32 {
        if unsafe { invoke(context, call, 5, index, 0, 0.)? }.integer == 33 {
            wrapped |= 1_u32 << index;
            unsafe {
                set_integer(context, call, 23, wrapped as i32 as isize)?;
            }
        }
    }
    Ok(())
}
unsafe fn element(context: *mut c_void, call: Call, index: usize) -> Result<isize, ()> {
    let override_color = unsafe { invoke(context, call, 15, index, 0, 0.)? }.integer;
    if has(override_color) {
        return Ok(override_color);
    }
    let base = unsafe { invoke(context, call, 16, index, 0, 0.)? }.integer;
    Ok(if has(base) { base } else { 0 })
}
unsafe fn max_ascent(context: *mut c_void, call: Call) -> Result<(), ()> {
    let count = unsafe { integer(context, call, 2)? } as usize;
    let autoc = unsafe { integer(context, call, 14)? };
    for index in 0..count {
        if index == 38 || (autoc != 32 && index == autoc as usize) {
            continue;
        }
        let ascent = unsafe { invoke(context, call, 9, index, 0, 0.)? }.real;
        let previous = unsafe { number(context, call, 0)? };
        unsafe {
            set_number(context, call, 0, maximum(ascent, previous))?;
        }
        let descent = unsafe { invoke(context, call, 10, index, 0, 0.)? }.real;
        let previous = unsafe { number(context, call, 1)? };
        unsafe {
            set_number(context, call, 1, maximum(descent, previous))?;
        }
    }
    Ok(())
}
unsafe fn refresh(context: *mut c_void, call: Call, tabs: isize) -> Result<(), ()> {
    unsafe {
        invoke(context, call, 27, 0, 0, 0.)?;
        invoke(context, call, 28, 0, 0, 0.)?;
    }
    let count = unsafe { integer(context, call, 2)? } as usize;
    for index in 0..count {
        unsafe {
            invoke(context, call, 26, index, 0, 0.)?;
        }
    }
    unsafe {
        invoke(context, call, 29, 32, 0, 0.)?;
    }
    for index in 0..count {
        unsafe {
            invoke(context, call, 29, index, 0, 0.)?;
        }
    }
    let fonts = unsafe { integer(context, call, 20)? } as usize;
    for index in 0..fonts {
        unsafe {
            invoke(context, call, 33, index, 0, 0.)?;
        }
    }
    // Surface callbacks may extend public styles while fonts are realised.
    // The native range-for starts this pass only after those callbacks finish.
    let count = unsafe { integer(context, call, 2)? } as usize;
    for index in 0..count {
        unsafe {
            invoke(context, call, 34, index, 0, 0.)?;
        }
    }
    let indicators = unsafe { integer(context, call, 3)? } as usize;
    let mut dynamic = false;
    for index in 0..indicators {
        let styles = unsafe { invoke(context, call, 13, index, 0, 0.)? }.integer as u64;
        let colors = unsafe { invoke(context, call, 14, index, 0, 0.)? }.integer as u64;
        if styles as u32 != (styles >> 32) as u32 || colors as u32 != (colors >> 32) as u32 {
            dynamic = true;
            break;
        }
    }
    unsafe {
        set_integer(context, call, 25, dynamic as isize)?;
    }
    let mut fore = false;
    for index in 0..indicators {
        let styles = unsafe { invoke(context, call, 13, index, 0, 0.)? }.integer as u64;
        if matches!(styles as u32, 17 | 23) || matches!((styles >> 32) as u32, 17 | 23) {
            fore = true;
            break;
        }
    }
    unsafe {
        set_integer(context, call, 26, fore as isize)?;
        set_number(context, call, 0, 1.)?;
        set_number(context, call, 1, 1.)?;
        max_ascent(context, call)?;
    }
    let ascent = maximum(
        1.,
        unsafe { number(context, call, 0)? } + unsafe { integer(context, call, 15)? } as f64,
    );
    unsafe {
        set_number(context, call, 0, ascent)?;
    }
    let descent = maximum(
        0.,
        unsafe { number(context, call, 1)? } + unsafe { integer(context, call, 16)? } as f64,
    );
    unsafe {
        set_number(context, call, 1, descent)?;
    }
    let height = unsafe { lround(ascent + descent) } as i32;
    let overlap = (height / 10).max(2).min(height);
    unsafe {
        set_integer(context, call, 7, height as isize)?;
        set_integer(context, call, 30, overlap as isize)?;
    }
    let mut protected = false;
    for index in 0..count {
        if unsafe { invoke(context, call, 9, index, 0, 0.)? }.integer & 3 != 3 {
            protected = true;
            break;
        }
    }
    unsafe {
        set_integer(context, call, 27, protected as isize)?;
    }
    let mut force = false;
    for index in 0..count {
        if unsafe { invoke(context, call, 9, index, 0, 0.)? }.integer >> 2 != 0 {
            force = true;
            break;
        }
    }
    unsafe {
        set_integer(context, call, 28, force as isize)?;
    }
    let average = unsafe { invoke(context, call, 11, 32, 0, 0.)? }.real;
    let space = unsafe { invoke(context, call, 12, 32, 0, 0.)? }.real;
    unsafe {
        set_number(context, call, 2, average)?;
        set_number(context, call, 3, space)?;
        set_number(context, call, 4, space * tabs as f64)?;
        set_number(context, call, 5, 0.)?;
    }
    if unsafe { integer(context, call, 17)? } >= 32 {
        let width = unsafe { invoke(context, call, 35, 0, 0, 0.)? }.real;
        unsafe {
            set_number(context, call, 5, width)?;
        }
    }
    unsafe {
        masks(context, call)?;
    }
    let start = if unsafe { integer(context, call, 4)? } != 0 {
        unsafe { integer(context, call, 6)? }
    } else {
        unsafe { integer(context, call, 5)? }
    };
    unsafe {
        set_integer(context, call, 24, start)?;
    }
    Ok(())
}

unsafe fn run(
    context: *mut c_void,
    operation: u32,
    first: isize,
    second: isize,
    call: Call,
    input: Value,
) -> Result<Value, ()> {
    let mut result = Value::default();
    match operation {
        0 => unsafe { masks(context, call)? },
        1 => unsafe { refresh(context, call, first)? },
        2 => {
            for index in 0..unsafe { integer(context, call, 2)? } as usize {
                if index != 32 {
                    unsafe {
                        invoke(context, call, 25, index, 0, 0.)?;
                    }
                }
            }
            unsafe {
                invoke(context, call, 36, 0, 0, 0.)?;
            }
        }
        3 => {
            let mut x = if unsafe { integer(context, call, 4)? } != 0 {
                0.
            } else {
                -(unsafe { integer(context, call, 6)? } as f64)
            };
            result.integer = -1;
            for index in 0..unsafe { integer(context, call, 0)? } as usize {
                let width = unsafe { invoke(context, call, 4, index, 0, 0.)? }.real;
                if input.real >= x && input.real < x + width {
                    result.integer = index as isize;
                    break;
                }
                x += width;
            }
        }
        4 => {
            let mut height = 0_i32;
            unsafe {
                set_integer(context, call, 29, 0)?;
            }
            for index in 0..unsafe { integer(context, call, 1)? } as usize {
                let kind = unsafe { invoke(context, call, 5, index, 0, 0.)? }.integer;
                match kind {
                    25 | 30 => {
                        let own =
                            unsafe { invoke(context, call, 8, index, kind, 0.)? }.integer as i32;
                        if own > height {
                            height = own;
                        }
                    }
                    33 => height = (unsafe { integer(context, call, 7)? } as i32).wrapping_add(2),
                    _ => {}
                }
                unsafe {
                    set_integer(context, call, 29, height as isize)?;
                }
            }
        }
        5 => {
            result.integer = (unsafe { integer(context, call, 8)? })
                .max(1)
                .min(unsafe { integer(context, call, 7)? } / 3);
        }
        6 => {
            if unsafe { integer(context, call, 8)? } != 0
                && (first != 0 || unsafe { integer(context, call, 9)? } != 0)
                && has(unsafe { element(context, call, 50)? })
                    && unsafe { integer(context, call, 10)? } == 0
                    && second != 0
                {
                    result.integer = 1;
                }
        }
        7 => {
            let mut selected = 0;
            if unsafe { integer(context, call, 8)? } == 0
                && (second & 1 != 0 || unsafe { integer(context, call, 9)? } != 0)
                && unsafe { integer(context, call, 10)? } == 0
                && second & 2 != 0
            {
                selected = unsafe { element(context, call, 50)? };
            }
            if !has(selected) && first != 0 {
                let mut marks = first as i32;
                for index in 0..32 {
                    if marks == 0 {
                        break;
                    }
                    if marks & 1 != 0
                        && unsafe { invoke(context, call, 5, index, 0, 0.)? }.integer == 22
                        && unsafe { invoke(context, call, 6, index, 0, 0.)? }.integer == 0
                    {
                        selected = present(
                            unsafe { invoke(context, call, 7, index, 0, 0.)? }.integer as u32,
                        );
                    }
                    marks >>= 1;
                }
            }
            if !has(selected) {
                let mask = unsafe { integer(context, call, 13)? } as i32;
                if mask != 0 {
                    let mut marks = first as i32 & mask;
                    for index in 0..32 {
                        if marks == 0 {
                            break;
                        }
                        if marks & 1 != 0
                            && unsafe { invoke(context, call, 6, index, 0, 0.)? }.integer == 0
                        {
                            selected = present(
                                unsafe { invoke(context, call, 7, index, 0, 0.)? }.integer as u32,
                            );
                        }
                        marks >>= 1;
                    }
                }
            }
            result.integer = if has(selected) {
                present(color(selected) | 0xff000000)
            } else {
                0
            };
        }
        8 => result.integer = isize::from(unsafe { integer(context, call, 11)? } == 0),
        9 => {
            for element in [10, 12, 14, 16, 18] {
                if has(unsafe { invoke(context, call, 15, element, 0, 0.)? }.integer) {
                    result.integer = 1;
                    break;
                }
            }
        }
        10 => {
            if unsafe { integer(context, call, 12)? } != 0 {
                result.integer =
                    isize::from(has(unsafe { invoke(context, call, 15, 61, 0, 0.)? }.integer));
            }
        }
        11 => {
            let whitespace = unsafe { integer(context, call, 12)? };
            result.integer = isize::from(
                (first == 0 && whitespace == 2)
                    || (first != 0 && whitespace == 3)
                    || whitespace == 1,
            );
        }
        12 => {
            let value = unsafe { element(context, call, 60)? };
            result.integer = if has(value) {
                color(value) as isize
            } else {
                unsafe { invoke(context, call, 38, 32, 0, 0.)? }.integer
            };
        }
        13 => {
            let (mut low, mut high) = (
                0,
                unsafe { invoke(context, call, 22, 0, 0, 0.)? }.integer as usize,
            );
            while low < high {
                let middle = low + (high - low) / 2;
                if first < unsafe { invoke(context, call, 21, middle, 0, 0.)? }.integer {
                    high = middle;
                } else {
                    low = middle + 1;
                }
            }
            unsafe {
                invoke(context, call, 23, low, first, second as u32 as f64)?;
            }
        }
        14 => result.integer = unsafe { element(context, call, first as usize)? },
        15 => {
            let value = unsafe { element(context, call, first as usize)? };
            result.integer = if has(value) {
                color(value) as isize
            } else {
                0xff000000_u32 as isize
            };
        }
        16 => {
            let value = unsafe { invoke(context, call, 15, first as usize, 0, 0.)? }.integer;
            result.integer = isize::from(has(value));
            unsafe {
                invoke(context, call, 18, first as usize, 0, 0.)?;
            }
        }
        17 | 22 => {
            let read = if operation == 17 { 15 } else { 16 };
            let write = if operation == 17 { 17 } else { 19 };
            let current = unsafe { invoke(context, call, read, first as usize, 0, 0.)? }.integer;
            result.integer = isize::from(
                current & EXISTS == 0 || (has(current) && color(current) != second as u32),
            );
            unsafe {
                invoke(context, call, write, first as usize, second, 0.)?;
            }
        }
        19 | 20 => {
            let current = unsafe { element(context, call, first as usize)? };
            let bits = if has(current) { color(current) } else { 0 };
            let value = if operation == 19 {
                (second as u32 & 0x00ffffff) | (bits & 0xff000000)
            } else {
                (bits & 0xffffff) | ((second as u32).min(255) << 24)
            };
            unsafe {
                invoke(context, call, 17, first as usize, value as isize, 0.)?;
            }
        }
        21 => {
            result.integer = isize::from(has(unsafe {
                invoke(context, call, 15, first as usize, 0, 0.)?
            }
            .integer))
        }
        23 => {
            let old = unsafe { integer(context, call, 2)? } as usize;
            unsafe {
                invoke(context, call, 24, first as usize, 0, 0.)?;
            }
            let new = unsafe { integer(context, call, 2)? } as usize;
            if new > 32 {
                for index in old..new {
                    if index != 32 {
                        unsafe {
                            invoke(context, call, 25, index, 0, 0.)?;
                        }
                    }
                }
            }
        }
        24 => {
            for index in 0..unsafe { integer(context, call, 2)? } as usize {
                unsafe {
                    invoke(context, call, 37, index, 0, 0.)?;
                }
            }
        }
        25 => unsafe { max_ascent(context, call)? },
        26 => {
            if unsafe { invoke(context, call, 39, 0, 0, 0.)? }.integer != 0
                && unsafe { invoke(context, call, 30, 0, 0, 0.)? }.integer == 0
            {
                unsafe {
                    invoke(context, call, 31, 0, 0, 0.)?;
                }
            }
        }
        27 => {
            if unsafe { invoke(context, call, 39, 0, 0, 0.)? }.integer == 0 {
                unsafe {
                    invoke(context, call, 32, 0, 0, 0.)?;
                }
            } else {
                unsafe {
                    invoke(context, call, 30, 0, 0, 0.)?;
                }
            }
        }
        28 => {
            result.integer = isize::from(
                unsafe { invoke(context, call, 20, first as usize, 0, 0.)? }.integer != 0,
            )
        }
        _ => return Err(()),
    }
    Ok(result)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_view_style_run(
    context: *mut c_void,
    operation: u32,
    first: isize,
    second: isize,
    call: Call,
    result: *mut Value,
) -> bool {
    let input = unsafe { *result };
    match unsafe { run(context, operation, first, second, call, input) } {
        Ok(value) => {
            unsafe { *result = value };
            true
        }
        Err(()) => false,
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_view_style_scalar(operation: u32, first: isize, second: isize) -> isize {
    match operation {
        0 => isize::from(first != second),
        1 => isize::from(first & 0xfe000000 != 0),
        2 => {
            if first != 0 {
                0
            } else {
                second
            }
        }
        3 => isize::from((first as usize) < (second as usize)),
        4 => isize::from((first as usize) >= (second as usize)),
        5 => first.wrapping_add(1),
        6 => (first as i32).wrapping_add(second as i32) as isize,
        7 => first as u32 as isize | 0xff000000_u32 as isize,
        8 => isize::from(first != 0),
        _ => 0,
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_view_font_realise(
    context: *mut c_void,
    size: i32,
    zoom: i32,
    monospace: bool,
    call: Call,
) -> bool {
    let result = (|| -> Result<(), ()> {
        let size = size.wrapping_add(zoom.wrapping_mul(100)).max(100);
        unsafe {
            invoke(context, call, 0, 0, size as isize, 0.)?;
        }
        let device = unsafe { invoke(context, call, 1, 0, size as isize, 0.)? }.integer as f32;
        unsafe {
            invoke(context, call, 2, 0, 0, (device / 100_f32) as f64)?;
        }
        let ascent = unsafe { invoke(context, call, 3, 0, 0, 0.)? }.real;
        unsafe {
            invoke(context, call, 4, 0, 0, ascent.floor())?;
        }
        let descent = unsafe { invoke(context, call, 5, 0, 0, 0.)? }.real;
        unsafe {
            invoke(context, call, 6, 0, 0, descent.floor())?;
        }
        let leading = unsafe { invoke(context, call, 7, 0, 0, 0.)? }.real;
        unsafe {
            invoke(context, call, 8, 0, 0, ascent - leading)?;
        }
        let average = unsafe { invoke(context, call, 9, 0, 0, 0.)? }.real;
        unsafe {
            invoke(context, call, 10, 0, 0, average)?;
        }
        let space = unsafe { invoke(context, call, 11, 0, 0, 0.)? }.real;
        unsafe {
            invoke(context, call, 12, 0, 0, space)?;
        }
        if monospace {
            let mut positions = [0_f64; 99];
            let mut output = Value {
                integer: positions.len() as isize,
                real: 0.,
                data: positions.as_mut_ptr().cast(),
            };
            if !unsafe { call(context, 13, 0, &mut output) } {
                return Err(());
            }
            let mut previous = positions[0];
            let (mut min, mut max) = (previous, previous);
            for position in &positions[1..] {
                let width = *position - previous;
                previous = *position;
                if max < width {
                    max = width;
                }
                if width < min {
                    min = width;
                }
            }
            let equal = max - min < 0.000001 * min;
            unsafe {
                invoke(context, call, 14, 0, equal as isize, 0.)?;
                invoke(context, call, 15, 0, 0, min)?;
            }
        } else {
            unsafe {
                invoke(context, call, 14, 0, 0, 0.)?;
            }
        }
        Ok(())
    })();
    result.is_ok()
}
