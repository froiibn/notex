//! Paint the native controls that keep light chrome under the Explorer theme.
use std::ptr::null;

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::*,
    UI::{
        Controls::*,
        Input::KeyboardAndMouse::{GetFocus, IsWindowEnabled},
        Shell::{DefSubclassProc, GetWindowSubclass, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

use crate::workbench::{self, Palette};

use super::{Theme, component_palette, custom_components, frame};

pub(super) const SUBCLASS: usize = 0x4e_47;
const TABS: usize = 1;
const COMBO: usize = 2;
const GROUP: usize = 3;
const RADIO: usize = 4;
const PUSH: usize = 5;
const COMBO_LIST: usize = 6;
const CHECK: usize = 7;
const LIST: usize = 8;
const HEADER: usize = 9;
const PROGRESS: usize = 10;
const HOT: *const u16 = windows_sys::w!("notex.Component.Hover");

pub(super) fn install(window: HWND, class: &str, theme: &Theme) {
    let style = unsafe { GetWindowLongW(window, GWL_STYLE) };
    let kind = match class {
        "edit" => {
            theme_edit_frame(window, style as u32, !theme.high_contrast());
            return;
        }
        "systabcontrol32" if style as u32 & TCS_OWNERDRAWFIXED == 0 => TABS,
        "sysheader32" => HEADER,
        // A marquee keeps its native animation.
        "msctls_progress32" if style as u32 & PBS_MARQUEE == 0 => PROGRESS,
        "listbox" if style & (LBS_OWNERDRAWFIXED | LBS_OWNERDRAWVARIABLE) == 0 => {
            theme_edit_frame(window, style as u32, !theme.high_contrast());
            LIST
        }
        "syslistview32" | "systreeview32" => {
            theme_edit_frame(window, style as u32, !theme.high_contrast());
            return;
        }
        "combobox" if matches!(style & CBS_DROPDOWNLIST, CBS_DROPDOWN | CBS_DROPDOWNLIST) => {
            if style & (CBS_OWNERDRAWFIXED | CBS_OWNERDRAWVARIABLE) != 0 {
                return;
            }
            let mut info = combo_info();
            if unsafe { GetComboBoxInfo(window, &mut info) } != 0 {
                theme.theme_explorer(info.hwndList);
                if !info.hwndList.is_null() {
                    theme_edit_frame(info.hwndList,unsafe{GetWindowLongW(info.hwndList,GWL_STYLE)} as u32,!theme.high_contrast());
                    unsafe {
                        SetWindowSubclass(info.hwndList, Some(paint_proc), SUBCLASS, COMBO_LIST)
                    };
                }
            }
            if !theme.high_contrast() { fit_combo(window); }
            COMBO
        }
        "button" if style & BS_BITMAP != 0 => return,
        "button" if style & BS_TYPEMASK == BS_GROUPBOX => GROUP,
        "button" if style & BS_PUSHLIKE == 0
            && matches!(style & BS_TYPEMASK, BS_CHECKBOX | BS_AUTOCHECKBOX | BS_3STATE | BS_AUTO3STATE) => CHECK,
        "button"
            if style & BS_PUSHLIKE != 0
                || matches!(style & BS_TYPEMASK, BS_PUSHBUTTON | BS_DEFPUSHBUTTON) =>
        {
            if style & BS_ICON != 0 { send(window,WM_SYSCOLORCHANGE,0,0); }
            PUSH
        }
        "button"
            if style & BS_PUSHLIKE == 0
                && matches!(style & BS_TYPEMASK, BS_RADIOBUTTON | BS_AUTORADIOBUTTON) =>
        {
            RADIO
        }
        _ => return,
    };
    unsafe { SetWindowSubclass(window, Some(paint_proc), SUBCLASS, kind) };
}

pub(super) unsafe extern "system" fn paint_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    kind: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        unsafe { RemovePropW(window, HOT); RemoveWindowSubclass(window, Some(paint_proc), subclass) };
    }
    let custom = custom_components();
    // Only these change under the pointer. Repainting another control for it is wasted, and a
    // group box lies over the controls inside it.
    if custom && matches!(kind, PUSH | CHECK) && message == WM_MOUSEMOVE && unsafe { GetPropW(window, HOT) }.is_null() {
        unsafe {
            SetPropW(window,HOT,1usize as _);
            let mut track=windows_sys::Win32::UI::Input::KeyboardAndMouse::TRACKMOUSEEVENT {
                cbSize:size_of::<windows_sys::Win32::UI::Input::KeyboardAndMouse::TRACKMOUSEEVENT>() as u32,
                dwFlags:windows_sys::Win32::UI::Input::KeyboardAndMouse::TME_LEAVE,
                hwndTrack:window,dwHoverTime:0 };
            windows_sys::Win32::UI::Input::KeyboardAndMouse::TrackMouseEvent(&mut track);
            InvalidateRect(window,null(),0);
        }
    }
    if message == WM_MOUSELEAVE && !unsafe { RemovePropW(window,HOT) }.is_null() { unsafe { InvalidateRect(window,null(),0); } }
    if custom && matches!(message, WM_PAINT | WM_PRINTCLIENT)
        && !(kind == HEADER && native_header_content(window)) {
        let mut paint = PAINTSTRUCT::default();
        let dc = if message == WM_PAINT {
            unsafe { BeginPaint(window, &mut paint) }
        } else {
            wparam as HDC
        };
        let saved = if dc.is_null() {
            0
        } else {
            unsafe { SaveDC(dc) }
        };
        if saved != 0 {
            // Native item rectangles use physical client coordinates. Draw RTL
            // placement explicitly so glyphs and their text are not mirrored twice.
            unsafe { SetLayout(dc, 0); }
            let mut bounds = RECT::default();
            unsafe { GetClientRect(window, &mut bounds) };
            let palette = component_palette();
            let font = send(window, WM_GETFONT, 0, 0) as HFONT;
            let dpi = crate::dpi::window_dpi(window);
            let draw = |dc: HDC| match kind {
                TABS => tabs(window, dc, bounds, palette, font, dpi),
                COMBO => combo(window, dc, bounds, palette, font, dpi),
                GROUP => group(window, dc, bounds, palette, font, dpi),
                RADIO => radio(window, dc, bounds, palette, font, dpi),
                PUSH => push(window, dc, bounds, palette, font, dpi),
                COMBO_LIST | LIST => combo_list(window, dc, bounds, palette, font, dpi),
                CHECK => check(window, dc, bounds, palette, font, dpi),
                HEADER => header(window, dc, bounds, palette, font, dpi),
                PROGRESS => progress(window, dc, bounds, palette, dpi),
                _ => {}
            };
            // A group box only draws its caption over what is there.
            if message == WM_PAINT && kind != GROUP {
                workbench::buffered(dc, bounds, |dc| {
                    unsafe { SetLayout(dc, 0) };
                    draw(dc);
                });
            } else {
                draw(dc);
            }
            unsafe { RestoreDC(dc, saved) };
        }
        if message == WM_PAINT {
            unsafe { EndPaint(window, &paint) };
        }
        return 0;
    }
    if custom && message == WM_ERASEBKGND {
        return 1;
    }
    // The themed bar animates its light sweep on a timer, drawing over the painted one.
    if custom && kind == PROGRESS && message == WM_TIMER {
        return 0;
    }
    // Moving over a list only matters when it selects or scrolls.
    let rows = || [LB_GETCURSEL, LB_GETTOPINDEX].map(|query| send(window, query, 0, 0));
    let list = custom && matches!(kind, COMBO_LIST | LIST);
    let before = (list && matches!(message, WM_MOUSEMOVE | WM_TIMER)).then(rows);
    // The list draws a new selection at once, in the system's colors and over this skin's
    // picture. Keep it from drawing while it handles input; the change is painted below.
    let quiet = list
        && (matches!(message, WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK | WM_KEYDOWN | WM_CHAR | WM_MOUSEWHEEL | WM_VSCROLL | WM_TIMER)
            || message == WM_MOUSEMOVE && (kind == COMBO_LIST || wparam & 1 != 0));
    if quiet { send(window, WM_SETREDRAW, 0, 0); }
    let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
    if quiet {
        send(window, WM_SETREDRAW, 1, 0);
        // Dragging can select several rows, which the current row does not tell.
        if before.is_none_or(|before| rows() != before || message == WM_MOUSEMOVE && wparam & 1 != 0) {
            unsafe { InvalidateRect(window, null(), 0) };
        }
    }
    if before.is_some() {
        return result;
    }
    if custom && kind == COMBO {
        // The combo box resets its field height and moves its edit child on these.
        if matches!(message, WM_SETFONT | WM_THEMECHANGED) { fit_combo(window); }
        else if matches!(message, WM_SIZE | CB_SETITEMHEIGHT) { center_combo_edit(window); }
    }
    if custom
        && (matches!(
            message,
            WM_SETFOCUS | WM_KILLFOCUS | WM_ENABLE | WM_UPDATEUISTATE
        ) || kind == TABS && matches!(message, TCM_SETCURSEL | WM_LBUTTONUP | WM_KEYDOWN)
            || kind == COMBO && matches!(message, CB_SETCURSEL | CB_SHOWDROPDOWN | WM_KEYDOWN)
            || matches!(kind, RADIO | PUSH | CHECK)
                && matches!(message, BM_SETCHECK | BM_SETSTATE | BM_SETSTYLE)
            || kind == PROGRESS
                && matches!(
                    message,
                    PBM_SETPOS | PBM_DELTAPOS | PBM_STEPIT | PBM_SETRANGE | PBM_SETRANGE32 | PBM_SETSTATE
                )
            || matches!(kind, COMBO_LIST | LIST)
                && matches!(
                    message,
                    LB_SETCURSEL | LB_ADDSTRING | LB_INSERTSTRING | LB_DELETESTRING | LB_RESETCONTENT | LB_SETITEMHEIGHT
                        | LB_SETTOPINDEX
                        | WM_MOUSEMOVE
                        | WM_MOUSEWHEEL
                        | WM_VSCROLL
                        | WM_KEYDOWN
                        | WM_SHOWWINDOW
                ))
    {
        unsafe { InvalidateRect(window, null(), 0) };
    }
    result
}

