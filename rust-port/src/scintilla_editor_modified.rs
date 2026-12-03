//! Document modification ordering, selection motion, wrapping and visual notifications.
use crate::scintilla_editor_notifications::{Callback, Frame, Notification};
use std::ffi::c_void;
#[allow(dead_code, non_upper_case_globals)]
mod flags {
    include!(concat!(
        env!("OUT_DIR"),
        "/notex_editor_modification_flags.rs"
    ));
}
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Modification {
    pub flags: i32,
    pub position: isize,
    pub length: isize,
    pub lines_added: isize,
    pub text: *const u8,
    pub line: isize,
    pub fold_now: i32,
    pub fold_previous: i32,
    pub annotation_lines: isize,
    pub token: isize,
    pub new_position: isize,
}
const _: () = {
    assert!(std::mem::size_of::<Modification>() == 80);
    assert!(std::mem::offset_of!(Modification, text) == 32);
    assert!(std::mem::offset_of!(Modification, new_position) == 72);
};
fn defer(f: i32) -> bool {
    use flags::*;
    f & (BeforeInsert | BeforeDelete) != 0 || f & (Undo | Redo) != 0 && f & MultiStepUndoRedo != 0
}
fn eliminate(f: i32) -> bool {
    f & (flags::BeforeInsert | flags::BeforeDelete) != 0
}
fn last_step(f: i32) -> bool {
    use flags::*;
    let mask = MultiStepUndoRedo | LastStepInUndoRedo | MultilineUndoRedo;
    f & (Undo | Redo) != 0 && f & mask == mask
}
fn moved(position: isize, start: isize, length: isize, insert: bool) -> isize {
    if position > start {
        if insert {
            position.wrapping_add(length)
        } else if position > start.wrapping_add(length) {
            position.wrapping_sub(length)
        } else {
            start
        }
    } else {
        position
    }
}
struct Editor {
    context: *mut c_void,
    callback: Callback,
    frame: Frame,
}
impl Editor {
    fn q(&mut self, op: u32, a: isize, b: isize) -> Result<isize, ()> {
        let mut out = 0;
        if unsafe { (self.callback)(self.context, op, a, b, &mut self.frame, &mut out) } {
            Ok(out)
        } else {
            Err(())
        }
    }
    fn sync(&mut self) -> Result<bool, ()> {
        let mode = self.q(43, 0, 0)?;
        Ok(mode == 0 || mode == 2)
    }
    fn wrap(&mut self, m: Modification) -> Result<(), ()> {
        if m.flags & (flags::InsertText | flags::DeleteText) != 0 {
            self.q(9, 0, 0)?;
            let line = self.q(18, m.position, 0)?;
            let lines = m.lines_added.max(0);
            if self.q(31, 0, 0)? != 0 {
                if self.q(32, 0, 0)? != 0 {
                    let end = self.q(33, 0, 0)?;
                    if line < end {
                        self.q(34, end + m.lines_added, 0)?;
                    }
                }
                self.q(35, line, line + lines + 1)?;
            }
            self.q(36, 0, 0)?;
            self.q(37, line, line + lines + 2)?;
        }
        Ok(())
    }
    fn modified(&mut self, m: Modification) -> Result<(), ()> {
        use flags::*;
        let f = m.flags;
        self.q(0, 1, 0)?;
        if f & (InsertText | DeleteText) != 0 {
            self.q(0, 16, 0)?;
            let previous = self.q(1, 0, 0)?;
            self.q(
                2,
                if previous == -1 {
                    m.position
                } else {
                    previous.min(m.position)
                },
                0,
            )?;
        }
        if m.lines_added != 0 {
            self.q(0, 32, 0)?;
        }
        if self.q(3, 0, 0)? == 1 {
            self.q(4, m.position, m.position + m.length)?;
        }
        if f & ChangeLineState != 0 {
            if self.q(3, 0, 0)? == 1 {
                self.q(60, m.line, m.line + 1)?;
            } else {
                self.q(6, 0, 0)?;
            }
        }
        if f & ChangeTabStops != 0 {
            self.q(6, 0, 0)?;
        }
        if f & LexerState != 0 {
            if self.q(3, 0, 0)? == 1 {
                self.q(4, m.position, m.position + m.length)?;
            } else {
                self.q(6, 0, 0)?;
            }
        }
        if f & (ChangeStyle | ChangeIndicator) != 0 {
            if f & ChangeStyle != 0 {
                self.q(7, 0, 0)?;
            }
            if self.q(3, 0, 0)? == 0 {
                let top = self.q(8, 0, 0)?;
                if m.position < self.q(5, top, 0)? {
                    self.q(6, 0, 0)?;
                } else {
                    self.q(46, m.position, m.position + m.length)?;
                }
            }
            if f & ChangeStyle != 0 {
                self.q(9, 0, 0)?;
            }
        } else {
            if self.q(10, 0, 0)? & 1 != 0 && f & User != 0 {
                if f & (BeforeInsert | BeforeDelete) != 0 {
                    let index = self.q(11, 0, 0)?;
                    self.q(12, index, 0)?;
                }
                if f & (InsertText | DeleteText) != 0 {
                    let index = self.q(11, 0, 0)?;
                    self.q(13, index, 0)?;
                }
            }
            if f & InsertText != 0 || f & DeleteText != 0 {
                let insert = f & InsertText != 0;
                self.q(14, isize::from(insert), 0)?;
                for index in 0..2 {
                    let position = self.q(15, index, 0)?;
                    self.q(16, index, moved(position, m.position, m.length, insert))?;
                }
            }
            if f & (BeforeInsert | BeforeDelete) != 0 && self.q(17, 0, 0)? != 0 {
                let line = self.q(18, m.position, 0)?;
                let mut end = m.position;
                if f & BeforeInsert != 0 {
                    if self.q(19, 0, 0)? != 0 && m.position != self.q(5, line, 0)? {
                        end = self.q(5, line + 1, 0)?;
                    }
                } else {
                    end = m.position + m.length;
                    let mut last = self.q(18, m.position + m.length, 0)?;
                    let mut at = line + 1;
                    while at <= last {
                        let child = self.q(20, at, 0)?;
                        if last < child {
                            last = child;
                            end = self.q(21, last, 0)?;
                        }
                        at += 1;
                    }
                }
                self.q(22, m.position, end - m.position)?;
            }
            if m.lines_added != 0 {
                let mut line = self.q(18, m.position, 0)?;
                if m.position > self.q(5, line, 0)? {
                    line += 1;
                }
                if m.lines_added > 0 {
                    self.q(23, line, m.lines_added)?;
                } else {
                    self.q(24, line, -m.lines_added)?;
                }
                self.q(25, line, m.lines_added)?;
            }
            if f & ChangeAnnotation != 0 {
                let line = self.q(18, m.position, 0)?;
                if self.q(26, 0, 0)? != 0 {
                    let height =
                        (self.q(27, line, 0)? as i32).wrapping_add(m.annotation_lines as i32);
                    if self.q(28, line, height as isize)? != 0 {
                        self.q(29, 0, 0)?;
                    }
                    self.q(6, 0, 0)?;
                }
            }
            if f & ChangeEOLAnnotation != 0 && self.q(30, 0, 0)? != 0 {
                self.q(6, 0, 0)?;
            }
            self.wrap(m)?;
            if m.lines_added != 0 {
                if m.position < self.q(38, 0, 0)? && !defer(f) {
                    let maximum = self.q(40, 0, 0)?;
                    let top = self.q(39, 0, 0)?;
                    let new = (top + m.lines_added).max(0).min(maximum);
                    if new != self.q(39, 0, 0)? {
                        self.q(41, new, 0)?;
                        self.q(42, 0, 0)?;
                    }
                }
                if self.q(3, 0, 0)? == 0 && !defer(f) {
                    if self.sync()? {
                        let length = self.q(45, 0, 0)?;
                        self.q(44, length, 0)?;
                    }
                    self.q(6, 0, 0)?;
                }
            } else if self.q(3, 0, 0)? == 0 && m.length != 0 && !eliminate(f) {
                if self.sync()? {
                    self.q(44, m.position + m.length, 0)?;
                }
                self.q(46, m.position, m.position + m.length)?;
                if self.q(47, 0, 0)? & 2 != 0 {
                    let line = self.q(18, m.position, 0)?;
                    self.q(48, line, 0)?;
                }
            }
        }
        if m.lines_added != 0 && !defer(f) {
            self.q(29, 0, 0)?;
        }
        if f & (ChangeMarker | ChangeMargin) != 0
            && self.q(49, 0, 0)? == 0 && (self.q(3, 0, 0)? == 0 || self.q(50, 0, 0)? == 0) {
                if f & ChangeFold != 0 {
                    let line = if self.q(51, 0, 0)? != 0 {
                        -1
                    } else {
                        m.line - 1
                    };
                    self.q(48, line, 1)?;
                } else {
                    self.q(48, m.line, 0)?;
                }
            }
        if f & ChangeFold != 0 && self.q(52, 0, 0)? & 4 != 0 {
            self.q(53, 0, 0)?;
        }
        if last_step(f) {
            self.q(29, 0, 0)?;
            self.q(6, 0, 0)?;
        }
        if f & (Undo | Redo) != 0 && f & LastStepInUndoRedo != 0 && self.q(54, 0, 0)? == 0 {
            self.q(55, if f & Undo != 0 { 0 } else { 1 }, 0)?;
        }
        if f & self.q(56, 0, 0)? as i32 != 0 {
            if self.q(57, 0, 0)? != 0 && f & (ChangeStyle | ChangeIndicator) == 0 {
                self.q(58, 0, 0)?;
            }
            let notification = &mut self.frame.notification;
            notification.header.code = 2008;
            notification.position = m.position;
            notification.modification_type = f;
            notification.text = m.text;
            notification.length = m.length;
            notification.lines_added = m.lines_added;
            notification.line = m.line;
            notification.fold_now = m.fold_now;
            notification.fold_previous = m.fold_previous;
            notification.token = m.token as i32;
            notification.annotation_lines = m.annotation_lines;
            self.q(59, 0, 0)?;
        }
        Ok(())
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_modified(
    context: *mut c_void,
    wrap_only: bool,
    modification: *const Modification,
    callback: Callback,
) {
    let m = unsafe { *modification };
    let mut e = Editor {
        context,
        callback,
        frame: Frame {
            notification: Notification::default(),
            x: 0.0,
            y: 0.0,
            metric: 0.0,
        },
    };
    let _ = if wrap_only { e.wrap(m) } else { e.modified(m) };
}
