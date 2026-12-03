//! Scintilla search-message policy and the default ASCII case mapper.
use crate::scintilla_editor_navigation::Range;
use std::ffi::c_void;
#[allow(dead_code, non_upper_case_globals)]
mod message {
    include!(concat!(env!("OUT_DIR"), "/notex_editor_messages.rs"));
}
#[repr(C)]
pub struct Frame {
    pub range: Range,
    pub text: *const u8,
    pub length: usize,
    pub regex_error: bool,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            range: Range::default(),
            text: std::ptr::null(),
            length: 0,
            regex_error: false,
        }
    }
}
pub type Callback =
    unsafe extern "C" fn(*mut c_void, u32, isize, isize, *mut Frame, *mut isize) -> bool;
enum Failure {
    Native,
    Regex,
}
struct Editor {
    context: *mut c_void,
    callback: Callback,
    frame: Frame,
}
impl Editor {
    fn q(&mut self, op: u32, a: isize, b: isize) -> Result<isize, Failure> {
        let mut out = 0;
        if !unsafe { (self.callback)(self.context, op, a, b, &mut self.frame, &mut out) } {
            return Err(Failure::Native);
        }
        if self.frame.regex_error {
            return Err(Failure::Regex);
        }
        Ok(out)
    }
    fn find(&mut self, kind: u32, message: i32) -> Result<isize, Failure> {
        let length = self.q(0, 0, 0)?;
        if self.q(1, 0, 0)? == 0 {
            self.q(2, 0, 0)?;
        }
        self.q(3, 0, 0)?;
        let (start, end) = if kind == 2 {
            let end = if message == message::SearchNext {
                self.q(6, 0, 0)?
            } else {
                0
            };
            (self.q(7, 0, 0)?, end)
        } else {
            self.q(4, 0, 0)?;
            (
                self.frame.range.caret.position,
                self.frame.range.anchor.position,
            )
        };
        self.frame.length = length as usize;
        let found = self.q(5, start, end)?;
        if kind == 2 {
            self.q(10, 0, 0)?;
            if found != -1 {
                self.q(12, found, found + self.frame.length as isize)?;
            }
        } else {
            if found != -1 {
                self.q(
                    if kind == 3 { 9 } else { 8 },
                    found,
                    found + self.frame.length as isize,
                )?;
            }
            self.q(10, 0, 0)?;
        }
        Ok(found)
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_search_find(
    context: *mut c_void,
    kind: u32,
    message: i32,
    callback: Callback,
) -> isize {
    let mut e = Editor {
        context,
        callback,
        frame: Frame::default(),
    };
    match e.find(kind, message) {
        Ok(position) => position,
        Err(Failure::Native) => -1,
        Err(Failure::Regex) => {
            e.frame.regex_error = false;
            let _ = e.q(11, 0, 0);
            -1
        }
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_case_map(text: *mut u8, length: usize, mapping: i32) {
    let text = if length == 0 {
        &mut []
    } else {
        unsafe { std::slice::from_raw_parts_mut(text, length) }
    };
    for byte in text {
        if mapping == 1 && byte.is_ascii_lowercase() {
            *byte -= 32;
        } else if mapping == 2 && byte.is_ascii_uppercase() {
            *byte += 32;
        }
    }
}
