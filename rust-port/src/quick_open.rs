use std::{
    cell::Cell,
    ffi::OsStr,
    io,
    ptr::{null, null_mut},
};

use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::{DRAWITEMSTRUCT, EM_SETLIMITTEXT, ODS_FOCUS, ODS_SELECTED},
            Input::KeyboardAndMouse::{SetFocus, VK_DOWN, VK_RETURN, VK_UP},
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

use crate::{
    document_switcher::{Entry, Target},
    dpi, svg_icons,
    workbench::{self, Palette},
};

const EDIT: i32 = 1_100;
const LIST: i32 = 1_101;
const CLOSE: i32 = 1_102;
const COMMIT: u32 = WM_APP + 1;

pub fn open(owner: HWND, palette: Palette, entries: Vec<Entry>) -> io::Result<Option<Target>> {
    let compact = DLGTEMPLATE {
        style: WS_POPUP | WS_CLIPCHILDREN,
        dwExtendedStyle: WS_EX_TOOLWINDOW,
        cdit: 0,
        cx: 306,
        cy: 173,
        ..Default::default()
    };
    #[repr(C)]
    struct Dialog {
        template: DLGTEMPLATE,
        menu: u16,
        class: u16,
        title: u16,
    }
    let dialog = Dialog {
        template: compact,
        menu: 0,
        class: 0,
        title: 0,
    };
    let metrics = dpi::Metrics::for_window(owner);
    let brush = unsafe { CreateSolidBrush(palette.control) };
    if brush.is_null() {
        return Err(io::Error::last_os_error());
    }
    let entries = entries
        .into_iter()
        .map(|entry| {
            let label = entry.label.to_string_lossy().into_owned();
            let name = std::path::Path::new(&entry.label)
                .file_name()
                .and_then(OsStr::to_str)
                .unwrap_or(&label)
                .to_owned();
            let parent = std::path::Path::new(&entry.label)
                .parent()
                .and_then(|path| path.to_str())
                .unwrap_or("")
                .to_owned();
            Item {
                target: entry.target,
                query: label.to_lowercase(),
                name: name.encode_utf16().collect(),
                parent: parent.encode_utf16().collect(),
            }
        })
        .collect();
    let state = State {
        entries,
        metrics,
        palette,
        brush,
        selected: Cell::new(None),
    };
    let code = unsafe {
        DialogBoxIndirectParamW(
            GetModuleHandleW(null()),
            &dialog.template,
            owner,
            Some(procedure),
            &raw const state as isize,
        )
    };
    unsafe {
        DeleteObject(brush);
    }
    if code == -1 {
        Err(io::Error::last_os_error())
    } else {
        Ok(state.selected.get())
    }
}

struct Item {
    target: Target,
    query: String,
    name: Vec<u16>,
    parent: Vec<u16>,
}
struct State {
    entries: Vec<Item>,
    metrics: dpi::Metrics,
    palette: Palette,
    brush: HBRUSH,
    selected: Cell<Option<Target>>,
}

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_INITDIALOG {
        let state = unsafe { &*(lparam as *const State) };
        unsafe {
            SetWindowLongPtrW(window, GWLP_USERDATA, lparam);
        }
        if !initialize(window, state) {
            unsafe {
                EndDialog(window, -1);
            }
        }
        return 0;
    }
    let state = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *const State;
    let Some(state) = (unsafe { state.as_ref() }) else {
        return 0;
    };
    match message {
        WM_COMMAND => {
            match (wparam as u16 as i32, (wparam >> 16) as u16 as u32) {
                (EDIT, EN_CHANGE) => filter(window, state),
                (LIST, LBN_DBLCLK) => unsafe {
                    PostMessageW(window, COMMIT, 0, 0);
                },
                (CLOSE, _) | (IDCANCEL, _) => unsafe {
                    EndDialog(window, 0);
                },
                _ => return 0,
            }
            1
        }
        WM_DRAWITEM if lparam != 0 => {
            let draw = unsafe { &*(lparam as *const DRAWITEMSTRUCT) };
            if draw.CtlID == LIST as u32 {
                draw_row(state, draw);
                1
            } else if draw.CtlID == CLOSE as u32 {
                let hot = draw.itemState & (ODS_SELECTED | ODS_FOCUS) != 0;
                let palette = state.palette;
                workbench::fill(draw.hDC, draw.rcItem, palette.control);
                if hot {
                    workbench::rounded(
                        draw.hDC,
                        workbench::inset(draw.rcItem, 1, 1),
                        state.metrics.scale(8),
                        palette.hover,
                        palette.accent,
                    );
                }
                svg_icons::draw(
                    draw.hDC,
                    "close",
                    draw.rcItem,
                    state.metrics.scale(17),
                    palette.muted,
                );
                1
            } else {
                0
            }
        }
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let dc = unsafe { BeginPaint(window, &mut paint) };
            if !dc.is_null() {
                paint_dialog(window, dc, state);
            }
            unsafe {
                EndPaint(window, &paint);
            }
            1
        }
        WM_ERASEBKGND => 1,
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX | WM_CTLCOLORSTATIC => {
            unsafe {
                SetTextColor(wparam as HDC, state.palette.text);
                SetBkColor(wparam as HDC, state.palette.control);
            }
            state.brush as isize
        }
        WM_CLOSE => {
            unsafe {
                EndDialog(window, 0);
            }
            1
        }
        COMMIT => {
            let listing = unsafe { GetDlgItem(window, LIST) };
            let index = send(listing, LB_GETCURSEL, 0, 0);
            if index != LB_ERR as isize {
                let index = send(listing, LB_GETITEMDATA, index as usize, 0) as usize;
                if let Some(item) = state.entries.get(index) {
                    state.selected.set(Some(item.target));
                    unsafe {
                        EndDialog(window, 1);
                    }
                }
            }
            1
        }
        _ => 0,
    }
}

