//! Editor scrolling, paging and wrapped home/end control flow.
use std::ffi::c_void;
pub type Callback = unsafe extern "C" fn(*mut c_void, u32, isize, isize, *mut isize) -> bool;
struct Editor {
    context: *mut c_void,
    callback: Callback,
}
impl Editor {
    fn call(&self, operation: u32, a: isize, b: isize) -> Result<isize, ()> {
        let mut result = 0;
        if unsafe { (self.callback)(self.context, operation, a, b, &mut result) } {
            Ok(result)
        } else {
            Err(())
        }
    }
    fn scroll(&self, line: isize, thumb: bool) -> Result<(), ()> {
        let maximum = self.call(0, 0, 0)?;
        let new = line.clamp(0, maximum);
        let top = self.call(1, 0, 0)?;
        if new != top {
            let delta = top - new;
            let blit = delta.unsigned_abs() <= 10 && self.call(2, 0, 0)? == 0;
            self.call(3, isize::from(!blit), 0)?;
            self.call(4, new, 0)?;
            self.call(5, 0, 0)?;
            if blit {
                self.call(6, delta, 0)?;
            } else {
                self.call(7, 0, 0)?;
            }
            self.call(3, 0, 0)?;
            if thumb {
                self.call(8, 0, 0)?;
            }
        }
        Ok(())
    }
    fn horizontal(&self, x: isize) -> Result<(), ()> {
        let x = x.max(0);
        if self.call(9, 0, 0)? == 0 && self.call(10, 0, 0)? != x {
            self.call(11, x, 0)?;
            self.call(12, 0, 0)?;
            self.call(13, 0, 0)?;
            self.call(14, 0, 0)?;
        }
        Ok(())
    }
    fn centre(&self) -> Result<(), ()> {
        let rectangular = self.call(15, 0, 0)? != 0;
        let caret = self.call(16, isize::from(rectangular), 0)?;
        let line = self.call(17, caret, 0)?;
        let display = self.call(18, line, 0)?;
        let lines = self.call(19, 0, 0)?;
        let max = self.call(0, 0, 0)?;
        let top = (display - lines / 2).clamp(0, max);
        if self.call(1, 0, 0)? != top {
            self.call(4, top, 0)?;
            self.call(8, 0, 0)?;
            self.call(14, 0, 0)?;
        }
        Ok(())
    }
    fn x(&self) -> Result<isize, ()> {
        Ok(self.call(20, 0, 0)? - self.call(10, 0, 0)?)
    }
    fn page(&self, direction: isize, selection: isize, stuttered: bool) -> Result<(), ()> {
        let caret = self.call(16, 0, 0)?;
        let current = self.call(17, caret, 0)?;
        let top_stutter = self.call(1, 0, 0)? + self.call(21, 0, 0)?;
        let x = self.x()?;
        let height = self.call(22, 0, 0)?;
        let scroll = self.call(23, 0, 0)?;
        let position = self.call(24, x, direction * height * scroll)?;
        let bottom = self.call(17, position, 0)? - self.call(21, 0, 0)? - 1;
        let top;
        if stuttered && direction < 0 && current > top_stutter {
            top = self.call(1, 0, 0)?;
            let x = self.x()?;
            let y = self.call(22, 0, 0)? * self.call(21, 0, 0)?;
            let virtual_space = self.call(25, 0, 0)?;
            self.call(26, x, y)?;
            self.call(27, virtual_space, 0)?;
        } else if stuttered && direction > 0 && current < bottom {
            top = self.call(1, 0, 0)?;
            let x = self.x()?;
            let height = self.call(22, 0, 0)?;
            let scroll = self.call(23, 0, 0)?;
            let slop = self.call(21, 0, 0)?;
            let virtual_space = self.call(25, 0, 0)?;
            self.call(26, x, height * (scroll - slop))?;
            self.call(27, virtual_space, 0)?;
        } else {
            let caret = self.call(16, 0, 0)?;
            let y = self.call(28, caret, 0)?;
            let current_top = self.call(1, 0, 0)?;
            let scroll = self.call(23, 0, 0)?;
            let max = self.call(0, 0, 0)?;
            top = (current_top + direction * scroll).clamp(0, max);
            let x = self.x()?;
            let height = self.call(22, 0, 0)?;
            let scroll = self.call(23, 0, 0)?;
            let virtual_space = self.call(25, 0, 0)?;
            self.call(26, x, y + direction * height * scroll)?;
            self.call(27, virtual_space, 0)?;
        }
        if top != self.call(1, 0, 0)? {
            self.call(4, top, 0)?;
            self.call(29, selection, 0)?;
            self.call(8, 0, 0)?;
            self.call(7, 0, 0)?;
        } else {
            self.call(29, selection, 0)?;
        }
        Ok(())
    }
    fn paragraph(&self, direction: isize, selection: isize) -> Result<(), ()> {
        let saved = self.call(16, 0, 0)?;
        loop {
            let caret = self.call(16, 0, 0)?;
            let position = self.call(30, caret, direction)?;
            self.call(31, position, selection)?;
            let caret = self.call(16, 0, 0)?;
            let line = self.call(17, caret, 0)?;
            if direction > 0 {
                let caret = self.call(16, 0, 0)?;
                if caret >= self.call(32, 0, 0)? && self.call(33, line, 0)? == 0 {
                    if selection == 0 {
                        let end = self.call(34, saved, 0)?;
                        self.call(31, end, 0)?;
                    }
                    break;
                }
            }
            if self.call(33, line, 0)? != 0 {
                break;
            }
        }
        Ok(())
    }
    fn home_end(&self, kind: u32, position: isize) -> Result<isize, ()> {
        match kind {
            0 => {
                let start = self.call(35, position, 1)?;
                let home = self.call(36, start, -1)?;
                if position <= home {
                    self.call(37, position, 0)
                } else {
                    Ok(home)
                }
            }
            1 | 2 => {
                let home = self.call(38, position, 0)?;
                let view = self.call(35, position, 1)?;
                Ok(if view > home && (kind == 1 || view < position) {
                    view
                } else {
                    home
                })
            }
            3 => {
                let end = self.call(35, position, 0)?;
                let real = self.call(34, position, 0)?;
                Ok(if end > real || position >= end {
                    real
                } else {
                    end
                })
            }
            _ => Err(()),
        }
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_scroll_policy(
    context: *mut c_void,
    kind: u32,
    a: isize,
    b: isize,
    callback: Callback,
) -> isize {
    let editor = Editor { context, callback };
    match kind {
        0 => editor.scroll(a, b != 0).map(|_| 0),
        1 => editor.horizontal(a).map(|_| 0),
        2 => editor.centre().map(|_| 0),
        3 => editor.page(a, b & 3, b & 4 != 0).map(|_| 0),
        4 => editor.paragraph(a, b).map(|_| 0),
        5..=8 => editor.home_end(kind - 5, a),
        _ => Err(()),
    }
    .unwrap_or(0)
}
