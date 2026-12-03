//! Multi-selection newline, paste, deletion and clear control flow.
use crate::scintilla_editor_navigation::{Position, Range};
use std::ffi::c_void;
pub type Callback =
    unsafe extern "C" fn(*mut c_void, u32, isize, isize, *mut Range, *mut isize) -> bool;
struct Editor {
    context: *mut c_void,
    callback: Callback,
}
fn single(caret: Position) -> Range {
    Range {
        caret,
        anchor: caret,
    }
}
fn at(position: isize) -> Range {
    single(Position {
        position,
        virtual_space: 0,
    })
}
fn empty(range: Range) -> bool {
    range.caret == range.anchor
}
fn start(range: Range) -> Position {
    range.caret.min(range.anchor)
}
fn length(range: Range) -> isize {
    (range.caret.position - range.anchor.position).abs()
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
    fn get(&self, index: isize) -> Result<Range, ()> {
        let mut range = Range::default();
        self.call(5, index, 0, &mut range)?;
        Ok(range)
    }
    fn set(&self, index: isize, mut range: Range) -> Result<(), ()> {
        self.call(6, index, 0, &mut range)?;
        Ok(())
    }
    fn realize(&self, caret: Position) -> Result<Position, ()> {
        let mut range = single(caret);
        self.call(15, 0, 0, &mut range)?;
        Ok(range.caret)
    }
    fn filter(&self) -> Result<(), ()> {
        if self.q(0, 0, 0)? == 0 && self.q(1, 0, 0)? > 1 {
            self.q(8, 0, 0)?;
            self.q(9, 0, 0)?;
        }
        Ok(())
    }
    fn clear_range(&self) -> Result<(), ()> {
        let range = self.get(-1)?;
        if !empty(range) {
            let count = length(range);
            if count != 0 {
                let first = start(self.get(-1)?);
                self.q(30, first.position, count)?;
                self.q(16, -1, 0)?;
            } else {
                self.q(55, -1, 0)?;
            }
        }
        Ok(())
    }
    fn clear_selection(&self, retain: bool) -> Result<(), ()> {
        if self.q(2, 0, 0)? == 0 && !retain {
            self.q(7, 0, 0)?;
        }
        self.q(10, 1, 0)?;
        let mut index = 0;
        while index < self.q(1, 0, 0)? {
            if !empty(self.get(index)?) && self.q(12, index, 0)? == 0 {
                let first = start(self.get(index)?);
                let count = length(self.get(index)?);
                self.q(30, first.position, count)?;
                let first = start(self.get(index)?);
                self.set(index, single(first))?;
            }
            index += 1;
        }
        self.q(22, 0, 0)?;
        self.q(23, 0, 0)?;
        self.q(26, 0, 0)?;
        let caret = self.q(27, 0, 0)?;
        self.q(28, caret, 0)?;
        Ok(())
    }
    fn clear_all(&self) -> Result<(), ()> {
        self.q(10, 1, 0)?;
        if self.q(29, 0, 0)? != 0 {
            let count = self.q(29, 0, 0)?;
            self.q(30, 0, count)?;
        }
        if self.q(31, 0, 0)? == 0 {
            for op in 32..=35 {
                self.q(op, 0, 0)?;
            }
        }
        self.q(11, 0, 0)?;
        for op in 36..=40 {
            self.q(op, 0, 0)?;
        }
        Ok(())
    }
    fn newline(&self) -> Result<(), ()> {
        self.q(8, 0, 0)?;
        if self.q(2, 0, 0)? != 0 || self.q(0, 0, 0)? == 0 {
            self.q(9, 0, 0)?;
        }
        let grouped = self.q(3, 0, 0)? == 0 || self.q(1, 0, 0)? > 1;
        self.q(10, isize::from(grouped), 0)?;
        if self.q(3, 0, 0)? == 0 {
            self.q(21, 0, 0)?;
        }
        let size = self.q(46, 0, 0)?;
        let mut eol = Vec::with_capacity(size as usize);
        for index in 0..size {
            eol.push(self.q(47, index, 0)?);
        }
        let mut insertions = 0;
        let mut index = 0;
        while index < self.q(1, 0, 0)? {
            self.q(16, index, 0)?;
            let position = self.get(index)?.caret.position;
            let count = self.q(44, position, 1)?;
            if count > 0 {
                self.set(index, at(position + count))?;
                insertions += 1;
            }
            index += 1;
        }
        for _ in 0..insertions {
            for ch in &eol {
                self.q(48, *ch, 0)?;
                if self.q(49, 0, 0)? != 0 {
                    self.q(50, *ch, 0)?;
                }
            }
        }
        self.q(51, 0, 0)?;
        self.q(52, 0, 0)?;
        self.q(53, 0, 0)?;
        self.q(24, 0, 0)?;
        Ok(())
    }
    fn clear(&self) -> Result<(), ()> {
        if self.q(3, 0, 0)? != 0 {
            let mut virtual_single = false;
            if self.q(1, 0, 0)? == 1 {
                let caret = self.q(27, 0, 0)?;
                if self.q(13, caret, caret + 1)? == 0 && start(self.get(-2)?).virtual_space != 0 {
                    virtual_single = true;
                }
            }
            let grouped = self.q(1, 0, 0)? > 1 || virtual_single;
            self.q(10, isize::from(grouped), 0)?;
            let mut index = 0;
            while index < self.q(1, 0, 0)? {
                let caret = self.get(index)?.caret.position;
                if self.q(13, caret, caret + 1)? == 0 {
                    let first = start(self.get(index)?);
                    if first.virtual_space != 0 {
                        let realized = self.realize(first)?;
                        self.set(index, single(realized))?;
                    }
                    if self.q(1, 0, 0)? == 1 || {
                        let caret = self.get(index)?.caret.position;
                        self.q(20, caret, 0)? == 0
                    } {
                        let caret = self.get(index)?.caret.position;
                        self.q(19, caret, 0)?;
                        self.q(16, index, 0)?;
                    }
                } else {
                    self.q(16, index, 0)?;
                }
                index += 1;
            }
            self.q(11, 0, 0)?;
        } else {
            self.q(21, 0, 0)?;
        }
        self.q(23, 0, 0)?;
        self.q(24, 0, 0)?;
        Ok(())
    }
    fn backspace(&self, mut allow: bool) -> Result<(), ()> {
        self.q(41, 0, 0)?;
        if self.q(2, 0, 0)? == 0 {
            self.q(7, 0, 0)?;
        }
        if self.q(2, 0, 0)? != 0 {
            allow = false;
        }
        let grouped = self.q(1, 0, 0)? > 1 || self.q(3, 0, 0)? == 0;
        self.q(10, isize::from(grouped), 0)?;
        if self.q(3, 0, 0)? != 0 {
            let mut index = 0;
            while index < self.q(1, 0, 0)? {
                let caret = self.get(index)?.caret.position;
                if self.q(13, caret - 1, caret)? == 0 {
                    if self.q(17, index, 0)? == 0 {
                        let caret = self.get(index)?.caret.position;
                        let position = self.q(18, caret, isize::from(allow))?;
                        if position != -1 {
                            self.set(index, at(position))?;
                        }
                    }
                } else {
                    self.q(16, index, 0)?;
                }
                index += 1;
            }
            self.q(22, 0, 0)?;
        } else {
            self.q(21, 0, 0)?;
        }
        self.q(23, 0, 0)?;
        self.q(25, 0, 0)?;
        self.q(24, 0, 0)?;
        Ok(())
    }
    fn tentative(&self) -> Result<(), ()> {
        self.q(7, 0, 0)?;
        let grouped = self.q(1, 0, 0)? > 1 || self.q(3, 0, 0)? == 0 || self.q(4, 0, 0)? != 0;
        self.q(10, isize::from(grouped), 0)?;
        let mut index = 0;
        while index < self.q(1, 0, 0)? {
            if self.q(12, index, 0)? == 0 {
                self.q(14, index, 0)?;
                let caret = self.get(index)?.caret;
                self.realize(caret)?;
                self.q(16, index, 0)?;
            }
            index += 1;
        }
        Ok(())
    }
    fn paste(&self) -> Result<(), ()> {
        if self.q(43, 0, 0)? == 0 {
            let mut range = Range::default();
            self.call(42, 0, 0, &mut range)?;
            let caret = self.realize(range.caret)?;
            let count = self.q(44, caret.position, 0)?;
            if count > 0 {
                self.q(45, caret.position + count, 0)?;
            }
        } else {
            let mut index = 0;
            while index < self.q(1, 0, 0)? {
                if self.q(12, index, 0)? == 0 {
                    self.q(14, index, 0)?;
                    let caret = self.realize(self.get(index)?.caret)?;
                    let count = self.q(44, caret.position, 0)?;
                    if count > 0 {
                        self.set(index, at(caret.position + count))?;
                    }
                    self.q(16, index, 0)?;
                }
                index += 1;
            }
        }
        Ok(())
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_input(
    context: *mut c_void,
    kind: u32,
    flag: bool,
    callback: Callback,
) {
    let editor = Editor { context, callback };
    let _ = match kind {
        0 => editor.newline(),
        1 => editor.filter(),
        2 => editor.clear_range(),
        3 => editor.clear_selection(flag),
        4 => editor.clear_all(),
        5 => editor.clear(),
        6 => editor.backspace(flag),
        7 => editor.tentative(),
        8 => editor.paste(),
        _ => Err(()),
    };
}