fn theme_edit_frame(window: HWND, style: u32, dark: bool) {
    let extended = unsafe { GetWindowLongW(window, GWL_EXSTYLE) } as u32;
    let mut original = 0;
    if unsafe { GetWindowSubclass(window, Some(edit_frame_proc), SUBCLASS, &mut original) } == 0 {
        // The dialog manager can supply a sunken client edge in addition to WS_BORDER.
        original = ((style & WS_BORDER) | (extended & WS_EX_CLIENTEDGE)) as usize;
        if original == 0 {
            return;
        }
        // Lists and trees share this frame; only a single-line edit centers its text.
        let centered = style & ES_MULTILINE as u32 == 0 && super::class_name(window).eq_ignore_ascii_case("edit");
        original |= if centered { CENTERED } else { 0 };
        if unsafe { SetWindowSubclass(window, Some(edit_frame_proc), SUBCLASS, original) } == 0 {
            return;
        }
        if centered { recalculate_frame(window); }
    }
    let edge = if dark { WS_BORDER } else { original as u32 };
    let updated = (style & !WS_BORDER) | (edge & WS_BORDER);
    let updated_extended = (extended & !WS_EX_CLIENTEDGE) | (edge & WS_EX_CLIENTEDGE);
    if (updated, updated_extended) != (style, extended) {
        unsafe {
            if updated != style {
                SetWindowLongW(window, GWL_STYLE, updated as i32);
            }
            if updated_extended != extended {
                SetWindowLongW(window, GWL_EXSTYLE, updated_extended as i32);
            }
            SetWindowPos(
                window,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }
}

unsafe extern "system" fn edit_frame_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    data: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        unsafe { RemoveWindowSubclass(window, Some(edit_frame_proc), subclass) };
    }
    let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
    let centered = custom_components() && data & CENTERED != 0;
    if centered {
        match message {
            // A single-line edit draws its text at the top of the client area.
            // Shrink the client area to one line in the middle of the control.
            WM_NCCALCSIZE if lparam != 0 => {
                let client = unsafe { &mut *(lparam as *mut RECT) };
                let spare = client.bottom - client.top - line_height(window);
                if spare > 1 {
                    client.top += spare / 2;
                    client.bottom -= spare - spare / 2;
                }
            }
            // The padding above and below the line still belongs to the field.
            WM_NCHITTEST if matches!(result as u32, HTNOWHERE | HTBORDER) => return HTCLIENT as LRESULT,
            WM_SETFONT => recalculate_frame(window),
            _ => {}
        }
    }
    if custom_components() && matches!(message,WM_NCPAINT | WM_PAINT | WM_SETFOCUS | WM_KILLFOCUS | WM_ENABLE | EM_SETREADONLY) {
        let dc=unsafe{GetWindowDC(window)};
        if !dc.is_null() {
            let mut rect=RECT::default();
            if unsafe{GetWindowRect(window,&mut rect)}!=0 {
                if centered { fill_edit_padding(window,dc,rect); }
                rect.right-=rect.left;rect.bottom-=rect.top;rect.left=0;rect.top=0;
                let palette=component_palette();
                frame(dc,&rect,if unsafe{GetFocus()}==window {palette.accent}else{crate::ui_design::input_border(palette)});
            }
            unsafe{ReleaseDC(window,dc);}
        }
    }
    result
}

