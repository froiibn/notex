//! ScintillaBase completion/input control flow. Native callbacks bind typed
//! editor/window operations and contain exceptions before returning to Rust.
use std::ffi::c_void;
type Callback = unsafe extern "C" fn(*mut c_void, u32, isize, isize, *mut isize) -> bool;

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scintilla_base_policy(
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
            0 => {
                if call(0, 0, 0)? != 0 {
                    match parameter {
                        2300 => {
                            call(2, 1, 0)?;
                            return Some(0);
                        }
                        2302 => {
                            call(2, -1, 0)?;
                            return Some(0);
                        }
                        2322 | 2320 => {
                            let rows = call(1, 0, 0)?;
                            call(
                                2,
                                if parameter == 2322 {
                                    rows
                                } else {
                                    rows.wrapping_neg()
                                },
                                0,
                            )?;
                            return Some(0);
                        }
                        2331 | 2314 => {
                            call(2, if parameter == 2331 { -5000 } else { 5000 }, 0)?;
                            return Some(0);
                        }
                        2326 | 2344 => {
                            call(3, isize::from(parameter == 2326), 0)?;
                            call(4, 0, 0)?;
                            call(5, 0, 0)?;
                            return Some(0);
                        }
                        2327 | 2329 => {
                            call(6, if parameter == 2327 { 3 } else { 4 }, 0)?;
                            return Some(0);
                        }
                        _ => {
                            call(7, 0, 0)?;
                        }
                    }
                }
                if call(8, 0, 0)? != 0 {
                    if !matches!(parameter, 2304 | 2305 | 2306 | 2307 | 2324 | 2326 | 2344) {
                        call(9, 0, 0)?;
                    }
                    if matches!(parameter, 2326 | 2344) && call(10, 0, 0)? <= call(11, 0, 0)? {
                        call(9, 0, 0)?;
                    }
                }
                call(12, parameter, 0)
            }
            1 => {
                let active = call(0, 0, 0)? != 0;
                let fill = active && call(1, 0, 0)? != 0;
                if !fill {
                    call(2, 0, 0)?;
                }
                if active && call(0, 0, 0)? != 0 {
                    call(3, 0, 0)?;
                    if fill {
                        call(2, 0, 0)?;
                    }
                }
                Some(0)
            }
            2 => {
                if call(0, 0, 0)? != 0 {
                    call(1, 0, 0)?;
                }
                call(2, 0, 0)
            }
            3 => {
                if call(0, 0, 0)? != 0 {
                    call(2, 0, 0)?;
                } else if call(1, 0, 0)? != 0 {
                    call(3, 0, 0)?;
                } else {
                    call(4, 0, 0)?;
                }
                Some(0)
            }
            4 => {
                let caret = call(0, 0, 0)?;
                let start = call(1, 0, 0)?;
                let length = call(2, 0, 0)?;
                if caret < start.wrapping_sub(length)
                    || (call(3, 0, 0)? != 0 && call(0, 0, 0)? <= call(1, 0, 0)?)
                {
                    call(4, 0, 0)?;
                } else {
                    call(5, 0, 0)?;
                }
                call(6, 0, 0)
            }
            5 => {
                if call(0, 0, 0)? != 0 {
                    return Some(0);
                }
                let start = call(1, 0, 0)?.wrapping_sub(call(2, 0, 0)?);
                let end = call(3, 0, 0)?;
                call(4, start, end)?;
                call(5, 0, 0)
            }
            _ => Some(0),
        }
    };
    run().unwrap_or(0)
}
