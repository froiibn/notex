//! Thin workbench scrollbars backed by the editor's existing scroll commands.
//!
//! The editor's own scroll bars are off, and with its horizontal bar off the engine
//! neither widens the scroll width to the lines it paints nor scrolls sideways with the
//! wheel. The horizontal bar does both here, as the engine does with its own bar.
use std::{
    cell::Cell,
    io,
    ptr::{null, null_mut},
};

use windows_sys::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::*,
        UI::{
            Controls::WM_MOUSELEAVE,
            Input::KeyboardAndMouse::{
                GetCapture, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
            },
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
            WindowsAndMessaging::{SPI_GETWHEELSCROLLCHARS, SystemParametersInfoW},
        },
    },
    core::w,
};

use crate::{
    compare, dpi,
    native_scrollbars::Style,
    workbench::{ChildLayout, Palette},
};

pub struct Bars([HWND; 2]);

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Range {
    position: isize,
    last: isize,
    page: isize,
}

struct Track {
    editor: HWND,
    vertical: bool,
    range: Cell<Range>,
    style: Cell<Style>,
    hot: Cell<bool>,
    grab: Cell<Option<i32>>,
    /// Wheel travel not yet turned into whole pixels, in wheel units times pixels.
    wheel: Cell<i64>,
}

const SCI_GETFIRSTVISIBLELINE: u32 = 2152;
const SCI_GETLINECOUNT: u32 = 2154;
const SCI_GETLINEENDPOSITION: u32 = 2136;
const SCI_POINTXFROMPOSITION: u32 = 2164;
const SCI_POSITIONFROMLINE: u32 = 2167;
const SCI_DOCLINEFROMVISIBLE: u32 = 2221;
const SCI_GETMARGINWIDTHN: u32 = 2243;
const SCI_GETMARGINS: u32 = 2253;
const SCI_GETMARGINLEFT: u32 = 2156;
const SCI_GETMARGINRIGHT: u32 = 2158;
const SCI_GETWRAPMODE: u32 = 2269;
const SCI_SETSCROLLWIDTH: u32 = 2274;
const SCI_GETSCROLLWIDTH: u32 = 2275;
const SCI_TEXTWIDTH: u32 = 2276;
const SCI_LINESONSCREEN: u32 = 2370;
const SCI_SETXOFFSET: u32 = 2397;
const SCI_GETXOFFSET: u32 = 2398;
const SCI_AUTOCACTIVE: u32 = 2102;
const SCI_SETSCROLLWIDTHTRACKING: u32 = 2516;
const STYLE_DEFAULT: usize = 32;
const MK_SHIFT: usize = 0x0004;
const MK_CONTROL: usize = 0x0008;
const EDITOR_SUBCLASS: usize = 0x6878; // "hx"

impl Bars {
    pub fn new(owner: HWND, instance: HINSTANCE, editor: HWND) -> io::Result<Self> {
        let bars = Self([
            create(owner, instance, editor, true)?,
            create(owner, instance, editor, false)?,
        ]);
        // As the original: an empty document starts 1 pixel wide and widens to its lines.
        send(editor, SCI_SETSCROLLWIDTHTRACKING, 1, 0);
        send(editor, SCI_SETSCROLLWIDTH, 1, 0);
        unsafe {
            SetWindowSubclass(editor, Some(editor_procedure), EDITOR_SUBCLASS, bars.0[1] as usize)
        };
        Ok(bars)
    }

    pub fn layout(
        &self,
        children: &mut ChildLayout,
        bounds: RECT,
        dpi: u32,
        visible: bool,
    ) -> RECT {
        let axis = dpi::scale(9, dpi)
            .min((bounds.right - bounds.left).max(0))
            .min((bounds.bottom - bounds.top).max(0));
        let width = (bounds.right - bounds.left - axis).max(0);
        let height = (bounds.bottom - bounds.top - axis).max(0);
        let show = visible && axis > 0;
        children.position(
            self.0[0],
            bounds.right - axis,
            bounds.top,
            axis,
            height,
            show,
            true,
        );
        children.position(
            self.0[1],
            bounds.left,
            bounds.bottom - axis,
            width + axis,
            axis,
            show,
            true,
        );
        if visible {
            RECT {
                right: bounds.left + width,
                bottom: bounds.top + height,
                ..bounds
            }
        } else {
            bounds
        }
    }