/// Marks a framed control as a single-line edit in the frame subclass data,
/// beside the original border styles (which occupy other bits).
const CENTERED: usize = 1;

fn recalculate_frame(window: HWND) {
    unsafe {
        SetWindowPos(window, std::ptr::null_mut(), 0, 0, 0, 0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
    }
}

/// Height of one text line in the control's current font.
fn line_height(window: HWND) -> i32 {
    let dc = unsafe { GetDC(window) };
    if dc.is_null() { return 0; }
    let font = send(window, WM_GETFONT, 0, 0) as HFONT;
    let old = unsafe { SelectObject(dc, if font.is_null() { GetStockObject(DEFAULT_GUI_FONT) } else { font }) };
    let mut metrics = TEXTMETRICW::default();
    unsafe {
        GetTextMetricsW(dc, &mut metrics);
        SelectObject(dc, old);
        ReleaseDC(window, dc);
    }
    metrics.tmHeight
}

/// Paints the bands above and below a centered edit line in the color the
/// owner supplies for the field, so validation and read-only colors continue.
fn fill_edit_padding(window: HWND, dc: HDC, outer: RECT) {
    let mut client = RECT::default();
    unsafe {
        GetClientRect(window, &mut client);
        MapWindowPoints(window, std::ptr::null_mut(), (&raw mut client).cast(), 2);
    }
    let (top, bottom) = (client.top.min(client.bottom) - outer.top, client.top.max(client.bottom) - outer.top);
    let (width, height) = (outer.right - outer.left, outer.bottom - outer.top);
    let style = unsafe { GetWindowLongW(window, GWL_STYLE) };
    let message = if unsafe { IsWindowEnabled(window) } == 0 || style & ES_READONLY != 0 {
        WM_CTLCOLORSTATIC
    } else {
        WM_CTLCOLOREDIT
    };
    let brush = send(unsafe { GetParent(window) }, message, dc as usize, window as isize) as HBRUSH;
    if brush.is_null() { return; }
    for band in [RECT { left: 1, top: 1, right: width - 1, bottom: top },
                 RECT { left: 1, top: bottom, right: width - 1, bottom: height - 1 }] {
        if band.bottom > band.top { unsafe { FillRect(dc, &band, brush) }; }
    }
}

/// Gives a closed combo box the standard control height (14 dialog units of
/// its own font), the same as buttons and single-line inputs beside it.
fn fit_combo(window: HWND) {
    let line = line_height(window);
    let mut bounds = RECT::default();
    if line <= 0 || unsafe { GetWindowRect(window, &mut bounds) } == 0 { return; }
    let style = unsafe { GetWindowLongW(window, GWL_STYLE) };
    // A simple combo box includes its list; only drop-down forms have a closed height.
    if !matches!(style & CBS_DROPDOWNLIST, CBS_DROPDOWN | CBS_DROPDOWNLIST) { return; }
    let target = (line * crate::dialog_layout::CONTROL_HEIGHT as i32 + 4) / 8;
    let field = send(window, CB_GETITEMHEIGHT, usize::MAX, 0) as i32;
    let current = bounds.bottom - bounds.top;
    if field > 0 && current > 0 && current != target && field + target - current > 0 {
        send(window, CB_SETITEMHEIGHT, usize::MAX, (field + target - current) as isize);
    }
    center_combo_edit(window);
}

/// The combo box stretches its edit child over the whole field; keep the text
/// line in the middle like other inputs.
fn center_combo_edit(window: HWND) {
    let mut info = combo_info();
    // A drop-down list has no edit child; some systems report the combo box itself.
    if unsafe { GetComboBoxInfo(window, &mut info) } == 0
        || info.hwndItem.is_null()
        || unsafe { GetParent(info.hwndItem) } != window
    {
        return;
    }
    let line = line_height(info.hwndItem);
    let item = info.rcItem;
    let spare = item.bottom - item.top - line;
    let mut current = RECT::default();
    unsafe {
        GetWindowRect(info.hwndItem, &mut current);
        MapWindowPoints(std::ptr::null_mut(), window, (&raw mut current).cast(), 2);
    }
    let top = item.top + spare.max(0) / 2;
    let height = line.min(item.bottom - item.top);
    if line > 0 && (current.top.min(current.bottom) != top || (current.bottom - current.top).abs() != height) {
        unsafe {
            SetWindowPos(info.hwndItem, std::ptr::null_mut(), item.left, top, item.right - item.left, height,
                SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}

fn tabs(window: HWND, dc: HDC, bounds: RECT, palette: Palette, font: HFONT, dpi: u32) {
    // The tabs of the panels below the document list belong to that column.
    let column = crate::builtin_panels::beside_documents(window);
    let sidebar = crate::ui_design::sidebar(palette);
    workbench::fill(dc, bounds, if column { palette.sidebar } else { palette.surface });
    let selected = send(window, TCM_GETCURSEL, 0, 0);
    let focused = unsafe { GetFocus() == window };
    for index in 0..send(window, TCM_GETITEMCOUNT, 0, 0).max(0) as usize {
        let mut rect = RECT::default();
        if send(window, TCM_GETITEMRECT, index, &raw mut rect as isize) == 0 {
            continue;
        }
        let mut text = [0_u16; 128];
        let mut item = TCITEMW {
            mask: TCIF_TEXT,
            pszText: text.as_mut_ptr(),
            cchTextMax: text.len() as i32,
            ..Default::default()
        };
        if send(window, TCM_GETITEMW, index, &raw mut item as isize) == 0 {
            continue;
        }
        let length = text
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(text.len());
        if selected == index as isize {
            let fill = if column { sidebar.active } else { palette.selection };
            workbench::rounded(
                dc,
                workbench::inset(rect, 1, 1),
                crate::dpi::scale(4, dpi),
                fill,
                if focused { palette.accent } else { fill },
            );
        }
        workbench::label(
            dc,
            font,
            &text[..length],
            workbench::inset(rect, 3, 1),
            palette.text,
            DT_CENTER,
        );
    }
}

fn combo(window: HWND, dc: HDC, bounds: RECT, palette: Palette, font: HFONT, dpi: u32) {
    let mut info = combo_info();
    if unsafe { GetComboBoxInfo(window, &mut info) } == 0 {
        return;
    }
    let style = unsafe { GetWindowLongW(window, GWL_STYLE) };
    let editable = style & CBS_DROPDOWNLIST == CBS_DROPDOWN;
    if editable && !info.hwndItem.is_null() {
        let mut edit = RECT::default();
        unsafe {
            GetWindowRect(info.hwndItem, &mut edit);
            MapWindowPoints(std::ptr::null_mut(), window, (&raw mut edit).cast(), 2);
            ExcludeClipRect(dc, edit.left.min(edit.right), edit.top, edit.left.max(edit.right), edit.bottom)
        };
    }
    workbench::fill(dc, bounds, palette.control);
    let focus = unsafe { GetFocus() };
    let border = if focus == window || editable && !focus.is_null() && focus == info.hwndItem {
        palette.accent
    } else {
        crate::ui_design::input_border(palette)
    };
    frame(dc, &bounds, border);
    let color = foreground(window, palette);
    if !editable {
        let mut text = [0_u16; 512];
        let length = title(window, &mut text);
        workbench::label(
            dc,
            font,
            &text[..length],
            workbench::inset(info.rcItem, 3, 0),
            color,
            if rtl(window) { DT_RIGHT | DT_RTLREADING } else { DT_LEFT },
        );
    }
    crate::svg_icons::draw(
        dc,
        "chevron-down",
        info.rcButton,
        crate::dpi::scale(13, dpi),
        color,
    );
}

fn combo_list(window: HWND, dc: HDC, bounds: RECT, palette: Palette, font: HFONT, dpi: u32) {
    workbench::fill(dc, bounds, palette.control);
    let selected = send(window, LB_GETCURSEL, 0, 0);
    let count = send(window, LB_GETCOUNT, 0, 0).max(0) as usize;
    let multiple = unsafe { GetWindowLongW(window,GWL_STYLE) } & (LBS_MULTIPLESEL | LBS_EXTENDEDSEL) != 0;
    let first = send(window, LB_GETTOPINDEX, 0, 0).max(0) as usize;
    for index in first..count {
        let mut row = RECT::default();
        if send(window, LB_GETITEMRECT, index, &raw mut row as isize) == LB_ERR as isize
            || row.top >= bounds.bottom
        {
            break;
        }
        let row_selected = if multiple { send(window,LB_GETSEL,index,0)>0 } else { selected==index as isize };
        if row_selected {
            workbench::fill(dc, row, palette.selection);
        }
        let length = send(window, LB_GETTEXTLEN, index, 0);
        if !(1..=32_768).contains(&length) {
            continue;
        }
        let mut text = vec![0; length as usize + 1];
        if send(window, LB_GETTEXT, index, text.as_mut_ptr() as isize) == length {
            let value=&text[..length as usize];
            let content=workbench::inset(row,crate::dpi::scale(8,dpi),0);
            if let Some(tab)=value.iter().position(|&c|c==9) {
                let mirrored=rtl(window);
                let split=content.left+(content.right-content.left)*if mirrored{2}else{3}/5;
                let label=if mirrored {RECT{left:split+crate::dpi::scale(8,dpi),..content}}
                    else{RECT{right:split-crate::dpi::scale(8,dpi),..content}};
                let detail=if mirrored{RECT{right:split,..content}}else{RECT{left:split,..content}};
                let align=if mirrored{DT_RIGHT|DT_RTLREADING}else{DT_LEFT};
                workbench::label(dc,font,&value[..tab],label,palette.text,align);
                workbench::label(dc,font,&value[tab+1..],detail,
                    if row_selected{palette.text}else{palette.muted},align);
            } else {
                workbench::label(dc,font,value,content,palette.text,if rtl(window){DT_RIGHT|DT_RTLREADING}else{DT_LEFT});
            }
        }
    }
}

fn group(window: HWND, dc: HDC, bounds: RECT, palette: Palette, font: HFONT, dpi: u32) {
    let mut text = [0_u16; 256];
    let length = title(window, &mut text);
    let unit = crate::dpi::scale(6, dpi);
    let old_font = if font.is_null() {
        unsafe { SelectObject(dc, GetStockObject(DEFAULT_GUI_FONT)) }
    } else {
        unsafe { SelectObject(dc, font) }
    };
    let mut extent = RECT::default();
    unsafe {
        DrawTextW(dc, text.as_ptr(), length as i32, &mut extent, DT_CALCRECT | DT_SINGLELINE);
        SelectObject(dc, old_font);
    }
    let caption = RECT {
        left: if rtl(window){(bounds.right-extent.right-unit*2).max(0)}else{unit},
        top: 0,
        right: if rtl(window){bounds.right-unit}else{(extent.right + unit * 2).min(bounds.right)},
        bottom: extent.bottom.max(unit * 2),
    };
    let outline = RECT { left: if rtl(window){0}else{caption.right+unit}, top: caption.bottom / 2,
        right: if rtl(window){caption.left-unit}else{bounds.right}, bottom: caption.bottom / 2 + 1 };
    workbench::fill(dc, outline, palette.border);
    button_caption(
        window,
        dc,
        font,
        &text[..length],
        caption,
        foreground(window, palette),
        if rtl(window){DT_RIGHT|DT_RTLREADING}else{DT_LEFT},
    );
}

fn radio(window: HWND, dc: HDC, bounds: RECT, palette: Palette, font: HFONT, dpi: u32) {
    let scale = |n| crate::dpi::scale(n, dpi);
    workbench::fill(dc, bounds, palette.surface);
    let state = send(window, BM_GETSTATE, 0, 0) as u32;
    let checked = send(window, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
    let size = scale(crate::ui_design::ICON_SIZE).min(bounds.bottom);
    let y = (bounds.bottom - size) / 2;
    let x = if rtl(window){bounds.right-size}else{0};
    let color = foreground(window, palette);
    let edge = if checked || state & BST_FOCUS != 0 {
        palette.accent
    } else {
        crate::ui_design::input_border(palette)
    };
    workbench::rounded(
        dc,
        RECT {
            left: x,
            top: y,
            right: x+size,
            bottom: y + size,
        },
        size,
        palette.control,
        edge,
    );
    if checked {
        let inner = scale(3);
        workbench::rounded(
            dc,
            RECT {
                left: x+inner,
                top: y + inner,
                right: x+size-inner,
                bottom: y + size - inner,
            },
            size,
            edge,
            edge,
        );
    }
    let mut text = [0_u16; 256];
    let length = title(window, &mut text);
    let text_bounds = if rtl(window){RECT{right:x-scale(6),..bounds}}else{RECT{left:size+scale(6),..bounds}};
    button_caption(window, dc, font, &text[..length], text_bounds, color, if rtl(window){DT_RIGHT|DT_RTLREADING}else{DT_LEFT});
    if state & BST_FOCUS != 0 && send(window, WM_QUERYUISTATE, 0, 0) as u32 & UISF_HIDEFOCUS == 0 {
        frame(dc, &text_bounds, palette.accent);
    }
}

// Button captions contain native Alt access-key markers. The workbench label
// renderer intentionally uses DT_NOPREFIX for filenames and other literal data.
fn button_caption(window: HWND, dc: HDC, font: HFONT, text: &[u16], mut bounds: RECT, color: u32, alignment: u32) {
    if bounds.right <= bounds.left || bounds.bottom <= bounds.top { return; }
    let mnemonic = if send(window, WM_QUERYUISTATE, 0, 0) as u32 & UISF_HIDEACCEL != 0 {
        DT_HIDEPREFIX
    } else { 0 };
    unsafe {
        let old_font = SelectObject(dc, if font.is_null() { GetStockObject(DEFAULT_GUI_FONT) } else { font });
        let old_mode = SetBkMode(dc, TRANSPARENT as i32);
        let old_color = SetTextColor(dc, color);
        DrawTextW(dc, text.as_ptr(), text.len() as i32, &mut bounds,
            alignment | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | mnemonic);
        SetTextColor(dc, old_color);
        SetBkMode(dc, old_mode);
        SelectObject(dc, old_font);
    }
}

fn foreground(window: HWND, palette: Palette) -> u32 {
    crate::ui_design::foreground(unsafe { IsWindowEnabled(window) } != 0, palette)
}

fn push(window: HWND, dc: HDC, bounds: RECT, palette: Palette, font: HFONT, dpi: u32) {
    workbench::fill(dc, bounds, palette.surface);
    let state = send(window, BM_GETSTATE, 0, 0) as u32;
    let style = unsafe { GetWindowLongW(window, GWL_STYLE) };
    let primary = style & BS_TYPEMASK == BS_DEFPUSHBUTTON && unsafe{IsWindowEnabled(window)}!=0;
    let hot = state & BST_HOT != 0 || !unsafe { GetPropW(window,HOT) }.is_null();
    let fill = if primary { crate::ui_design::primary_fill(state & BST_PUSHED != 0, hot) } else if state & (BST_PUSHED | BST_CHECKED) != 0 {
        palette.selection
    } else if state & BST_HOT != 0 || !unsafe { GetPropW(window,HOT) }.is_null() {
        palette.hover
    } else {
        palette.control
    };
    let edge = if state & BST_FOCUS != 0 || style & BS_TYPEMASK == BS_DEFPUSHBUTTON {
        palette.accent
    } else {
        crate::ui_design::input_border(palette)
    };
    workbench::rounded(dc, bounds, crate::dpi::scale(crate::ui_design::CONTROL_RADIUS, dpi), fill, edge);
    if style & BS_ICON != 0 {
        let icon=send(window,BM_GETIMAGE,IMAGE_ICON as usize,0) as HICON;
        if !icon.is_null() {
            let side=crate::dpi::scale(crate::ui_design::ICON_SIZE,dpi).min(bounds.right).min(bounds.bottom);
            unsafe { DrawIconEx(dc,(bounds.right-side)/2,(bounds.bottom-side)/2,icon,side,side,0,std::ptr::null_mut(),DI_NORMAL); }
        }
        return;
    }
    let mut text = [0_u16; 256];
    let length = title(window, &mut text);
    let bounds = workbench::inset(bounds, crate::dpi::scale(3, dpi), 0);
    let mut bounds = bounds;
    let old_font = if font.is_null() {
        unsafe { SelectObject(dc, GetStockObject(DEFAULT_GUI_FONT)) }
    } else {
        unsafe { SelectObject(dc, font) }
    };
    let mnemonic = if send(window, WM_QUERYUISTATE, 0, 0) as u32 & UISF_HIDEACCEL != 0 {
        DT_HIDEPREFIX
    } else {
        0
    };
    unsafe {
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, if primary {workbench::rgb(0xffffff)} else {foreground(window, palette)});
        DrawTextW(
            dc,
            text.as_ptr(),
            length as i32,
            &mut bounds,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | mnemonic
                | if rtl(window){DT_RTLREADING}else{0},
        );
        SelectObject(dc, old_font);
    }
}

fn combo_info() -> COMBOBOXINFO {
    COMBOBOXINFO {
        cbSize: size_of::<COMBOBOXINFO>() as u32,
        ..Default::default()
    }
}

fn check(window: HWND, dc: HDC, bounds: RECT, palette: Palette, font: HFONT, dpi: u32) {
    let scale = |n| crate::dpi::scale(n, dpi);
    workbench::fill(dc, bounds, palette.surface);
    let style = unsafe { GetWindowLongW(window, GWL_STYLE) };
    let rtl = unsafe { GetWindowLongW(window, GWL_EXSTYLE) } as u32 & WS_EX_LAYOUTRTL != 0;
    let state = send(window, BM_GETSTATE, 0, 0) as u32;
    let checked = send(window, BM_GETCHECK, 0, 0);
    let enabled = unsafe { IsWindowEnabled(window) } != 0;
    let size = scale(crate::ui_design::ICON_SIZE).min(bounds.bottom.max(0));
    let left = if rtl { bounds.right-size } else { 0 };
    let top = (bounds.bottom-size)/2;
    let box_rect = RECT { left, top, right:left+size, bottom:top+size };
    let edge = if !enabled { palette.muted } else if checked != 0 || state & BST_FOCUS != 0 {
        palette.accent
    } else { crate::ui_design::input_border(palette) };
    let fill = if checked != 0 { edge } else if !unsafe { GetPropW(window,HOT) }.is_null() {
        palette.hover
    } else { palette.control };
    workbench::rounded(dc,box_rect,scale(3),fill,edge);
    if checked == BST_CHECKED as isize {
        let pen = unsafe { CreatePen(PS_SOLID,scale(2).max(1),workbench::rgb(0xffffff)) };
        if !pen.is_null() {
            let old = unsafe { SelectObject(dc,pen) };
            unsafe {
                MoveToEx(dc,left+size/4,top+size/2,std::ptr::null_mut());
                LineTo(dc,left+size*9/20,top+size*7/10);
                LineTo(dc,left+size*4/5,top+size*3/10);
                SelectObject(dc,old); DeleteObject(pen);
            }
        }
    } else if checked == BST_INDETERMINATE as isize {
        workbench::fill(dc,RECT{left:left+size/4,right:left+size*3/4,top:top+size/2,bottom:top+size/2+scale(2)},workbench::rgb(0xffffff));
    }
    let mut text = [0u16;1024]; let length = title(window,&mut text);
    let caption = if rtl { RECT{right:left-scale(6),..bounds} } else { RECT{left:size+scale(6),..bounds} };
    let old_font = unsafe { SelectObject(dc,if font.is_null(){GetStockObject(DEFAULT_GUI_FONT)}else{font}) };
    let mut caption = caption;
    let flags = if style & BS_MULTILINE != 0 { DT_WORDBREAK } else { DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS };
    let flags = flags | if rtl { DT_RIGHT | DT_RTLREADING } else { DT_LEFT }
        | if send(window,WM_QUERYUISTATE,0,0) as u32 & UISF_HIDEACCEL != 0 { DT_HIDEPREFIX } else { 0 };
    unsafe {
        SetBkMode(dc,TRANSPARENT as i32);SetTextColor(dc,foreground(window,palette));
        DrawTextW(dc,text.as_ptr(),length as i32,&mut caption,flags);
        SelectObject(dc,old_font);
    }
    if state & BST_FOCUS != 0 && send(window,WM_QUERYUISTATE,0,0) as u32 & UISF_HIDEFOCUS == 0 {
        frame(dc,&workbench::inset(bounds,0,0),palette.accent);
    }
}

fn native_header_content(window: HWND) -> bool {
    (0..send(window,HDM_GETITEMCOUNT,0,0).max(0) as usize).any(|index| {
        let mut item=HDITEMW{mask:HDI_FORMAT,..Default::default()};
        send(window,HDM_GETITEMW,index,&raw mut item as isize)!=0
            && item.fmt & (HDF_OWNERDRAW|HDF_IMAGE|HDF_BITMAP) != 0
    })
}

fn header(window: HWND, dc: HDC, bounds: RECT, palette: Palette, font: HFONT, dpi: u32) {
    if crate::tab_drag::draw_group(window,dc,bounds,font,dpi) {return;}
    workbench::fill(dc,bounds,palette.sidebar);
    for index in 0..send(window,HDM_GETITEMCOUNT,0,0).max(0) as usize {
        let mut rect = RECT::default();
        if send(window,HDM_GETITEMRECT,index,&raw mut rect as isize)==0 {continue;}
        let mut text=[0u16;1024];
        let mut item=HDITEMW {mask:HDI_TEXT|HDI_FORMAT,pszText:text.as_mut_ptr(),cchTextMax:text.len() as i32,..Default::default()};
        if send(window,HDM_GETITEMW,index,&raw mut item as isize)==0 {continue;}
        let length=text.iter().position(|&c|c==0).unwrap_or(text.len());
        let flags=if item.fmt&HDF_RIGHT!=0 {DT_RIGHT}else if item.fmt&HDF_CENTER!=0 {DT_CENTER}else{DT_LEFT};
        let mut label=workbench::inset(rect,crate::dpi::scale(8,dpi),0);
        if item.fmt & (HDF_SORTUP|HDF_SORTDOWN) != 0 {
            let side=crate::dpi::scale(crate::ui_design::ICON_SIZE,dpi);
            let icon=RECT{left:rect.right-side,right:rect.right,top:rect.top,bottom:rect.bottom};
            crate::svg_icons::draw(dc,if item.fmt&HDF_SORTUP!=0{"chevron-up"}else{"chevron-down"},icon,side,palette.muted);
            label.right-=side;
        }
        workbench::label(dc,font,&text[..length],label,palette.muted,flags);
    }
    workbench::fill(dc,RECT{top:bounds.bottom-1,..bounds},palette.border);
}

fn title(window: HWND, text: &mut [u16]) -> usize {
    unsafe { GetWindowTextW(window, text.as_mut_ptr(), text.len() as i32) as usize }
}

/// A progress bar: an input track with the done share in the accent color.
fn progress(window: HWND, dc: HDC, bounds: RECT, palette: Palette, dpi: u32) {
    workbench::fill(dc, bounds, palette.surface);
    let radius = crate::dpi::scale(crate::ui_design::CONTROL_RADIUS, dpi);
    workbench::rounded(dc, bounds, radius, palette.control, crate::ui_design::input_border(palette));
    let low = send(window, PBM_GETRANGE, 1, 0) as i64;
    let span = (send(window, PBM_GETRANGE, 0, 0) as i64 - low).max(1);
    let done = (send(window, PBM_GETPOS, 0, 0) as i64 - low).clamp(0, span);
    let width = (i64::from(bounds.right - bounds.left) * done / span) as i32;
    if width > 0 {
        let (left, right) = if rtl(window) { (bounds.right - width, bounds.right) } else { (bounds.left, bounds.left + width) };
        workbench::rounded(dc, RECT { left, right, ..bounds }, radius, palette.accent, palette.accent);
    }
}

fn rtl(window: HWND) -> bool {
    (unsafe { GetWindowLongW(window,GWL_EXSTYLE) }) as u32 & (WS_EX_LAYOUTRTL | WS_EX_RTLREADING) != 0
}

fn send(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { SendMessageW(window, message, wparam, lparam) }
}
