//! Workbench scrollbar paint and a visual layer over native list and tree scrollbars.
use std::{
    cell::Cell,
    ptr::{null, null_mut},
    rc::Rc,
};

use windows_sys::{
    Win32::{
        Foundation::{COLORREF, ERROR_CLASS_ALREADY_EXISTS, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::{BeginPaint, EndPaint, HDC, InvalidateRect, MapWindowPoints, PAINTSTRUCT},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::{
                STATE_SYSTEM_INVISIBLE, STATE_SYSTEM_OFFSCREEN, STATE_SYSTEM_PRESSED,
                STATE_SYSTEM_UNAVAILABLE,
            },
            Input::KeyboardAndMouse::{TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent},
            Shell::{DefSubclassProc, GetWindowSubclass, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

use crate::{
    dpi,
    workbench::{self, Palette},
};

const CLASS: *const u16 = w!("notex.Scrollbar");
const SUBCLASS: usize = 1;
const AXES: [bool; 2] = [true, false];

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Style {
    background: COLORREF,
    thumb: COLORREF,
    hot: COLORREF,
}

impl Style {
    pub fn new(background: COLORREF, palette: Palette) -> Self {
        Self {
            background,
            thumb: blend(background, palette.muted, 2),
            hot: blend(background, palette.muted, 3),
        }
    }

    pub fn paint(
        self,
        dc: HDC,
        bounds: RECT,
        vertical: bool,
        thumb: Option<[i32; 2]>,
        hot: bool,
        dpi: u32,
    ) {
        workbench::fill(dc, bounds, self.background);
        let Some([start, end]) = thumb.filter(|&[start, end]| end > start) else {
            return;
        };
        let (near, far) = if vertical {
            (bounds.left, bounds.right)
        } else {
            (bounds.top, bounds.bottom)
        };
        let width = dpi::scale(6, dpi).min((far - near).max(0));
        let middle = near + (far - near - width) / 2;
        let thumb = if vertical {
            RECT {
                left: middle,
                right: middle + width,
                top: start,
                bottom: end,
            }
        } else {
            RECT {
                left: start,
                right: end,
                top: middle,
                bottom: middle + width,
            }
        };
        let color = if hot { self.hot } else { self.thumb };
        workbench::rounded(dc, thumb, width, color, color);
    }
}

fn blend(background: COLORREF, foreground: COLORREF, weight: u32) -> COLORREF {
    let channel = |shift: u32| -> COLORREF {
        let a = (background >> shift) & 255_u32;
        let b = (foreground >> shift) & 255_u32;
        ((a * (4 - weight) + b * weight) / 4_u32) << shift
    };
    channel(0) | channel(8) | channel(16)
}

/// Apply only to application-owned controls. The native scroll ranges, hit-test
/// geometry, accessibility objects and drag loop remain owned by Windows.
pub fn apply_tree(window: HWND, style: Style) {
    if window.is_null() {
        return;
    }
    unsafe extern "system" fn child(window: HWND, style: LPARAM) -> i32 {
        apply_if_supported(window, unsafe { *(style as *const Style) });
        1
    }
    apply_if_supported(window, style);
    unsafe { EnumChildWindows(window, Some(child), (&raw const style) as LPARAM) };
}

fn apply_if_supported(window: HWND, style: Style) {
    let mut class = [0u16; 32];
    let length = unsafe { GetClassNameW(window, class.as_mut_ptr(), class.len() as i32) } as usize;
    if ["SysListView32", "SysTreeView32", "ListBox"]
        .iter()
        .any(|name| name.encode_utf16().eq(class[..length].iter().copied()))
    {
        apply(window, style);
    }
}

pub fn apply(window: HWND, style: Style) {
    if window.is_null() {
        return;
    }
    if let Some(state) = attached(window) {
        if state.style.replace(style) != style {
            state.invalidate();
        }
        state.sync(false);
        return;
    }
    let state = Rc::new(State {
        target: window,
        parent: Cell::new(unsafe { GetParent(window) }),
        style: Cell::new(style),
        bars: [Cell::default(), Cell::default()],
        geometry: [Cell::default(), Cell::default()],
        hot: Cell::new(None),
        syncing: Cell::new(false),
        alive: Cell::new(true),
    });
    let registered = Rc::into_raw(Rc::clone(&state));
    if unsafe { SetWindowSubclass(window, Some(target_proc), SUBCLASS, registered as usize) } == 0 {
        unsafe { drop(Rc::from_raw(registered)) };
        return;
    }
    // Keep native painting behind the visual layer, including during the
    // system's modal thumb-tracking loop.
    unsafe {
        let bits = GetWindowLongW(window, GWL_STYLE) as u32;
        if bits & WS_CLIPSIBLINGS == 0 {
            SetWindowLongW(window, GWL_STYLE, (bits | WS_CLIPSIBLINGS) as i32);
        }
    }
    state.sync(false);
}

fn attached(window: HWND) -> Option<Rc<State>> {
    let mut data = 0;
    if unsafe { GetWindowSubclass(window, Some(target_proc), SUBCLASS, &mut data) } == 0 {
        return None;
    }
    // Keep a reference while painting or repositioning can dispatch window messages.
    let pointer = data as *const State;
    unsafe {
        Rc::increment_strong_count(pointer);
        Some(Rc::from_raw(pointer))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Geometry {
    rect: [i32; 4],
    thumb: Option<[i32; 2]>,
    hot: bool,
}

struct State {
    target: HWND,
    parent: Cell<HWND>,
    style: Cell<Style>,
    bars: [Cell<HWND>; 2],
    geometry: [Cell<Option<Geometry>>; 2],
    hot: Cell<Option<usize>>,
    syncing: Cell<bool>,
    alive: Cell<bool>,
}

impl State {
    fn native_geometry(&self, axis: usize) -> Option<Geometry> {
        let mut info = SCROLLBARINFO {
            cbSize: size_of::<SCROLLBARINFO>() as u32,
            ..Default::default()
        };
        let (style, object) = if AXES[axis] {
            (WS_VSCROLL, OBJID_VSCROLL)
        } else {
            (WS_HSCROLL, OBJID_HSCROLL)
        };
        unsafe {
            if GetWindowLongW(self.target, GWL_STYLE) as u32 & style == 0
                || GetScrollBarInfo(self.target, object, &mut info) == 0
                || info.rgstate[0] & (STATE_SYSTEM_INVISIBLE | STATE_SYSTEM_OFFSCREEN) != 0
            {
                return None;
            }
            MapWindowPoints(
                null_mut(),
                self.parent.get(),
                (&raw mut info.rcScrollBar).cast(),
                2,
            );
        }
        let RECT {
            left,
            top,
            right,
            bottom,
        } = info.rcScrollBar;
        if right <= left || bottom <= top {
            return None;
        }
        let length = if AXES[axis] {
            bottom - top
        } else {
            right - left
        };
        let thumb = (info.rgstate[3] & (STATE_SYSTEM_UNAVAILABLE | STATE_SYSTEM_INVISIBLE) == 0)
            .then_some([
                info.xyThumbTop.clamp(0, length),
                info.xyThumbBottom.clamp(0, length),
            ]);
        Some(Geometry {
            rect: [left, top, right, bottom],
            thumb,
            hot: self.hot.get() == Some(axis)
                || info.rgstate[3] & (STATE_SYSTEM_PRESSED | STATE_SYSTEM_HOTTRACKED) != 0,
        })
    }

    fn sync(&self, restack: bool) {
        if !self.alive.get() || self.syncing.replace(true) {
            return;
        }
        let parent = unsafe { GetParent(self.target) };
        if self.parent.replace(parent) != parent {
            self.destroy_bars();
        }
        let visible = !parent.is_null() && unsafe { IsWindowVisible(self.target) } != 0;
        let mut geometry = if visible {
            [self.native_geometry(0), self.native_geometry(1)]
        } else {
            [None; 2]
        };
        if let [Some(vertical), Some(horizontal)] = &mut geometry
            && vertical.rect[3] == horizontal.rect[1]
        {
            // The unused corner belongs to the track background.
            vertical.rect[3] = horizontal.rect[3];
        }
        for (axis, geometry) in geometry.into_iter().enumerate() {
            let old = self.geometry[axis].replace(geometry);
            let mut bar = self.bars[axis].get();
            if let Some(geometry) = geometry {
                let created = bar.is_null();
                if created {
                    bar = create_bar(parent, self.target, axis);
                    self.bars[axis].set(bar);
                }
                if !bar.is_null() {
                    if restack || created || old.is_none_or(|old| old.rect != geometry.rect) {
                        let [left, top, right, bottom] = geometry.rect;
                        unsafe {
                            SetWindowPos(
                                bar,
                                HWND_TOP,
                                left,
                                top,
                                right - left,
                                bottom - top,
                                SWP_NOACTIVATE | SWP_SHOWWINDOW,
                            );
                        }
                    }
                    if old != Some(geometry) || created {
                        unsafe { InvalidateRect(bar, null(), 0) };
                    }
                }
            } else if old.is_some() && !bar.is_null() {
                unsafe { ShowWindow(bar, SW_HIDE) };
            }
        }
        self.syncing.set(false);
    }

    fn invalidate(&self) {
        for bar in self.bars.iter().map(Cell::get).filter(|bar| !bar.is_null()) {
            unsafe { InvalidateRect(bar, null(), 0) };
        }
    }

    fn destroy_bars(&self) {
        for (bar, geometry) in self.bars.iter().zip(&self.geometry) {
            geometry.set(None);
            let bar = bar.replace(null_mut());
            if !bar.is_null() {
                unsafe { DestroyWindow(bar) };
            }
        }
    }
}

unsafe extern "system" fn target_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    data: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        unsafe { RemoveWindowSubclass(window, Some(target_proc), subclass) };
        let state = unsafe { Rc::from_raw(data as *const State) };
        state.alive.set(false);
        state.destroy_bars();
    } else if matches!(
        message,
        WM_PAINT
            | WM_NCPAINT
            | WM_WINDOWPOSCHANGED
            | WM_SHOWWINDOW
            | WM_HSCROLL
            | WM_VSCROLL
            | WM_MOUSEWHEEL
            | WM_MOUSEHWHEEL
            | WM_KEYDOWN
            | WM_NCMOUSEMOVE
            | WM_NCMOUSELEAVE
            | WM_CAPTURECHANGED
    ) {
        let pointer = data as *const State;
        unsafe { Rc::increment_strong_count(pointer) };
        let state = unsafe { Rc::from_raw(pointer) };
        let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
        match message {
            WM_NCMOUSEMOVE => {
                let hot = match wparam as u32 {
                    HTVSCROLL => Some(0),
                    HTHSCROLL => Some(1),
                    _ => None,
                };
                if state.hot.replace(hot) != hot && hot.is_some() {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_NONCLIENT | TME_LEAVE,
                        hwndTrack: window,
                        dwHoverTime: 0,
                    };
                    unsafe { TrackMouseEvent(&mut track) };
                }
            }
            WM_NCMOUSELEAVE | WM_CAPTURECHANGED => state.hot.set(None),
            _ => {}
        }
        state.sync(message == WM_WINDOWPOSCHANGED);
        return result;
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

fn create_bar(parent: HWND, target: HWND, axis: usize) -> HWND {
    let instance = unsafe { GetModuleHandleW(null()) };
    let class = WNDCLASSW {
        hInstance: instance,
        lpfnWndProc: Some(bar_proc),
        cbWndExtra: size_of::<isize>() as i32,
        lpszClassName: CLASS,
        ..Default::default()
    };
    if unsafe { RegisterClassW(&class) } == 0
        && std::io::Error::last_os_error().raw_os_error() != Some(ERROR_CLASS_ALREADY_EXISTS as i32)
    {
        return null_mut();
    }
    let bar = unsafe {
        CreateWindowExW(
            WS_EX_NOPARENTNOTIFY,
            CLASS,
            null(),
            WS_CHILD | WS_CLIPSIBLINGS,
            0,
            0,
            0,
            0,
            parent,
            null_mut(),
            instance,
            null(),
        )
    };
    if !bar.is_null() {
        unsafe {
            SetWindowLongPtrW(bar, GWLP_USERDATA, target as isize);
            SetWindowLongPtrW(bar, 0, axis as isize);
        }
    }
    bar
}

unsafe extern "system" fn bar_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        // The actual scrollbar is the sibling immediately behind this layer.
        WM_NCHITTEST => return HTTRANSPARENT as isize,
        WM_ERASEBKGND => return 1,
        WM_PAINT | WM_PRINTCLIENT => {
            let mut paint = PAINTSTRUCT::default();
            let dc = if message == WM_PAINT {
                unsafe { BeginPaint(window, &mut paint) }
            } else {
                wparam as HDC
            };
            let target = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as HWND;
            let axis = unsafe { GetWindowLongPtrW(window, 0) } as usize;
            if !dc.is_null()
                && let Some(state) = attached(target)
                && let Some(geometry) = state.geometry[axis].get()
            {
                let mut bounds = RECT::default();
                unsafe { GetClientRect(window, &mut bounds) };
                crate::workbench::buffered(dc, bounds, |dc| state.style.get().paint(
                    dc,
                    bounds,
                    AXES[axis],
                    geometry.thumb,
                    geometry.hot,
                    dpi::window_dpi(window),
                ));
            }
            if message == WM_PAINT {
                unsafe { EndPaint(window, &paint) };
            }
            return 0;
        }
        _ => {}
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}