    pub fn appearance(&self, palette: Palette) {
        for window in self.0 {
            if let Some(track) = track(window) {
                track.style.set(Style::new(palette.surface, palette));
                invalidate(window);
            }
        }
    }

    pub fn update(&self) {
        for window in self.0 {
            if let Some(track) = track(window) {
                if !track.vertical {
                    track.widen();
                }
                let range = track.read();
                if track.range.replace(range) != range {
                    invalidate(window);
                }
            }
        }
    }
}

fn create(owner: HWND, instance: HINSTANCE, editor: HWND, vertical: bool) -> io::Result<HWND> {
    let title = if vertical {
        w!("Vertical editor scroll")
    } else {
        w!("Horizontal editor scroll")
    };
    let window = unsafe {
        CreateWindowExW(
            0,
            w!("STATIC"),
            title,
            WS_CHILD | WS_CLIPSIBLINGS,
            0,
            0,
            0,
            0,
            owner,
            null_mut(),
            instance,
            null(),
        )
    };
    if window.is_null() {
        return Err(io::Error::last_os_error());
    }
    let track = Box::new(Track {
        editor,
        vertical,
        range: Cell::new(Range::default()),
        style: Cell::default(),
        hot: Cell::new(false),
        grab: Cell::new(None),
        wheel: Cell::new(0),
    });
    let data = &raw const *track as usize;
    if unsafe { SetWindowSubclass(window, Some(procedure), 1, data) } == 0 {
        unsafe {
            DestroyWindow(window);
        }
        return Err(io::Error::other("Could not initialize editor scrollbar"));
    }
    unsafe {
        SetWindowLongPtrW(window, GWLP_USERDATA, Box::into_raw(track) as isize);
    }
    Ok(window)
}

fn track(window: HWND) -> Option<&'static Track> {
    // This slot is owned by the UI thread and cleared synchronously on destruction.
    let data = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *const Track;
    unsafe { data.as_ref() }
}

impl Track {
    fn read(&self) -> Range {
        let (position, last, page) = if self.vertical {
            let line_count = send(self.editor, 2154, 0, 0).max(1) as usize;
            let visible = send(self.editor, 2220, line_count, 0).max(1);
            let page = send(self.editor, 2370, 0, 0).max(1);
            let end_at_last = send(self.editor, 2278, 0, 0) != 0;
            compare::scroll_range(
                self.editor,
                send(self.editor, 2152, 0, 0),
                visible - if end_at_last { page } else { 1 },
                page,
            )
        } else {
            // The page is the text area, without the margins, as in the engine.
            let page = self.text_width();
            let last = if self.wrapping() {
                0
            } else {
                send(self.editor, SCI_GETSCROLLWIDTH, 0, 0) - page
            };
            (send(self.editor, SCI_GETXOFFSET, 0, 0), last, page)
        };
        Range {
            position: position.clamp(0, last.max(0)),
            last: last.max(0),
            page,
        }
    }

    fn wrapping(&self) -> bool {
        send(self.editor, SCI_GETWRAPMODE, 0, 0) != 0
    }

    /// The width of the text area: the client area less the margins.
    fn text_width(&self) -> isize {
        let mut bounds = RECT::default();
        unsafe {
            GetClientRect(self.editor, &mut bounds);
        }
        let margins = (0..send(self.editor, SCI_GETMARGINS, 0, 0).clamp(0, 64) as usize)
            .map(|margin| send(self.editor, SCI_GETMARGINWIDTHN, margin, 0).max(0))
            .sum::<isize>();
        let start = send(self.editor, SCI_GETMARGINLEFT, 0, 0).max(0) + margins;
        (bounds.right as isize - start - send(self.editor, SCI_GETMARGINRIGHT, 0, 0).max(0)).max(1)
    }

