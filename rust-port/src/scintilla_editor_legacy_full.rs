//! Full controllers for the former partially migrated editing commands.
#![allow(non_upper_case_globals)]
use crate::scintilla_editor_navigation::{Position, Range};
use std::ffi::c_void;
#[allow(dead_code)]
mod message {
    include!(concat!(env!("OUT_DIR"), "/notex_editor_messages.rs"));
}
#[repr(C)]
pub struct Frame {
    pub range: Range,
    pub first: *const u8,
    pub first_len: usize,
    pub second: *const u8,
    pub second_len: usize,
    pub x: f64,
    pub y: f64,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            range: Range::default(),
            first: std::ptr::null(),
            first_len: 0,
            second: std::ptr::null(),
            second_len: 0,
            x: 0.0,
            y: 0.0,
        }
    }
}
pub type Callback =
    unsafe extern "C" fn(*mut c_void, u32, isize, isize, *mut Frame, *mut isize) -> bool;
pub type Insert = unsafe extern "C" fn(*mut c_void, isize, *const u8, usize, *mut isize) -> bool;
struct Editor {
    context: *mut c_void,
    callback: Callback,
    insert: Insert,
}
impl Editor {
    fn call(&self, op: u32, a: isize, b: isize, frame: &mut Frame) -> Result<isize, ()> {
        let mut out = 0;
        if unsafe { (self.callback)(self.context, op, a, b, frame, &mut out) } {
            Ok(out)
        } else {
            Err(())
        }
    }
    fn q(&self, op: u32, a: isize, b: isize) -> Result<isize, ()> {
        self.call(op, a, b, &mut Frame::default())
    }
    fn get(&self, index: isize) -> Result<Range, ()> {
        let mut f = Frame::default();
        self.call(1, index, 0, &mut f)?;
        Ok(f.range)
    }
    fn set(&self, index: isize, range: Range) -> Result<(), ()> {
        let mut f = Frame {
            range,
            ..Frame::default()
        };
        self.call(2, index, 0, &mut f)?;
        Ok(())
    }
    fn insert(&self, at: isize, pointer: *const u8, len: usize) -> Result<isize, ()> {
        let mut out = 0;
        if unsafe { (self.insert)(self.context, at, pointer, len, &mut out) } {
            Ok(out)
        } else {
            Err(())
        }
    }
    fn buffers(&self) -> Result<Frame, ()> {
        let mut f = Frame::default();
        self.call(24, 0, 0, &mut f)?;
        Ok(f)
    }
    fn case(&self, mapping: isize) -> Result<(), ()> {
        self.q(0, 1, 0)?;
        let mut index = 0;
        while index < self.q(3, 0, 0)? {
            let mut current = self.get(index)?;
            let mut plain = current;
            plain.caret.virtual_space = 0;
            plain.anchor.virtual_space = 0;
            let start = plain.caret.min(plain.anchor).position;
            let end = plain.caret.max(plain.anchor).position;
            let mut f = Frame {
                range: plain,
                ..Frame::default()
            };
            if end > start && self.call(8, 0, 0, &mut f)? == 0 {
                self.q(22, start, end)?;
                self.q(23, mapping, 0)?;
                let f = self.buffers()?;
                let original = unsafe { std::slice::from_raw_parts(f.first, f.first_len) };
                let mapped = unsafe { std::slice::from_raw_parts(f.second, f.second_len) };
                if original != mapped {
                    let mut prefix = 0;
                    while prefix < original.len()
                        && prefix < mapped.len()
                        && original[prefix] == mapped[prefix]
                    {
                        prefix += 1;
                    }
                    let mut old_end = original.len();
                    let mut new_end = mapped.len();
                    while old_end > prefix
                        && new_end > prefix
                        && original[old_end - 1] == mapped[new_end - 1]
                    {
                        old_end -= 1;
                        new_end -= 1;
                    }
                    let position = start + prefix as isize;
                    let deleted = old_end - prefix;
                    self.q(7, position, deleted as isize)?;
                    let inserted =
                        self.insert(position, unsafe { f.second.add(prefix) }, new_end - prefix)?;
                    let diff = inserted - deleted as isize;
                    if diff != 0 {
                        if current.anchor > current.caret {
                            current.anchor.position += diff;
                        } else {
                            current.caret.position += diff;
                        }
                    }
                    self.set(index, current)?;
                }
                self.q(18, 0, 0)?;
            }
            index += 1;
        }
        Ok(())
    }
    fn transpose(&self) -> Result<(), ()> {
        let line = self.q(4, self.q(21, 0, 0)?, 0)?;
        if line > 0 {
            self.q(0, 1, 0)?;
            let previous = self.q(5, line - 1, 0)?;
            let end = self.q(6, line - 1, 0)?;
            self.q(22, previous, end)?;
            let mut current = self.q(5, line, 0)?;
            let end = self.q(6, line, 0)?;
            self.q(25, current, end)?;
            let f = self.buffers()?;
            self.q(7, current, f.second_len as isize)?;
            self.q(7, previous, f.first_len as isize)?;
            current -= f.first_len as isize;
            current += self.insert(previous, f.second, f.second_len)?;
            self.insert(current, f.first, f.first_len)?;
            self.q(17, current, 0)?;
        }
        Ok(())
    }
    fn reverse(&self) -> Result<(), ()> {
        let start = self.get(-1)?.caret.min(self.get(-1)?.anchor).position;
        let first = self.q(4, start, 0)?;
        let range = self.get(-1)?;
        let last = self.q(4, range.caret.max(range.anchor).position - 1, 0)?;
        let diff = last - first;
        if diff <= 0 {
            return Ok(());
        }
        self.q(0, 1, 0)?;
        let mut i = (diff + 1) / 2 - 1;
        while i >= 0 {
            let line2 = last - i;
            let line1 = first + i;
            let mut start2 = self.q(5, line2, 0)?;
            let start1 = self.q(5, line1, 0)?;
            let end2 = self.q(6, line2, 0)?;
            self.q(22, start2, end2)?;
            let end1 = self.q(6, line1, 0)?;
            self.q(25, start1, end1)?;
            let f = self.buffers()?;
            self.q(7, start2, f.first_len as isize)?;
            self.q(7, start1, f.second_len as isize)?;
            start2 -= f.second_len as isize;
            self.insert(start2, f.second, f.second_len)?;
            self.insert(start1, f.first, f.first_len)?;
            self.q(18, 0, 0)?;
            i -= 1;
        }
        self.q(20, first, last + 1)?;
        Ok(())
    }
    fn delete(&self, message: isize) -> Result<(), ()> {
        use message::*;
        let left = message == DelWordLeft as isize || message == DelLineLeft as isize;
        if self.q(12, 0, 0)? == 0 {
            self.q(13, 0, 0)?;
            self.q(11, 0, 0)?;
        }
        let grouped = self.q(3, 0, 0)? > 1 || !left;
        self.q(0, isize::from(grouped), 0)?;
        let mut index = 0;
        while index < self.q(3, 0, 0)? {
            if left {
                self.q(10, index, 0)?;
            } else {
                let mut f = Frame {
                    range: self.get(index)?,
                    ..Frame::default()
                };
                let at = self.call(9, index, 0, &mut f)?;
                let p = Position {
                    position: at,
                    virtual_space: 0,
                };
                self.set(
                    index,
                    Range {
                        caret: p,
                        anchor: p,
                    },
                )?;
            }
            let caret = self.get(index)?.caret.position;
            let (start, end) = match message as i32 {
                DelWordLeft => (self.q(19, caret, 0)?, caret),
                DelWordRight => (caret, self.q(19, caret, 1)?),
                DelWordRightEnd => (caret, self.q(19, caret, 2)?),
                DelLineLeft => (self.q(19, caret, 3)?, caret),
                DelLineRight => (caret, self.q(19, caret, 4)?),
                _ => (0, 0),
            };
            if self.q(26, start, end)? == 0 {
                self.q(7, start, end - start)?;
            }
            index += 1;
        }
        self.q(14, 0, 0)?;
        self.q(15, 0, 0)?;
        self.q(13, 0, 0)?;
        self.q(16, 0, 0)?;
        Ok(())
    }
    fn move_lines(&self, delta: isize) -> Result<(), ()> {
        if self.q(40, 0, 0)? != 0 {
            let mut f = Frame::default();
            self.call(41, 0, 0, &mut f)?;
            self.q(42, 0, 0)?;
            self.call(43, 0, 0, &mut f)?;
        }
        let mut start = self.q(27, 0, 0)?;
        let first = self.q(4, start, 0)?;
        start = self.q(5, first, 0)?;
        let mut end = self.q(28, 0, 0)?;
        let mut last = self.q(4, end, 0)?;
        let last_start = self.q(5, last, 0)?;
        let mut append = false;
        if end > last_start || start == end {
            end = self.q(5, last + 1, 0)?;
            append = end == self.q(29, 0, 0)? && self.q(4, end, 0)? == last;
            last = self.q(4, end, 0)?;
        }
        let empty = self.q(5, last, 0)? == self.q(29, 0, 0)?;
        if start == 0 && delta < 0
            || end == self.q(29, 0, 0)? && delta > 0 && !empty
            || start == end && !(delta < 0 && empty && end == self.q(29, 0, 0)?)
        {
            return Ok(());
        }
        self.q(0, 1, 0)?;
        if delta > 0 && end == self.q(5, self.q(32, 0, 0)? - 1, 0)? {
            let before = self.q(36, end - 1, -1)?;
            self.q(33, before, end)?;
            self.q(34, 0, 0)?;
            end = self.q(35, 0, 0)?;
        }
        self.q(33, start, end)?;
        self.q(22, start, end)?;
        let mut f = Frame::default();
        self.call(37, 0, 0, &mut f)?;
        let current_line = self.call(38, 0, 0, &mut f)?;
        if append {
            let before = self.q(36, start - 1, -1)?;
            self.q(33, before, end)?;
        }
        self.q(34, 0, 0)?;
        self.q(30, 0, 0)?;
        let mut eol = Frame::default();
        self.call(31, 0, 0, &mut eol)?;
        if current_line + delta >= self.q(32, 0, 0)? {
            let end = self.q(29, 0, 0)?;
            self.insert(end, eol.second, eol.second_len)?;
        }
        self.q(39, current_line + delta, 0)?;
        let text = self.buffers()?;
        let at = self.q(35, 0, 0)?;
        let mut length = self.insert(at, text.first, text.first_len)?;
        if append {
            let at = self.q(35, 0, 0)? + length;
            length += self.insert(at, eol.second, eol.second_len)?;
        }
        self.q(44, length, 0)?;
        Ok(())
    }
    fn split(&self, mut width: isize) -> Result<(), ()> {
        if self.q(50, 0, 0)? == 0 {
            if width == 0 {
                width = self.q(51, 0, 0)?;
            }
            let mut line = self.q(4, self.q(52, 0, 0)?, 0)?;
            let mut end = self.q(4, self.q(53, 0, 0)?, 0)?;
            self.q(30, 0, 0)?;
            let mut eol = Frame::default();
            self.call(31, 0, 0, &mut eol)?;
            self.q(0, 1, 0)?;
            while line <= end {
                self.q(54, 0, 0)?;
                self.q(55, line, 0)?;
                if self.q(56, 0, 0)? != 0 && self.q(57, 0, 0)? != 0 {
                    let start = self.q(5, line, 0)?;
                    self.q(58, width, 0)?;
                    let mut inserted = 0;
                    let mut sub = 1;
                    while sub < self.q(59, 0, 0)? {
                        let offset = self.q(60, sub, 0)?;
                        let count =
                            self.insert(start + inserted + offset, eol.second, eol.second_len)?;
                        self.q(61, count, 0)?;
                        inserted += count;
                        sub += 1;
                    }
                }
                end = self.q(4, self.q(53, 0, 0)?, 0)?;
                self.q(62, 0, 0)?;
                line += 1;
            }
        }
        Ok(())
    }
    fn paste_rectangle(&self, position: Position, mut text: &[u8]) -> Result<(), ()> {
        if self.q(70, 0, 0)? != 0 || self.q(71, 0, 0)? != 0 {
            return Ok(());
        }
        self.q(42, 0, 0)?;
        self.set(
            -1,
            Range {
                caret: position,
                anchor: position,
            },
        )?;
        let mut line = self.q(4, self.q(21, 0, 0)?, 0)?;
        self.q(0, 1, 0)?;
        let mut f = Frame::default();
        self.call(9, 0, 0, &mut f)?;
        self.call(72, 0, 0, &mut f)?;
        let x = self.q(73, 0, 0)?;
        let mut previous_cr = false;
        let mut max_width = 0.0;
        let count = self.q(74, 0, 0)?;
        for index in 0..count {
            let mut f = Frame::default();
            self.call(75, index, 0, &mut f)?;
            if max_width < f.x {
                max_width = f.x;
            }
        }
        while text.last().is_some_and(|c| *c == b'\r' || *c == b'\n') {
            text = &text[..text.len() - 1];
        }
        for (index, &byte) in text.iter().enumerate() {
            if byte == b'\r' || byte == b'\n' {
                if byte == b'\r' || !previous_cr {
                    line += 1;
                }
                if line >= self.q(32, 0, 0)? {
                    self.q(30, 0, 0)?;
                    let mut f = Frame::default();
                    self.call(31, 0, 0, &mut f)?;
                    let at = self.q(80, 0, 0)?;
                    self.insert(at, f.second, f.second_len)?;
                }
                let at = self.q(76, line, x)?;
                self.q(77, at, 0)?;
                let current_x = self.q(73, 0, 0)?;
                if current_x < x && index + 1 < text.len() {
                    if self.q(78, 0, 0)? != 0 {
                        let mut after = current_x;
                        while after < x && max_width > 0.0 {
                            let estimate = ((x - after) as f64 / max_width) as isize;
                            if estimate <= 2 {
                                break;
                            }
                            let batch = (estimate - 1).min(8192);
                            let pad = vec![b' '; batch as usize];
                            let count = self.insert(self.q(21, 0, 0)?, pad.as_ptr(), pad.len())?;
                            self.q(79, count, 0)?;
                            after = self.q(73, 0, 0)?;
                        }
                    }
                    while self.q(73, 0, 0)? < x {
                        let count = self.insert(self.q(21, 0, 0)?, b" ".as_ptr(), 1)?;
                        self.q(79, count, 0)?;
                    }
                }
                previous_cr = byte == b'\r';
            } else {
                let count =
                    self.insert(self.q(21, 0, 0)?, unsafe { text.as_ptr().add(index) }, 1)?;
                self.q(79, count, 0)?;
                previous_cr = false;
            }
        }
        let mut f = Frame {
            range: Range {
                caret: position,
                anchor: position,
            },
            ..Frame::default()
        };
        self.call(81, 0, 0, &mut f)?;
        Ok(())
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_legacy_full(
    context: *mut c_void,
    kind: u32,
    argument: isize,
    callback: Callback,
    insert: Insert,
) {
    let e = Editor {
        context,
        callback,
        insert,
    };
    let _ = match kind {
        0 => e.case(argument),
        1 => e.transpose(),
        2 => e.reverse(),
        3 => e.delete(argument),
        4 => e.move_lines(argument),
        5 => e.split(argument),
        _ => Ok(()),
    };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_legacy_paste(
    context: *mut c_void,
    position: Position,
    text: *const u8,
    length: usize,
    callback: Callback,
    insert: Insert,
) {
    let text = if length == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(text, length) }
    };
    let _ = Editor {
        context,
        callback,
        insert,
    }
    .paste_rectangle(position, text);
}
