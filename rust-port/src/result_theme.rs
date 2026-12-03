use std::sync::Mutex;

use windows_sys::Win32::Foundation::{COLORREF, HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Controls::{
    DRAWITEMSTRUCT, ODS_COMBOBOXEDIT, ODS_DISABLED, ODS_FOCUS, ODS_NOFOCUSRECT, ODS_SELECTED,
    ODT_COMBOBOX,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::send;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Pair {
    pub(crate) text: COLORREF,
    pub(crate) background: COLORREF,
}

impl Pair {
    pub(crate) const fn new(text: COLORREF, background: COLORREF) -> Self {
        Self { text, background }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Colors {
    pub(crate) body: Pair,
    pub(crate) search: Pair,
    pub(crate) file: Pair,
    pub(crate) line_number: COLORREF,
    pub(crate) hit: Pair,
    pub(crate) selection: Pair,
    pub(crate) caret: COLORREF,
}

static THEME: Mutex<Option<Colors>> = Mutex::new(None);

pub(crate) fn install(colors: Option<Colors>, panels: [HWND; 2]) {
    *THEME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = colors;
    for panel in panels.into_iter().filter(|panel| !panel.is_null()) {
        unsafe {
            RedrawWindow(
                panel,
                std::ptr::null(),
                std::ptr::null_mut(),
                RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
            )
        };
    }
}

pub(super) fn custom() -> Option<Colors> {
    *THEME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(crate) fn scrollbar_style(
    palette: crate::workbench::Palette,
) -> crate::native_scrollbars::Style {
    let background = custom().map_or(palette.surface, |colors| colors.body.background);
    crate::native_scrollbars::Style::new(background, palette)
}

fn system_pair(text: SYS_COLOR_INDEX, background: SYS_COLOR_INDEX) -> Pair {
    unsafe { Pair::new(GetSysColor(text), GetSysColor(background)) }
}

pub(super) fn system() -> Colors {
    let body = system_pair(COLOR_WINDOWTEXT, COLOR_WINDOW);
    Colors {
        body,
        search: body,
        file: body,
        line_number: body.text,
        hit: system_pair(COLOR_INFOTEXT, COLOR_INFOBK),
        selection: system_pair(COLOR_HIGHLIGHTTEXT, COLOR_HIGHLIGHT),
        caret: body.background,
    }
}

pub(super) fn row(colors: Colors, state: u32, heading: bool, current: bool) -> Pair {
    if state & ODS_SELECTED != 0 {
        return colors.selection;
    }
    let mut paint = if heading { colors.file } else { colors.body };
    if current && !heading {
        paint.background = colors.caret;
    }
    if state & ODS_DISABLED != 0 {
        paint.text = unsafe { GetSysColor(COLOR_GRAYTEXT) };
    }
    paint
}

pub(super) fn brush(dc: HDC, color: COLORREF) -> HBRUSH {
    unsafe {
        SetDCBrushColor(dc, color);
        GetStockObject(DC_BRUSH) as HBRUSH
    }
}

pub(super) fn fill(dc: HDC, bounds: &RECT, color: COLORREF) {
    unsafe { FillRect(dc, bounds, brush(dc, color)) };
}

pub(super) fn control_color(dc: HDC, pair: Pair) -> HBRUSH {
    unsafe {
        SetTextColor(dc, pair.text);
        SetBkColor(dc, pair.background);
    }
    brush(dc, pair.background)
}

pub(super) fn group(info: &DRAWITEMSTRUCT) -> bool {
    if info.CtlType != ODT_COMBOBOX || info.hDC.is_null() || info.hwndItem.is_null() {
        return false;
    }
    let colors = custom().unwrap_or_else(system);
    let dc = info.hDC;
    let list = info.hwndItem;
    let mut paint = if info.itemState & ODS_SELECTED != 0 && info.itemState & ODS_COMBOBOXEDIT == 0
    {
        colors.selection
    } else {
        colors.search
    };
    if info.itemState & ODS_DISABLED != 0 {
        paint.text = unsafe { GetSysColor(COLOR_GRAYTEXT) };
    }
    let saved = unsafe { SaveDC(dc) };
    if saved == 0 {
        return false;
    }
    fill(dc, &info.rcItem, paint.background);
    if info.itemID != u32::MAX {
        let index = info.itemID as usize;
        let length = send(list, CB_GETLBTEXTLEN, index, 0);
        if (0..=1024).contains(&length) {
            let mut text = vec![0; length as usize + 1];
            let copied = send(list, CB_GETLBTEXT, index, text.as_mut_ptr() as isize);
            if copied >= 0 {
                let mut bounds = info.rcItem;
                bounds.left += crate::dpi::scale(3, crate::dpi::window_dpi(list));
                let font = send(list, WM_GETFONT, 0, 0);
                unsafe {
                    if font != 0 {
                        SelectObject(dc, font as _);
                    }
                    SetTextColor(dc, paint.text);
                    SetBkMode(dc, TRANSPARENT as i32);
                    DrawTextW(
                        dc,
                        text.as_mut_ptr(),
                        copied as i32,
                        &mut bounds,
                        DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
                    );
                }
            }
        }
    }
    if info.itemState & ODS_FOCUS != 0 && info.itemState & ODS_NOFOCUSRECT == 0 {
        unsafe { DrawFocusRect(dc, &info.rcItem) };
    }
    unsafe { RestoreDC(dc, saved) };
    true
}