    /// The widest line on screen, in pixels from the start of the text.
    fn widest_visible_line(&self) -> isize {
        let editor = self.editor;
        let count = send(editor, SCI_GETLINECOUNT, 0, 0);
        let first = send(editor, SCI_GETFIRSTVISIBLELINE, 0, 0).max(0);
        let rows = send(editor, SCI_LINESONSCREEN, 0, 0).max(0) + 1;
        let mut widest = 0;
        let mut previous = -1;
        for row in first..first + rows {
            let line = send(editor, SCI_DOCLINEFROMVISIBLE, row as usize, 0);
            if line < 0 || line >= count {
                break;
            }
            if line == previous {
                continue;
            }
            previous = line;
            let start = send(editor, SCI_POSITIONFROMLINE, line as usize, 0);
            let end = send(editor, SCI_GETLINEENDPOSITION, line as usize, 0);
            let x = |position: isize| send(editor, SCI_POINTXFROMPOSITION, 0, position);
            widest = widest.max(x(end) - x(start));
        }
        widest
    }

    /// Widens the scroll width to the lines painted and to a view scrolled past it, as
    /// the engine does when its own horizontal bar is shown. It never narrows.
    fn widen(&self) {
        if self.wrapping() {
            return;
        }
        let current = send(self.editor, SCI_GETSCROLLWIDTH, 0, 0);
        let offset = send(self.editor, SCI_GETXOFFSET, 0, 0);
        let mut needed = self.widest_visible_line();
        if offset > 0 {
            needed = needed.max(offset + self.text_width());
        }
        if needed > current {
            send(self.editor, SCI_SETSCROLLWIDTH, needed.min(i32::MAX as isize) as usize, 0);
        }
    }

    /// Scrolls sideways for a tilt wheel, or Shift with the wheel, as the engine does
    /// with its own bar: the system's characters per notch, of the default style's width.
    fn wheel(&self, delta: i32, horizontal: bool) {
        let mut characters = 3u32;
        unsafe {
            SystemParametersInfoW(SPI_GETWHEELSCROLLCHARS, 0, (&raw mut characters).cast(), 0)
        };
        let average = send(self.editor, SCI_TEXTWIDTH, STYLE_DEFAULT, c"n".as_ptr() as LPARAM).max(1);
        // Tilting right and turning the wheel down both move the view right.
        let delta = i64::from(if horizontal { delta } else { -delta });
        let travel = self.wheel.get() + delta * i64::from(characters) * average as i64;
        let pixels = travel / i64::from(WHEEL_DELTA);
        self.wheel.set(travel % i64::from(WHEEL_DELTA));
        if pixels != 0 {
            let Range { position, last, .. } = self.read();
            let target = (position as i64 + pixels).clamp(0, last as i64);
            send(self.editor, SCI_SETXOFFSET, target as usize, 0);
        }
    }

    fn geometry(&self, window: HWND) -> (i32, i32, i32, RECT) {
        let mut bounds = RECT::default();
        unsafe {
            GetClientRect(window, &mut bounds);
        }
        let length = if self.vertical {
            bounds.bottom
        } else {
            bounds.right
        };
        let Range {
            position,
            last,
            page,
        } = self.range.get();
        let length = length.max(0);
        let size = if last == 0 {
            0
        } else {
            ((i64::from(length) * page as i64) / last.saturating_add(page) as i64)
                .max(20)
                .min(i64::from(length)) as i32
        };
        let available = length - size;
        let top = (i64::from(available) * position as i64 / last.max(1) as i64) as i32;
        (top, size, available, bounds)
    }

    fn scroll(&self, desired: isize) {
        if self.vertical {
            if !compare::request_scroll(self.editor, desired) {
                send(self.editor, 2613, desired as usize, 0);
            }
        } else {
            send(self.editor, SCI_SETXOFFSET, desired as usize, 0);
        }
    }

