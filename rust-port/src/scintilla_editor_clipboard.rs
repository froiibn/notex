//! Copy/cut controllers and byte-range extraction behind native clipboard ABI.
use crate::scintilla_editor_navigation::Range;
use std::ffi::c_void;
#[repr(C)]
pub struct Frame {
    pub range: Range,
    pub ranges: *mut Range,
    pub count: usize,
    pub bytes: *const u8,
    pub length: usize,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            range: Range::default(),
            ranges: std::ptr::null_mut(),
            count: 0,
            bytes: std::ptr::null(),
            length: 0,
        }
    }
}
pub type Callback =
    unsafe extern "C" fn(*mut c_void, u32, isize, isize, *mut Frame, *mut isize) -> bool;
struct Editor {
    context: *mut c_void,
    callback: Callback,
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
    fn frame(&self, op: u32) -> Result<Frame, ()> {
        let mut f = Frame::default();
        self.call(op, 0, 0, &mut f)?;
        Ok(f)
    }
    fn line(&self, allow_protected: bool) -> Result<bool, ()> {
        let line = self.q(2, self.q(1, 0, 0)?, 0)?;
        let start = self.q(3, line, 0)?;
        let end = self.q(4, line, 0)?;
        if allow_protected || self.q(5, start, end)? == 0 {
            self.q(8, start, end)?;
            self.q(53, 0, 0)?;
            self.q(52, 0, 0)?;
            self.q(80, 0, 1)?;
            return Ok(true);
        }
        Ok(false)
    }
    fn selection(&self, allow_line: bool) -> Result<(), ()> {
        if self.q(0, 0, 0)? != 0 {
            if allow_line {
                self.q(57, 0, 0)?;
            }
        } else {
            let f = self.frame(50)?;
            let ranges = f.ranges;
            let count = f.count;
            if self.q(56, 0, 0)? == 2 && count != 0 {
                let ranges = unsafe { std::slice::from_raw_parts_mut(ranges, count) };
                ranges.sort_unstable_by_key(|r| (r.caret, r.anchor));
            }
            if count > 1 {
                self.q(53, 0, 0)?;
            } else {
                self.q(54, 0, 0)?;
            }
            for part in 0..count {
                let range = unsafe { *ranges.add(part) };
                self.q(
                    51,
                    range.caret.min(range.anchor).position,
                    range.caret.max(range.anchor).position,
                )?;
                if count > 1 || part < count.wrapping_sub(1) {
                    self.q(52, 0, 0)?;
                }
            }
            let lines = self.q(56, 0, 0)? == 3;
            self.q(80, isize::from(count > 1), isize::from(lines))?;
        }
        Ok(())
    }
    fn range_text(&self, start: isize, end: isize) -> Result<(), ()> {
        if start < end {
            let length = end - start;
            self.q(90, length, 0)?;
            self.q(91, start, length)?;
        }
        Ok(())
    }
    fn allow_line(&self) -> Result<(), ()> {
        self.q(100, 0, 0)?;
        self.q(101, 1, 0)?;
        self.q(102, 0, 0)?;
        Ok(())
    }
    fn cut_line(&self) -> Result<(), ()> {
        if self.q(0, 0, 0)? != 0 {
            self.q(60, 0, 0)?;
            if self.q(61, 0, 0)? == 0 {
                self.q(100, 0, 0)?;
                if self.q(62, 0, 0)? != 0 {
                    self.q(102, 0, 0)?;
                    self.q(63, 0, 0)?;
                }
            }
        } else {
            self.q(64, 0, 0)?;
        }
        Ok(())
    }
    fn cut(&self) -> Result<(), ()> {
        self.q(60, 0, 0)?;
        if self.q(61, 0, 0)? == 0 && self.q(65, 0, 0)? == 0 {
            self.q(66, 0, 0)?;
            self.q(67, 0, 0)?;
        }
        Ok(())
    }
    fn copy_range(&self, start: isize, end: isize) -> Result<(), ()> {
        let start = self.q(70, start, 0)?;
        let end = self.q(70, end, 0)?;
        self.q(100, 0, 0)?;
        self.q(8, start, end)?;
        self.q(80, 0, 0)?;
        self.q(102, 0, 0)?;
        Ok(())
    }
    fn delete_line(&self) -> Result<(), ()> {
        let line = self.q(2, self.q(1, 0, 0)?, 0)?;
        let start = self.q(3, line, 0)?;
        let end = self.q(3, line + 1, 0)?;
        self.q(6, start, end - start)?;
        Ok(())
    }
    fn copy_text(&self) -> Result<(), ()> {
        self.q(100, 0, 0)?;
        self.q(81, 0, 0)?;
        self.q(102, 0, 0)?;
        Ok(())
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_clipboard(
    context: *mut c_void,
    kind: u32,
    argument: isize,
    a: isize,
    b: isize,
    callback: Callback,
) -> bool {
    let e = Editor { context, callback };
    let result = match kind {
        0 => return e.line(argument != 0).unwrap_or(false),
        1 => e.selection(argument != 0),
        2 => e.range_text(a, b),
        3 => e.allow_line(),
        4 => e.cut_line(),
        5 => e.cut(),
        6 => e.copy_range(a, b),
        7 => e.copy_text(),
        8 => e.delete_line(),
        _ => Ok(()),
    };
    result.is_ok()
}