fn initialize(window: HWND, state: &State) -> bool {
    unsafe {
        SetWindowTextW(window, crate::ui_text::tr_w(w!("Go to open file")));
    }
    let s = |v| state.metrics.scale(v);
    let mut area = RECT::default();
    let owner = unsafe { GetWindow(window, GW_OWNER) };
    unsafe {
        GetWindowRect(owner, &mut area);
    }
    let width = (area.right - area.left - s(24)).clamp(s(280), s(576));
    let height = s(66 + 38 * state.entries.len().clamp(3, 7) as i32)
        .min((area.bottom - area.top - s(42)).max(s(150)));
    unsafe {
        SetWindowPos(
            window,
            null_mut(),
            area.left + (area.right - area.left - width) / 2,
            area.top + s(71),
            width,
            height,
            SWP_NOZORDER,
        );
    }
    unsafe {
        GetClientRect(window, &mut area);
    }
    let create = |id, class, title, style, x, y, width, height| unsafe {
        CreateWindowExW(
            0,
            class,
            crate::ui_text::tr_w(title),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | style,
            x,
            s(y),
            width,
            height,
            window,
            id as usize as HMENU,
            GetModuleHandleW(null()),
            null(),
        )
    };
    let edit = create(
        EDIT,
        w!("EDIT"),
        w!("Filter open files"),
        ES_AUTOHSCROLL as u32,
        s(42),
        15,
        (area.right - s(98)).max(1),
        s(25),
    );
    let list = create(
        LIST,
        w!("LISTBOX"),
        w!("Matching open files"),
        WS_VSCROLL | LBS_OWNERDRAWFIXED as u32 | LBS_NOTIFY as u32 | LBS_NOINTEGRALHEIGHT as u32,
        s(12),
        52,
        (area.right - s(24)).max(1),
        (area.bottom - s(65)).max(1),
    );
    let close = create(
        CLOSE,
        w!("BUTTON"),
        w!("Close open file picker"),
        BS_OWNERDRAW as u32,
        area.right - s(43),
        11,
        s(31),
        s(29),
    );
    if [edit, list, close].iter().any(|window| window.is_null()) {
        return false;
    }
    crate::dark_mode::style_popup(window, list);
    crate::tooltips::apply_buttons(window, state.palette);
    crate::native_scrollbars::apply(
        list,
        crate::native_scrollbars::Style::new(state.palette.control, state.palette),
    );
    for child in [edit, list, close] {
        state.metrics.apply_font(child);
    }
    send(edit, WM_SETTEXT, 0, w!("") as isize);
    send(edit, EM_SETLIMITTEXT, 512, 0);
    send(edit, 0x1501, 1, crate::ui_text::tr_w(w!("Filter open files")) as isize);
    send(list, LB_SETITEMHEIGHT, 0, s(38) as isize);
    for child in [edit, list] {
        if unsafe { SetWindowSubclass(child, Some(keys), 1, window as usize) } == 0 {
            return false;
        }
    }
    filter(window, state);
    unsafe {
        SetFocus(edit);
    }
    true
}

fn filter(window: HWND, state: &State) {
    let field = unsafe { GetDlgItem(window, EDIT) };
    let listing = unsafe { GetDlgItem(window, LIST) };
    if field.is_null() || listing.is_null() {
        return;
    }
    let mut text = [0u16; 513];
    let length = unsafe { GetWindowTextW(field, text.as_mut_ptr(), text.len() as i32) } as usize;
    let query = String::from_utf16_lossy(&text[..length]).to_lowercase();
    send(listing, WM_SETREDRAW, 0, 0);
    send(listing, LB_RESETCONTENT, 0, 0);
    for (index, entry) in state.entries.iter().enumerate() {
        if query
            .split_whitespace()
            .all(|token| entry.query.contains(token))
        {
            send(listing, LB_ADDSTRING, 0, index as isize);
        }
    }
    send(listing, LB_SETCURSEL, 0, 0);
    send(listing, WM_SETREDRAW, 1, 0);
    unsafe {
        InvalidateRect(listing, null(), 1);
        InvalidateRect(window, null(), 0);
    }
}