    fn drag(&self, window: HWND, location: i32, top: i32, available: i32) {
        let last = self.range.get().last;
        let offset = (location - top).clamp(0, available);
        self.scroll((i64::from(offset) * last as i64 / i64::from(available.max(1))) as isize);
        self.range.set(self.read());
        invalidate(window);
    }
}

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    data: usize,
) -> LRESULT {
    let track = unsafe { &*(data as *const Track) };
    let coordinate = || i32::from((if track.vertical { lparam >> 16 } else { lparam }) as i16);
    match message {
        // A STATIC passes the mouse through to the window below unless it is told not to.
        WM_NCHITTEST => return HTCLIENT as LRESULT,
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let dc = unsafe { BeginPaint(window, &mut paint) };
            if !dc.is_null() {
                let (top, size, _, bounds) = track.geometry(window);
                crate::workbench::buffered(dc, bounds, |dc| track.style.get().paint(
                    dc,
                    bounds,
                    track.vertical,
                    (size > 0).then_some([top, top + size]),
                    track.hot.get() || track.grab.get().is_some(),
                    dpi::window_dpi(window),
                ));
            }
            unsafe {
                EndPaint(window, &paint);
            }
            return 0;
        }
        WM_LBUTTONDOWN if track.range.get().last != 0 => {
            let (top, size, available, _) = track.geometry(window);
            let coord = coordinate();
            let grab = if (top..top + size).contains(&coord) {
                coord - top
            } else {
                size / 2
            };
            track.grab.set(Some(grab));
            unsafe {
                SetCapture(window);
            }
            track.drag(window, coord, grab, available);
            return 0;
        }
        WM_MOUSEMOVE => {
            if !track.hot.replace(true) {
                let mut event = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: window,
                    dwHoverTime: 0,
                };
                unsafe {
                    TrackMouseEvent(&mut event);
                }
                invalidate(window);
            }
            if let Some(grab) = track.grab.get() {
                track.drag(window, coordinate(), grab, track.geometry(window).2);
            }
        }
        WM_MOUSELEAVE => {
            track.hot.set(false);
            invalidate(window);
        }
        WM_LBUTTONUP => {
            track.grab.set(None);
            if unsafe { GetCapture() } == window {
                unsafe {
                    ReleaseCapture();
                }
            }
            invalidate(window);
        }
        WM_CAPTURECHANGED => {
            track.grab.set(None);
            invalidate(window);
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => return send(track.editor, message, wparam, lparam),
        WM_NCDESTROY => unsafe {
            SetWindowLongPtrW(window, GWLP_USERDATA, 0);
            RemoveWindowSubclass(window, Some(procedure), subclass);
            drop(Box::from_raw(data as *mut Track));
        },
        _ => {}
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

unsafe extern "system" fn editor_procedure(
    editor: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    data: usize,
) -> LRESULT {
    let horizontal = message == WM_MOUSEHWHEEL;
    let sideways = horizontal
        || message == WM_MOUSEWHEEL && wparam & (MK_SHIFT | MK_CONTROL) == MK_SHIFT;
    if sideways
        && let Some(track) = track(data as HWND)
        && !track.wrapping()
        && send(editor, SCI_AUTOCACTIVE, 0, 0) == 0
    {
        track.wheel(i32::from((wparam >> 16) as u16 as i16), horizontal);
        // 1 for a tilt wheel, which some mouse drivers need to send more.
        return LRESULT::from(horizontal);
    }
    if message == WM_NCDESTROY {
        unsafe { RemoveWindowSubclass(editor, Some(editor_procedure), subclass) };
    }
    unsafe { DefSubclassProc(editor, message, wparam, lparam) }
}

fn invalidate(window: HWND) {
    unsafe {
        InvalidateRect(window, null(), 0);
    }
}
fn send(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { SendMessageW(window, message, wparam, lparam) }
}
