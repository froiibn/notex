//! Thin workbench scrollbars backed by the editor's existing scroll commands.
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
}

impl Bars {
    pub fn new(owner: HWND, instance: HINSTANCE, editor: HWND) -> io::Result<Self> {
        Ok(Self([
            create(owner, instance, editor, true)?,
            create(owner, instance, editor, false)?,
        ]))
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
            let mut bounds = RECT::default();
            unsafe {
                GetClientRect(self.editor, &mut bounds);
            }
            let page = bounds.right.max(1) as isize;
            let last = if send(self.editor, 2269, 0, 0) == 0 {
                send(self.editor, 2275, 0, 0) - page
            } else {
                0
            };
            (send(self.editor, 2398, 0, 0), last, page)
        };
        Range {
            position: position.clamp(0, last.max(0)),
            last: last.max(0),
            page,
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
            send(self.editor, 2397, desired as usize, 0);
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
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let dc = unsafe { BeginPaint(window, &mut paint) };
            if !dc.is_null() {
                let (top, size, _, bounds) = track.geometry(window);
                track.style.get().paint(
                    dc,
                    bounds,
                    track.vertical,
                    (size > 0).then_some([top, top + size]),
                    track.hot.get() || track.grab.get().is_some(),
                    dpi::window_dpi(window),
                );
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

fn invalidate(window: HWND) {
    unsafe {
        InvalidateRect(window, null(), 0);
    }
}
fn send(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { SendMessageW(window, message, wparam, lparam) }
}
