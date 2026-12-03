//! ScintillaBase completion insertion/acceptance control flow. Native callbacks bind typed
//! editor/window operations and contain exceptions before returning to Rust.
use std::ffi::c_void;
type Callback = unsafe extern "C" fn(*mut c_void, u32, isize, isize, *mut isize) -> bool;

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scintilla_base_extra_policy(
    context: *mut c_void,
    callback: Callback,
    kind: u32,
    parameter: isize,
) -> isize {
    let call = |operation, first, second| {
        let mut result = 0;
        if unsafe { callback(context, operation, first, second, &mut result) } {
            Some(result)
        } else {
            None
        }
    };
    let run = || -> Option<isize> {
        match kind {
            6 => {
                let mode = call(0, 0, 0)?;
                let remove = call(1, 0, 0)?;
                if mode == 0 {
                    call(2, parameter, remove)?;
                    let inserted = call(3, parameter, 0)?;
                    call(4, parameter.wrapping_add(inserted), 0)?;
                } else {
                    let mut index = 0;
                    while index < call(5, 0, 0)? {
                        if call(6, index, 0)? == 0 {
                            let mut position = call(7, index, 0)?;
                            if position.wrapping_sub(remove) >= 0 {
                                position = position.wrapping_sub(remove);
                                call(2, position, remove)?;
                            }
                            let inserted = call(3, position, 0)?;
                            if inserted > 0 {
                                call(8, index, position.wrapping_add(inserted))?;
                            }
                            call(9, index, 0)?;
                        }
                        index += 1;
                    }
                }
                Some(0)
            }
            7 => {
                let item = call(0, 0, 0)?;
                if item == -1 {
                    call(1, 0, 0)?;
                    return Some(0);
                }
                call(2, item, 0)?;
                call(3, 0, 0)?;
                let user_list = call(4, 0, 0)? > 0;
                let first = call(5, 0, 0)?.wrapping_sub(call(6, 0, 0)?);
                call(if user_list { 8 } else { 7 }, first, 0)?;
                if call(9, 0, 0)? == 0 {
                    return Some(0);
                }
                call(10, 0, 0)?;
                if call(4, 0, 0)? > 0 {
                    return Some(0);
                }
                let mut end = call(11, 0, 0)?;
                if call(12, 0, 0)? != 0 {
                    end = call(13, end, 0)?;
                }
                if end < first {
                    return Some(0);
                }
                call(14, first, end.wrapping_sub(first))?;
                call(15, 0, 0)?;
                call(16, first, 0)
            }
            8 => {
                if call(0, 0, 0)? != 0 {
                    let item = call(1, 0, 0)?;
                    if item != -1 {
                        let length = call(2, item, 0)?;
                        if parameter != 0 {
                            call(3, 0, 0)?;
                        }
                        return Some(length);
                    }
                }
                if parameter != 0 {
                    call(4, 0, 0)?;
                }
                Some(0)
            }
            9 => {
                if call(0, 0, 0)? != 0 {
                    call(1, 0, 0)
                } else {
                    Some(-1)
                }
            }
            _ => Some(0),
        }
    };
    run().unwrap_or(0)
}
