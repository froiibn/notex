use crate::ui_text::tr_w;
use std::{
    io,
    ptr::{null, null_mut},
};

use windows_sys::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::*,
        UI::{
            Controls::*,
            Input::KeyboardAndMouse::{
                GetFocus, GetKeyState, SetFocus, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
                VK_ESCAPE, VK_RETURN, VK_SHIFT, VK_TAB,
            },
            Shell::{DefSubclassProc, GetWindowSubclass, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

use crate::{
    dark_mode, dpi, svg_icons,
    tooltips::Tooltips,
    workbench::{self, Palette},
};

use super::{QUERY_UNITS, send};

const FILTER: usize = 1;
const SORT: usize = 2;
const RELOAD: usize = 3;
const OPTIONS: usize = 4;
const TREE: usize = 5;
const HOT: usize = 1;

pub(super) struct Header {
    window: HWND,
    tooltip: Tooltips,
    pub filter: HWND,
    pub sort: HWND,
    pub reload: HWND,
    pub options: HWND,
}

impl Header {
    pub fn create(parent: HWND, instance: HINSTANCE, tree: HWND) -> io::Result<Self> {
        let window = unsafe {
            CreateWindowExW(
                0,
                w!("STATIC"),
                w!(""),
                WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN,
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
        if window.is_null() {
            return Err(io::Error::last_os_error());
        }
        let result = Self::attach(window, instance, tree);
        if result.is_err() {
            unsafe { DestroyWindow(window) };
        }
        result
    }

    fn attach(window: HWND, instance: HINSTANCE, tree: HWND) -> io::Result<Self> {
        if unsafe { SetWindowSubclass(window, Some(header_proc), 0, 0) } == 0 {
            return Err(io::Error::other(
                "Could not initialize the Function List header",
            ));
        }
        let controls = [
            (FILTER, w!("EDIT"), w!(""), ES_AUTOHSCROLL),
            (SORT, w!("BUTTON"), w!("Sort A–Z"), BS_AUTOCHECKBOX),
            (RELOAD, w!("BUTTON"), w!("Reload"), BS_PUSHBUTTON),
            (OPTIONS, w!("BUTTON"), w!("Options"), BS_PUSHBUTTON),
        ];
        let mut handles = [null_mut(); 4];
        for ((id, class, label, style), handle) in controls.into_iter().zip(&mut handles) {
            let child = unsafe {
                CreateWindowExW(
                    0,
                    class,
                    tr_w(label),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_CLIPSIBLINGS | style as u32,
                    0,
                    0,
                    0,
                    0,
                    window,
                    id as HMENU,
                    instance,
                    null(),
                )
            };
            if child.is_null() {
                return Err(io::Error::last_os_error());
            }
            let linked = unsafe {
                SetWindowSubclass(child, Some(keys), id, tree as usize) != 0
                    && (id == FILTER || SetWindowSubclass(child, Some(button_proc), id, 0) != 0)
            };
            if !linked {
                return Err(io::Error::other(
                    "Could not initialize a Function List control",
                ));
            }
            *handle = child;
        }
        let [filter, sort, reload, options] = handles;
        send(filter, EM_SETLIMITTEXT, QUERY_UNITS - 1, 0);
        if unsafe { SetWindowSubclass(tree, Some(keys), TREE, window as usize) } == 0 {
            return Err(io::Error::other(
                "Could not initialize Function List keyboard navigation",
            ));
        }
        let tooltip = Tooltips::new(window, instance);
        for (button, title) in [
            (sort, w!("Sort A–Z")),
            (reload, w!("Reload function list")),
            (options, w!("Function list options")),
        ] {
            tooltip.add_button(button, tr_w(title));
        }
        Ok(Self {
            window,
            tooltip,
            filter,
            sort,
            reload,
            options,
        })
    }

    pub fn appearance(&self, theme: &dark_mode::Theme) {
        let mode = usize::from(theme.dark()) | (usize::from(theme.high_contrast()) << 1);
        self.tooltip.appearance(Palette::new(theme));
        unsafe {
            SetWindowSubclass(self.window, Some(header_proc), 0, mode);
            RedrawWindow(
                self.window,
                null(),
                null_mut(),
                RDW_INVALIDATE | RDW_ALLCHILDREN,
            );
        }
    }

    pub fn layout(&self, bounds: RECT, dpi: u32, visible: bool) -> i32 {
        if !visible {
            unsafe { ShowWindow(self.window, SW_HIDE) };
            return 0;
        }
        let width = (bounds.right - bounds.left).max(0);
        let layout = Layout::new(width, dpi);
        let height = layout.height.min((bounds.bottom - bounds.top).max(0));
        let s = |px| dpi::scale(px, dpi);
        let edit_height = s(17);
        let left = (layout.search.left + s(24)).min(layout.search.right);
        let right = (layout.search.right - s(5)).max(left);
        let top = layout.search.top + (layout.search.bottom - layout.search.top - edit_height) / 2;
        let hint = if right - left >= s(70) {
            w!("Find function")
        } else {
            w!("Find")
        };
        send(self.filter, EM_SETCUEBANNER, 0, tr_w(hint) as isize);
        let edit = RECT {
            left,
            top,
            right,
            bottom: top + edit_height,
        };
        unsafe {
            workbench::move_child(self.window, bounds.left, bounds.top, width, height);
            for (child, rect) in [self.filter, self.sort, self.reload, self.options]
                .into_iter()
                .zip([
                    edit,
                    layout.actions[0],
                    layout.actions[1],
                    layout.actions[2],
                ])
            {
                workbench::move_child(
                    child,
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                );
            }
            ShowWindow(self.window, SW_SHOWNA);
        }
        height
    }
}

struct Layout {
    search: RECT,
    actions: [RECT; 3],
    height: i32,
}

impl Layout {
    fn new(width: i32, dpi: u32) -> Self {
        let s = |px| dpi::scale(px, dpi);
        let pad = s(6).min(width / 10);
        let inner = width - 2 * pad;
        let gap = s(4).min(inner / 8);
        let row = s(28);
        let button = s(30).min((inner - 2 * gap) / 3);
        let actions_left = width - pad - 3 * button - 2 * gap;
        let stacked = width < s(235);
        let action_top = if stacked { pad + row + gap } else { pad };
        Self {
            search: RECT {
                left: pad,
                top: pad,
                right: if stacked {
                    width - pad
                } else {
                    actions_left - gap
                },
                bottom: pad + row,
            },
            actions: std::array::from_fn(|index| {
                let left = actions_left + index as i32 * (button + gap);
                RECT {
                    left,
                    top: action_top,
                    right: left + button,
                    bottom: action_top + row,
                }
            }),
            height: action_top + row + pad + 1,
        }
    }
}

unsafe extern "system" fn header_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    mode: usize,
) -> LRESULT {
    let palette = Palette::appearance(mode & 1 != 0, mode & 2 != 0);
    match message {
        WM_COMMAND => {
            let notification = (wparam >> 16) as u32;
            if matches!(notification, EN_SETFOCUS | EN_KILLFOCUS) && lparam != 0 {
                unsafe {
                    InvalidateRect(window, null(), 0);
                    InvalidateRect(lparam as HWND, null(), 0);
                }
            } else if matches!(notification, EN_CHANGE | BN_CLICKED) {
                return send(
                    unsafe { GetParent(window) },
                    WM_COMMAND,
                    wparam & 0xffff_0000,
                    lparam,
                );
            }
            return 0;
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT => unsafe {
            let dc = wparam as HDC;
            SetTextColor(dc, palette.text);
            SetBkColor(dc, palette.control);
            SetDCBrushColor(dc, palette.control);
            return GetStockObject(DC_BRUSH) as LRESULT;
        },
        WM_PAINT | WM_PRINTCLIENT => {
            return paint(window, message, wparam, |dc, bounds| {
                let dpi = dpi::window_dpi(window);
                let s = |px| dpi::scale(px, dpi);
                let search = Layout::new(bounds.right, dpi).search;
                workbench::fill(dc, bounds, palette.sidebar);
                let focused = unsafe { GetFocus() == GetDlgItem(window, FILTER as i32) };
                workbench::rounded(
                    dc,
                    search,
                    s(7),
                    palette.control,
                    if focused {
                        palette.accent
                    } else {
                        palette.border
                    },
                );
                svg_icons::draw(
                    dc,
                    "lucide-search",
                    RECT {
                        right: (search.left + s(24)).min(search.right),
                        ..search
                    },
                    s(15),
                    palette.muted,
                );
                workbench::fill(
                    dc,
                    RECT {
                        top: (bounds.bottom - 1).max(0),
                        ..bounds
                    },
                    palette.border,
                );
            });
        }
        WM_ERASEBKGND => return 1,
        WM_NCDESTROY => unsafe {
            RemoveWindowSubclass(window, Some(header_proc), subclass);
        },
        _ => {}
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

unsafe extern "system" fn button_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    kind: usize,
    data: usize,
) -> LRESULT {
    match message {
        WM_PAINT | WM_PRINTCLIENT => {
            return paint(window, message, wparam, |dc, bounds| {
                let mut mode = 0;
                unsafe { GetWindowSubclass(GetParent(window), Some(header_proc), 0, &mut mode) };
                let high_contrast = mode & 2 != 0;
                let palette = Palette::appearance(mode & 1 != 0, high_contrast);
                let dpi = dpi::window_dpi(window);
                let state = send(window, BM_GETSTATE, 0, 0) as u32;
                let checked = kind == SORT && state & BST_CHECKED != 0;
                let focused = state & BST_FOCUS != 0;
                let hot = data & HOT != 0 || state & BST_PUSHED != 0;
                workbench::fill(dc, bounds, palette.sidebar);
                if checked || focused || hot {
                    let background = if checked {
                        palette.selection
                    } else if hot {
                        palette.hover
                    } else {
                        palette.sidebar
                    };
                    let border = if focused { palette.accent } else { background };
                    workbench::rounded(
                        dc,
                        workbench::inset(bounds, 1, 1),
                        dpi::scale(6, dpi),
                        background,
                        border,
                    );
                }
                let color = if high_contrast && (checked || hot) {
                    unsafe { GetSysColor(COLOR_HIGHLIGHTTEXT) }
                } else if checked {
                    palette.accent
                } else {
                    palette.text
                };
                let icon = match kind {
                    SORT => "lucide-arrow-down-a-z",
                    RELOAD => "lucide-rotate-cw",
                    _ => "lucide-settings",
                };
                svg_icons::draw(dc, icon, bounds, dpi::scale(17, dpi), color);
            });
        }
        WM_ERASEBKGND => return 1,
        WM_MOUSEMOVE if data & HOT == 0 => {
            let mut tracker = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: window,
                dwHoverTime: 0,
            };
            unsafe {
                if TrackMouseEvent(&mut tracker) != 0 {
                    SetWindowSubclass(window, Some(button_proc), kind, HOT);
                    InvalidateRect(window, null(), 0);
                }
            }
        }
        WM_MOUSELEAVE => unsafe {
            SetWindowSubclass(window, Some(button_proc), kind, 0);
            InvalidateRect(window, null(), 0);
        },
        WM_NCDESTROY => unsafe {
            RemoveWindowSubclass(window, Some(button_proc), kind);
        },
        _ => {}
    }
    let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
    if matches!(
        message,
        BM_SETCHECK | BM_SETSTATE | WM_SETFOCUS | WM_KILLFOCUS
    ) {
        unsafe { InvalidateRect(window, null(), 0) };
    }
    result
}

fn paint(window: HWND, message: u32, wparam: WPARAM, draw: impl FnOnce(HDC, RECT)) -> LRESULT {
    let mut paint = PAINTSTRUCT::default();
    let dc = if message == WM_PAINT {
        unsafe { BeginPaint(window, &mut paint) }
    } else {
        wparam as HDC
    };
    if !dc.is_null() {
        let mut bounds = RECT::default();
        unsafe { GetClientRect(window, &mut bounds) };
        crate::workbench::buffered(dc, bounds, |dc| draw(dc, bounds));
    }
    if message == WM_PAINT {
        unsafe { EndPaint(window, &paint) };
    }
    0
}

fn paint_hint(window: HWND, message: u32, wparam: WPARAM) -> LRESULT {
    paint(window, message, wparam, |dc, bounds| {
        let mut mode = 0;
        unsafe { GetWindowSubclass(GetParent(window), Some(header_proc), 0, &mut mode) };
        let palette = Palette::appearance(mode & 1 != 0, mode & 2 != 0);
        let mut hint = [0u16; 32];
        send(
            window,
            EM_GETCUEBANNER,
            hint.as_mut_ptr() as usize,
            hint.len() as isize,
        );
        let length = hint
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(hint.len());
        workbench::fill(dc, bounds, palette.control);
        workbench::label(
            dc,
            send(window, WM_GETFONT, 0, 0) as HFONT,
            &hint[..length],
            bounds,
            palette.muted,
            DT_LEFT,
        );
    })
}

unsafe extern "system" fn keys(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    kind: usize,
    linked: usize,
) -> LRESULT {
    match message {
        WM_PAINT | WM_PRINTCLIENT
            if kind == FILTER
                && unsafe { GetFocus() != window && GetWindowTextLengthW(window) == 0 } =>
        {
            return paint_hint(window, message, wparam);
        }
        WM_GETDLGCODE => {
            return unsafe { DefSubclassProc(window, message, wparam, lparam) }
                | DLGC_WANTTAB as isize;
        }
        WM_CHAR if kind == FILTER && wparam == usize::from(VK_ESCAPE) => {
            unsafe { SetWindowTextW(window, w!("")) };
            return 0;
        }
        WM_KEYDOWN if kind == TREE && wparam == usize::from(VK_RETURN) => {
            let item = send(window, TVM_GETNEXTITEM, TVGN_CARET as usize, 0);
            if item != 0 && send(window, TVM_GETNEXTITEM, TVGN_CHILD as usize, item) != 0 {
                send(window, TVM_EXPAND, TVE_TOGGLE as usize, item);
                return 0;
            }
        }
        WM_KEYDOWN if wparam == usize::from(VK_TAB) => {
            let reverse = unsafe { GetKeyState(i32::from(VK_SHIFT)) } < 0;
            let target = match (kind, reverse) {
                (TREE, _) => unsafe {
                    GetDlgItem(
                        linked as HWND,
                        if reverse { OPTIONS } else { FILTER } as i32,
                    )
                },
                (FILTER, true) | (OPTIONS, false) => linked as HWND,
                _ => unsafe {
                    GetDlgItem(
                        GetParent(window),
                        if reverse { kind - 1 } else { kind + 1 } as i32,
                    )
                },
            };
            if !target.is_null() {
                unsafe { SetFocus(target) };
            }
            return 0;
        }
        WM_CHAR if wparam == usize::from(VK_TAB) => return 0,
        WM_NCDESTROY => unsafe {
            RemoveWindowSubclass(window, Some(keys), kind);
        },
        _ => {}
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_layout_keeps_search_and_all_actions_visible() {
        for dpi in [96, 144, 192] {
            let width = dpi::scale(80, dpi);
            let layout = Layout::new(width, dpi);
            assert!(layout.search.right > layout.search.left + dpi::scale(45, dpi));
            assert!(layout.actions[0].top >= layout.search.bottom);
            for action in layout.actions {
                assert!(action.right - action.left >= dpi::scale(17, dpi));
                assert!(action.left >= 0 && action.right <= width && action.bottom < layout.height);
            }
            for pair in layout.actions.windows(2) {
                assert!(pair[0].right < pair[1].left);
            }
            let wide = Layout::new(dpi::scale(300, dpi), dpi);
            assert_eq!(wide.search.top, wide.actions[0].top);
            assert!(wide.search.right < wide.actions[0].left);
        }
    }
}
