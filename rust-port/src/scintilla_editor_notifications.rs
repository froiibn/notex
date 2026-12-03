//! Parent notification construction, macro filtering and UI update coalescing.
use std::ffi::c_void;
#[allow(dead_code, non_upper_case_globals)]
mod code {
    include!(concat!(
        env!("OUT_DIR"),
        "/notex_editor_notification_codes.rs"
    ));
}
#[allow(dead_code, non_upper_case_globals)]
mod message {
    include!(concat!(env!("OUT_DIR"), "/notex_editor_messages.rs"));
}
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Header {
    pub window: *mut c_void,
    pub id: usize,
    pub code: i32,
}
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Notification {
    pub header: Header,
    pub position: isize,
    pub ch: i32,
    pub modifiers: i32,
    pub modification_type: i32,
    pub text: *const u8,
    pub length: isize,
    pub lines_added: isize,
    pub message: i32,
    pub w_param: usize,
    pub l_param: isize,
    pub line: isize,
    pub fold_now: i32,
    pub fold_previous: i32,
    pub margin: i32,
    pub list_type: i32,
    pub x: i32,
    pub y: i32,
    pub token: i32,
    pub annotation_lines: isize,
    pub updated: i32,
    pub completion: i32,
    pub character_source: i32,
}
impl Default for Notification {
    fn default() -> Self {
        unsafe { std::mem::zeroed() }
    }
}
const _: () = {
    assert!(std::mem::size_of::<Notification>() == 160);
    assert!(std::mem::offset_of!(Notification, text) == 48);
    assert!(std::mem::offset_of!(Notification, line) == 96);
    assert!(std::mem::offset_of!(Notification, annotation_lines) == 136);
    assert!(std::mem::offset_of!(Notification, character_source) == 152);
};
#[repr(C)]
pub struct Frame {
    pub notification: Notification,
    pub x: f64,
    pub y: f64,
    pub metric: f64,
}
pub type Callback =
    unsafe extern "C" fn(*mut c_void, u32, isize, isize, *mut Frame, *mut isize) -> bool;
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
    fn emit(&mut self) -> Result<(), ()> {
        self.q(100, 0, 0)?;
        Ok(())
    }
    fn run(&mut self, kind: u32, a: isize, b: isize, w: usize, l: isize) -> Result<bool, ()> {
        use code::*;
        match kind {
            0 => self.frame.notification.header.code = if a != 0 { FocusIn } else { FocusOut },
            1 => {
                self.frame.notification.header.code = StyleNeeded;
                self.frame.notification.position = a;
            }
            2 => {
                let _ = self.q(9, 0, 0);
                return Ok(true);
            }
            3 => {
                self.frame.notification.header.code = CharAdded;
                self.frame.notification.ch = a as i32;
                self.frame.notification.character_source = b as i32;
            }
            4 => {
                self.frame.notification.header.code = if a != 0 {
                    SavePointReached
                } else {
                    SavePointLeft
                };
                if a != 0 && self.q(0, 0, 0)? != 0 {
                    self.q(1, 0, 0)?;
                }
            }
            5 => self.frame.notification.header.code = ModifyAttemptRO,
            6 => {
                self.frame.notification.header.code = DoubleClick;
                self.frame.notification.line = self.q(2, 0, 0)?;
                self.frame.notification.position = self.q(3, 0, 0)?;
                self.frame.notification.modifiers = b as i32;
            }
            7..=9 => {
                self.frame.notification.header.code = match kind {
                    7 => HotSpotDoubleClick,
                    8 => HotSpotClick,
                    _ => HotSpotReleaseClick,
                };
                self.frame.notification.position = a;
                self.frame.notification.modifiers = b as i32;
            }
            10 => {
                let updated = self.q(4, 0, 0)?;
                if updated == 0 {
                    return Ok(false);
                }
                self.frame.notification.header.code = UpdateUI;
                self.frame.notification.updated = updated as i32;
                self.frame.notification.position = self.q(5, 0, 0)?;
                self.emit()?;
                self.q(6, 0, -1)?;
                return Ok(true);
            }
            11 => self.frame.notification.header.code = Painted,
            12 => return self.indicator(a != 0, b, l as i32),
            13 | 14 => return self.margin(kind == 13, b as i32),
            15 => {
                self.frame.notification.header.code = NeedShown;
                self.frame.notification.position = a;
                self.frame.notification.length = b;
            }
            16 => {
                self.frame.notification.header.code = if a != 0 { DwellStart } else { DwellEnd };
                self.frame.notification.position = self.q(3, 0, 0)?;
                self.q(7, 0, 0)?;
                self.frame.notification.x = (self.frame.x + self.frame.metric) as i32;
                self.frame.notification.y = self.frame.y as i32;
            }
            17 => self.frame.notification.header.code = Zoom,
            18 => {
                let message = a as i32;
                if !allowed_macro(message) {
                    return Ok(false);
                }
                self.frame.notification.header.code = MacroRecord;
                self.frame.notification.message = message;
                self.frame.notification.w_param = w;
                self.frame.notification.l_param = l;
            }
            _ => return Ok(false),
        }
        self.emit()?;
        Ok(true)
    }
    fn indicator(&mut self, click: bool, position: isize, modifiers: i32) -> Result<bool, ()> {
        let mask = self.q(10, position, 0)?;
        if click && mask != 0 || self.q(11, 0, 0)? != 0 {
            self.q(12, isize::from(click), 0)?;
            self.frame.notification.header.code = if click {
                code::IndicatorClick
            } else {
                code::IndicatorRelease
            };
            self.frame.notification.modifiers = modifiers;
            self.frame.notification.position = position;
            self.emit()?;
        }
        Ok(true)
    }
    fn margin(&mut self, left: bool, modifiers: i32) -> Result<bool, ()> {
        let margin = self.q(13, 0, 0)?;
        if margin >= 0 && self.q(14, margin, 0)? != 0 {
            let line = self.q(2, 0, 0)?;
            let position = self.q(15, line, 0)?;
            if left
                && (self.q(16, margin, 0)? as u32) & 0xfe00_0000 != 0
                && self.q(17, 0, 0)? & 2 != 0
            {
                let ctrl = modifiers & 2 != 0;
                let shift = modifiers & 1 != 0;
                let line = self.q(18, position, 0)?;
                if shift && ctrl {
                    self.q(20, 2, 0)?;
                } else {
                    let level = self.q(23, line, 0)? as i32;
                    if level & 0x2000 != 0 {
                        self.frame.notification.fold_now = level;
                        if shift {
                            self.q(21, line, 1)?;
                        } else if ctrl {
                            self.q(21, line, 2)?;
                        } else {
                            self.q(22, line, 2)?;
                        }
                    }
                }
                return Ok(true);
            }
            self.frame.notification.header.code = if left {
                code::MarginClick
            } else {
                code::MarginRightClick
            };
            self.frame.notification.modifiers = modifiers;
            self.frame.notification.position = position;
            self.frame.notification.margin = margin as i32;
            self.emit()?;
            return Ok(true);
        }
        Ok(false)
    }
}
fn allowed_macro(message: i32) -> bool {
    include!(concat!(env!("OUT_DIR"), "/notex_editor_macro_messages.rs"))
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_editor_notify(
    context: *mut c_void,
    kind: u32,
    a: isize,
    b: isize,
    x: f64,
    y: f64,
    w: usize,
    l: isize,
    callback: Callback,
) -> bool {
    Editor {
        context,
        callback,
        frame: Frame {
            notification: Notification::default(),
            x,
            y,
            metric: 0.0,
        },
    }
    .run(kind, a, b, w, l)
    .unwrap_or(false)
}
#[unsafe(no_mangle)]
pub extern "C" fn notex_editor_update_flags(current: i32, flags: i32) -> i32 {
    current | flags
}