fn draw_row(state: &State, draw: &DRAWITEMSTRUCT) {
    let Some(entry) = state.entries.get(draw.itemData) else {
        return;
    };
    let palette = state.palette;
    let s = |value| state.metrics.scale(value);
    let item = draw.rcItem;
    workbench::fill(draw.hDC, item, palette.control);
    let selected = draw.itemState & ODS_SELECTED != 0;
    let font = send(draw.hwndItem, WM_GETFONT, 0, 0) as HFONT;
    if selected {
        workbench::rounded(
            draw.hDC,
            workbench::inset(item, s(1), s(2)),
            s(9),
            palette.selection,
            palette.selection,
        );
    }
    svg_icons::draw(
        draw.hDC,
        "file",
        RECT {
            left: item.left + s(9),
            right: item.left + s(27),
            ..item
        },
        s(16),
        palette.accent,
    );
    let body = RECT {
        left: item.left + s(34),
        right: item.right - s(9),
        ..item
    };
    let title = if entry.parent.is_empty() {
        body
    } else {
        RECT {
            top: body.top + s(2),
            bottom: body.top + s(20),
            ..body
        }
    };
    workbench::label(draw.hDC, font, &entry.name, title, palette.text, DT_LEFT);
    if !entry.parent.is_empty() {
        workbench::label(
            draw.hDC,
            font,
            &entry.parent,
            RECT {
                top: title.bottom - s(2),
                bottom: body.bottom - s(2),
                ..body
            },
            palette.muted,
            DT_LEFT,
        );
    }
}

fn paint_dialog(window: HWND, dc: HDC, state: &State) {
    let mut bounds = RECT::default();
    unsafe {
        GetClientRect(window, &mut bounds);
    }
    let palette = state.palette;
    let s = |v| state.metrics.scale(v);
    crate::dark_mode::popup_background(dc, bounds, palette);
    let field = RECT {
        left: s(10),
        right: bounds.right - s(48),
        top: s(9),
        bottom: s(44),
    };
    workbench::rounded(dc, field, s(12), palette.control, palette.accent);
    svg_icons::draw(
        dc,
        "find",
        RECT {
            left: s(18),
            right: s(33),
            ..field
        },
        s(15),
        palette.muted,
    );
    let listing = unsafe { GetDlgItem(window, LIST) };
    let empty = send(listing, LB_GETCOUNT, 0, 0) == 0;
    unsafe {
        ShowWindow(listing, if empty { SW_HIDE } else { SW_SHOWNA });
    }
    if empty {
        let text = crate::ui_text::tr("No matching open files").encode_utf16().collect::<Vec<_>>();
        let font = send(unsafe { GetDlgItem(window, EDIT) }, WM_GETFONT, 0, 0) as HFONT;
        workbench::label(
            dc,
            font,
            &text,
            RECT {
                left: s(19),
                top: s(54),
                bottom: s(94),
                ..bounds
            },
            palette.muted,
            DT_LEFT,
        );
    }
}

unsafe extern "system" fn keys(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    data: usize,
) -> LRESULT {
    let owner = data as HWND;
    match message {
        WM_GETDLGCODE => {
            let key = wparam as u16;
            let default = unsafe { DefSubclassProc(window, message, wparam, lparam) };
            return if matches!(key, VK_RETURN | VK_UP | VK_DOWN) {
                default | DLGC_WANTMESSAGE as isize
            } else {
                default
            };
        }
        WM_KEYDOWN if wparam == usize::from(VK_RETURN) => {
            unsafe {
                PostMessageW(owner, COMMIT, 0, 0);
            }
            return 0;
        }
        WM_KEYDOWN if wparam == usize::from(VK_UP) || wparam == usize::from(VK_DOWN) => {
            let listing = unsafe { GetDlgItem(owner, LIST) };
            let count = send(listing, LB_GETCOUNT, 0, 0);
            if count > 0 {
                let index = send(listing, LB_GETCURSEL, 0, 0).max(0);
                let delta = if wparam == usize::from(VK_DOWN) {
                    1
                } else {
                    -1
                };
                send(
                    listing,
                    LB_SETCURSEL,
                    (index + delta).rem_euclid(count) as usize,
                    0,
                );
            }
            return 0;
        }
        WM_NCDESTROY => unsafe {
            RemoveWindowSubclass(window, Some(keys), subclass);
        },
        _ => {}
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

fn send(window: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { SendMessageW(window, message, wparam, lparam) }
}
