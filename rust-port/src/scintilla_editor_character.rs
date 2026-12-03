//! Character insertion over stable selection handles, with deferred notifications.
use std::ffi::c_void;
#[path = "scintilla_editor_sort.rs"]
mod native_sort;
use crate::scintilla_editor_navigation::{Position, Range};
pub type Callback =
    unsafe extern "C" fn(*mut c_void, u32, isize, isize, *mut Range, *mut isize) -> bool;
pub type Macro = unsafe extern "C" fn(*mut c_void, *const u8, usize) -> bool;
unsafe extern "C" {
    fn notex_scintilla_utf32_from_utf8(
        text: *const u8,
        length: usize,
        output: *mut u32,
        capacity: usize,
    ) -> usize;
}
struct Editor {
    context: *mut c_void,
    callback: Callback,
    macro_record: Macro,
}
impl Editor {
    fn call(&self, op: u32, a: isize, b: isize, range: &mut Range) -> Result<isize, ()> {
        let mut out = 0;
        if unsafe { (self.callback)(self.context, op, a, b, range, &mut out) } {
            Ok(out)
        } else {
            Err(())
        }
    }
    fn q(&self, op: u32, a: isize, b: isize) -> Result<isize, ()> {
        self.call(op, a, b, &mut Range::default())
    }
    fn get(&self, handle: isize) -> Result<Range, ()> {
        let mut range = Range::default();
        self.call(7, handle, 0, &mut range)?;
        Ok(range)
    }
    fn insert(&self, bytes: &[u8], source: i32) -> Result<(), ()> {
        if bytes.is_empty() {
            return Ok(());
        }
        self.q(0, 0, 0)?;
        let mut wrapped = false;
        let grouped = self.q(1, 0, 0)? > 1 || self.q(2, 0, 0)? == 0 || self.q(3, 0, 0)? != 0;
        self.q(4, isize::from(grouped), 0)?;
        let mut handles = Vec::new();
        let mut index = 0;
        while index < self.q(1, 0, 0)? {
            let handle = self.q(6, index, 0)?;
            let range = self.get(handle)?;
            handles.push((range.caret, range.anchor, handle));
            index += 1;
        }
        native_sort::sort(&mut handles, |a, b| (a.0, a.1) < (b.0, b.1));
        for (_, _, handle) in handles.into_iter().rev() {
            if self.q(9, handle, 0)? != 0 {
                continue;
            }
            let range = self.get(handle)?;
            if range.caret != range.anchor {
                self.q(10, handle, 0)?;
            } else if self.q(3, 0, 0)? != 0 {
                let range = self.get(handle)?;
                let position = range.caret.min(range.anchor).position;
                if position < self.q(11, 0, 0)? && self.q(12, position, 0)? == 0 {
                    self.q(13, position, 0)?;
                    self.q(14, handle, 0)?;
                }
            }
            let range = self.get(handle)?;
            let first = range.caret.min(range.anchor);
            let mut insertion = Range {
                caret: first,
                anchor: first,
            };
            self.call(15, 0, 0, &mut insertion)?;
            let inserted = self.q(16, insertion.caret.position, 0)?;
            if inserted > 0 {
                let caret = Position {
                    position: insertion.caret.position + inserted,
                    virtual_space: 0,
                };
                let mut range = Range {
                    caret,
                    anchor: caret,
                };
                self.call(8, handle, 0, &mut range)?;
            }
            self.q(14, handle, 0)?;
            if self.q(17, 0, 0)? != 0 {
                self.q(18, 0, 0)?;
                if self.q(19, 0, 0)? != 0 {
                    let line = self.q(20, insertion.caret.position, 0)?;
                    if self.q(21, line, 0)? != 0 {
                        wrapped = true;
                    }
                }
                self.q(22, 0, 0)?;
            }
        }
        self.q(23, 0, 0)?;
        self.q(5, 0, 0)?;
        if wrapped {
            self.q(24, 0, 0)?;
            self.q(25, 0, 0)?;
            self.q(26, 0, 0)?;
        }
        self.q(27, 0, 0)?;
        self.q(28, 0, 0)?;
        if self.q(29, 0, 0)? == 0
            || self.q(29, 0, 0)? == 2 && !bytes.iter().all(|ch| matches!(ch, b' ' | b'\t'))
        {
            self.q(30, 0, 0)?;
        }
        let mut character = u32::from(bytes[0]);
        if self.q(31, 0, 0)? != 65001 {
            if bytes.len() > 1 {
                character = (character << 8) | u32::from(bytes[1]);
            }
        } else if character >= 0xc0 && bytes.len() > 1 {
            character = 0;
            unsafe {
                notex_scintilla_utf32_from_utf8(bytes.as_ptr(), bytes.len(), &mut character, 1)
            };
        }
        self.q(32, character as i32 as isize, source as isize)?;
        if self.q(33, 0, 0)? != 0 && source != 1 {
            let mut copy = bytes.to_vec();
            copy.push(0);
            if !unsafe { (self.macro_record)(self.context, copy.as_ptr(), bytes.len()) } {
                return Err(());
            }
        }
        Ok(())
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_insert_character(
    context: *mut c_void,
    text: *const u8,
    length: usize,
    source: i32,
    callback: Callback,
    macro_record: Macro,
) {
    let input = if length == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(text, length) }
    };
    let editor = Editor {
        context,
        callback,
        macro_record,
    };
    let _ = editor.insert(input, source);
}
