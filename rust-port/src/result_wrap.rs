use std::ptr::{null, null_mut, without_provenance_mut};

use std::ops::Range;

use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    DrawFocusRect, GetDC, GetTextExtentExPointW, GetTextExtentPoint32W, GetTextMetricsW,
    GetViewportOrgEx, GetWindowOrgEx, HDC, IntersectClipRect, InvalidateRect, ReleaseDC, RestoreDC,
    SaveDC, SelectObject, SetBkMode, SetTextColor, TEXTMETRICW, TRANSPARENT, TextOutW,
};
use windows_sys::Win32::UI::Controls::{
    DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODS_DISABLED, ODS_FOCUS, ODS_NOFOCUSRECT, ODS_SELECTED,
    ODT_LISTBOX,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetCapture, GetKeyState, VK_CONTROL, VK_SHIFT,
};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

use crate::dpi;

use super::result_mark_ui::{self, Click, Line};
use super::{result_groups_ui, result_listbox, result_theme, results_panel, send};

#[path = "result_wrap_layout.rs"]
mod layout;

pub(super) const REFLOW: u32 = WM_APP + 1;
pub(super) const STYLE: u32 = LBS_OWNERDRAWVARIABLE as u32 | LBS_HASSTRINGS as u32;

const PENDING: *const u16 = w!("notex.Finder.PendingWrapRow");
const BASE_HEIGHT: *const u16 = w!("notex.Finder.BaseRowHeight");
const MAX_ROW_HEIGHT: i32 = 255;
const ROWS_PER_BATCH: usize = 32;
const MAX_TEXT_UNITS: usize = 64 * 1024;
const HORIZONTAL_EXTENT: usize = 2700;
const ELLIPSIS: [u16; 1] = [0x2026];
const CLICK_SUBCLASS: usize = 1;
const MARKER_DOWN: *const u16 = w!("notex.Finder.MarkerDown");
const MODIFY_SELECTION: WPARAM = 0x0004 | 0x0008; // MK_SHIFT and MK_CONTROL

pub(super) fn attach_clicks(list: HWND) {
    unsafe { SetWindowSubclass(list, Some(click_proc), CLICK_SUBCLASS, 0) };
}

unsafe extern "system" fn click_proc(
    list: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    _: usize,
) -> LRESULT {
    let changes_caret = matches!(
        message,
        LB_SETCARETINDEX | WM_KEYDOWN | WM_CHAR | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK
    ) || message == WM_MOUSEMOVE && unsafe { GetCapture() } == list;
    let before = changes_caret.then(|| send(list, LB_GETCARETINDEX, 0, 0));
    let moves_selection = message == WM_KEYDOWN
        && (wparam == 0x20
            || matches!(wparam, 0x21..=0x28)
                && unsafe {
                    GetKeyState(i32::from(VK_CONTROL)) >= 0 || GetKeyState(i32::from(VK_SHIFT)) < 0
                });
    if moves_selection
        || message == WM_CHAR && wparam >= 0x20
        || matches!(
            message,
            WM_LBUTTONDOWN
                | WM_LBUTTONDBLCLK
                | LB_SETSEL
                | LB_SELITEMRANGE
                | LB_SELITEMRANGEEX
                | LB_RESETCONTENT
                | WM_NCDESTROY
        )
    {
        result_listbox::clear_entire_selection(list);
    }
    let mut marker = None;
    match message {
        WM_LBUTTONDBLCLK if !unsafe { RemovePropW(list, MARKER_DOWN) }.is_null() => {
            return 0;
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            unsafe { RemovePropW(list, MARKER_DOWN) };
            let click = match clicked_hit(
                list,
                lparam,
                result_groups_ui::wrap_enabled(),
                message == WM_LBUTTONDOWN && wparam & MODIFY_SELECTION == 0,
            ) {
                Some(HitTarget::Result(click)) => Some(click),
                Some(HitTarget::FileMarker(row)) => {
                    marker = Some(row);
                    None
                }
                None => None,
            };
            result_mark_ui::remember_click(list, click);
        }
        WM_KEYDOWN if matches!(wparam, 0x20..=0x28) => {
            result_mark_ui::remember_click(list, None);
        }
        WM_NCDESTROY => {
            result_mark_ui::clear(list);
            unsafe {
                RemovePropW(list, MARKER_DOWN);
                RemoveWindowSubclass(list, Some(click_proc), subclass);
            };
        }
        _ => {}
    }
    let result = unsafe { DefSubclassProc(list, message, wparam, lparam) };
    if let Some(before) = before {
        let after = send(list, LB_GETCARETINDEX, 0, 0);
        if before != after {
            for row in [before, after] {
                invalidate_caret_row(list, row);
            }
        }
    }
    if let Some(row) = marker
        && results_panel::activate_file_marker(list, row)
    {
        unsafe { SetPropW(list, MARKER_DOWN, list) };
    }
    result
}

fn invalidate_caret_row(list: HWND, row: isize) {
    let Ok(row) = usize::try_from(row) else {
        return;
    };
    let mut bounds = RECT::default();
    if send(
        list,
        LB_GETITEMRECT,
        row,
        (&mut bounds as *mut RECT) as isize,
    ) >= 0
    {
        unsafe { InvalidateRect(list, &bounds, 0) };
    }
}

pub(super) fn schedule(list: HWND, wrapped: bool) {
    unsafe { RemovePropW(list, BASE_HEIGHT) };
    send(
        list,
        LB_SETHORIZONTALEXTENT,
        if wrapped { 0 } else { HORIZONTAL_EXTENT },
        0,
    );
    queue(list, 0);
}

pub(super) fn appended(list: HWND, index: usize, wrapped: bool) {
    if wrapped {
        queue(list, index);
    }
}

pub(super) fn cleanup(list: HWND) {
    result_mark_ui::clear(list);
    unsafe {
        RemovePropW(list, PENDING);
        RemovePropW(list, BASE_HEIGHT);
    }
}

fn queue(list: HWND, first: usize) {
    unsafe {
        let pending = GetPropW(list, PENDING) as usize;
        let next = first + 1;
        if pending != 0 && next >= pending {
            return;
        }
        if SetPropW(list, PENDING, without_provenance_mut(next)) != 0
            && pending == 0
            && PostMessageW(GetParent(list), REFLOW, 0, 0) == 0
        {
            RemovePropW(list, PENDING);
        }
    }
}

pub(super) fn reflow(list: HWND, wrapped: bool) {
    let pending = unsafe { RemovePropW(list, PENDING) } as usize;
    if pending == 0 {
        return;
    }
    let count = usize::try_from(send(list, LB_GETCOUNT, 0, 0)).unwrap_or_default();
    let start = pending - 1;
    if start >= count {
        return;
    }
    let end = (start + ROWS_PER_BATCH).min(count);
    let dc = unsafe { GetDC(list) };
    if dc.is_null() {
        return;
    }
    let saved = unsafe { SaveDC(dc) };
    if saved == 0 {
        unsafe { ReleaseDC(list, dc) };
        return;
    }
    use_font(list, dc);
    let dimensions = Dimensions::new(list, dc);
    cache_height(list, dimensions.height(1));
    send(list, WM_SETREDRAW, 0, 0);
    for index in start..end {
        let lines = if wrapped {
            read_label(list, index).map_or(1, |label| dimensions.breaks(dc, &label).ranges.len())
        } else {
            1
        };
        let height = dimensions.height(lines);
        if send(list, LB_GETITEMHEIGHT, index, 0) != height as isize {
            send(list, LB_SETITEMHEIGHT, index, height as isize);
        }
    }
    send(list, WM_SETREDRAW, 1, 0);
    unsafe {
        RestoreDC(dc, saved);
        ReleaseDC(list, dc);
        InvalidateRect(list, null(), 0);
    }
    if end < count {
        queue(list, end);
    }
}

pub(super) fn measure(dialog: HWND, info: &mut MEASUREITEMSTRUCT) -> bool {
    if info.CtlType != ODT_LISTBOX {
        return false;
    }
    // Creation and insertions need an immediate baseline. Wrapped rows are
    // measured from the actual stored text after the native insert completes.
    let list = unsafe { GetDlgItem(dialog, info.CtlID as i32) };
    let cached = unsafe { GetPropW(list, BASE_HEIGHT) } as usize;
    if cached != 0 {
        info.itemHeight = cached as u32;
        return true;
    }
    let dpi = dpi::window_dpi(dialog);
    let mut height = dpi::scale(17, dpi).clamp(1, MAX_ROW_HEIGHT);
    let dc = if list.is_null() {
        null_mut()
    } else {
        unsafe { GetDC(list) }
    };
    if !dc.is_null() {
        let saved = unsafe { SaveDC(dc) };
        if saved != 0 {
            use_font(list, dc);
            height = Dimensions::new(list, dc).height(1);
            unsafe { RestoreDC(dc, saved) };
        }
        unsafe { ReleaseDC(list, dc) };
        cache_height(list, height);
    }
    info.itemHeight = height as u32;
    true
}

fn cache_height(list: HWND, height: i32) {
    unsafe { SetPropW(list, BASE_HEIGHT, without_provenance_mut(height as usize)) };
}

pub(super) fn draw(info: &DRAWITEMSTRUCT, wrapped: bool) -> bool {
    if info.CtlType != ODT_LISTBOX || info.hDC.is_null() || info.hwndItem.is_null() {
        return false;
    }
    let dc = info.hDC;
    let list = info.hwndItem;
    let rect = info.rcItem;
    let theme = result_theme::custom().unwrap_or_else(result_theme::system);
    let heading = result_listbox::file_group_data(info.itemData as isize).is_some();
    let current =
        info.itemID != u32::MAX && send(list, LB_GETCARETINDEX, 0, 0) == info.itemID as isize;
    let paint = result_theme::row(theme, info.itemState, heading, current);
    let saved = unsafe { SaveDC(dc) };
    if saved == 0 {
        return false;
    }
    unsafe {
        IntersectClipRect(dc, rect.left, rect.top, rect.right, rect.bottom);
        result_theme::fill(dc, &rect, paint.background);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, paint.text);
    }
    if info.itemID != u32::MAX
        && let Some(label) = read_label(list, info.itemID as usize)
    {
        use_font(list, dc);
        let dimensions = Dimensions::new(list, dc);
        let x = text_left(dc, list, rect.left, dimensions.pad, wrapped);
        let marks = result_mark_ui::marks(list, info.itemID as usize);
        let number = if paint.text != theme.line_number
            && info.itemState & (ODS_SELECTED | ODS_DISABLED) == 0
        {
            result_listbox::line_number_range(info.itemData)
        } else {
            None
        };
        for rendered in dimensions.lines(dc, &label, rect, x, wrapped) {
            let line = rendered.line;
            let text = &label[line.units.clone()];
            unsafe {
                TextOutW(
                    dc,
                    line.origin.x,
                    line.origin.y,
                    text.as_ptr(),
                    text.len() as i32,
                );
                if rendered.ellipsis {
                    TextOutW(
                        dc,
                        line.origin.x + extent(dc, text),
                        line.origin.y,
                        ELLIPSIS.as_ptr(),
                        1,
                    );
                }
            }
            if let Some(number) = &number {
                paint_line_number(dc, text, &line, number, theme.line_number);
            }
            result_mark_ui::paint_line(dc, &label, &marks, &line, theme.hit);
        }
    }
    if info.itemState & ODS_FOCUS != 0 && info.itemState & ODS_NOFOCUSRECT == 0 {
        unsafe { DrawFocusRect(dc, &rect) };
    }
    unsafe { RestoreDC(dc, saved) };
    true
}

fn paint_line_number(dc: HDC, text: &[u16], line: &Line, number: &Range<usize>, color: COLORREF) {
    let start = line.units.start.max(number.start);
    let end = line.units.end.min(number.end);
    if start >= end {
        return;
    }
    let left = line.origin.x + extent(dc, &text[..start - line.units.start]);
    let right = line.origin.x + extent(dc, &text[..end - line.units.start]);
    let saved = unsafe { SaveDC(dc) };
    if saved == 0 {
        return;
    }
    // Redraw the complete visual line through the digit clip to keep native glyph positions.
    unsafe {
        IntersectClipRect(dc, left, line.origin.y, right, line.origin.y + line.height);
        SetTextColor(dc, color);
        TextOutW(
            dc,
            line.origin.x,
            line.origin.y,
            text.as_ptr(),
            text.len() as i32,
        );
        RestoreDC(dc, saved);
    }
}

fn text_left(dc: HDC, list: HWND, left: i32, pad: i32, wrapped: bool) -> i32 {
    let x = left + pad;
    if wrapped || left < 0 {
        return x;
    }
    let (mut window, mut viewport) = (POINT::default(), POINT::default());
    unsafe {
        GetWindowOrgEx(dc, &mut window);
        GetViewportOrgEx(dc, &mut viewport);
        if window.x == viewport.x {
            x - GetScrollPos(list, SB_HORZ)
        } else {
            x
        }
    }
}

enum HitTarget {
    Result(Click),
    FileMarker(usize),
}

fn clicked_hit(
    list: HWND,
    coordinates: LPARAM,
    wrapped: bool,
    allow_marker: bool,
) -> Option<HitTarget> {
    let hit = usize::try_from(send(list, LB_ITEMFROMPOINT, 0, coordinates)).ok()?;
    if hit >> 16 != 0 {
        return None;
    }
    let row = hit & 0xffff;
    let mut rect = RECT::default();
    if send(
        list,
        LB_GETITEMRECT,
        row,
        std::ptr::from_mut(&mut rect) as LPARAM,
    ) < 0
    {
        return None;
    }
    let point = POINT {
        x: i32::from(coordinates as i16),
        y: i32::from((coordinates >> 16) as i16),
    };
    if point.y < rect.top || point.y >= rect.bottom {
        return None;
    }
    let mut click = Click {
        row,
        occurrence: None,
    };
    let heading = allow_marker && result_listbox::file_group(list, row).is_some();
    let marks = result_mark_ui::marks(list, row);
    if !heading && marks.is_empty() {
        return Some(HitTarget::Result(click));
    }
    let label = read_label(list, row)?;
    let dc = unsafe { GetDC(list) };
    if dc.is_null() {
        return Some(HitTarget::Result(click));
    }
    let mut on_marker = false;
    let saved = unsafe { SaveDC(dc) };
    if saved != 0 {
        use_font(list, dc);
        let dimensions = Dimensions::new(list, dc);
        let x = text_left(dc, list, rect.left, dimensions.pad, wrapped);
        if heading {
            on_marker = label.first().is_some_and(|glyph| {
                (x..x + extent(dc, std::slice::from_ref(glyph))).contains(&point.x)
                    && point.y < rect.top + dimensions.height(1)
            });
        } else {
            click.occurrence = dimensions
                .lines(dc, &label, rect, x, wrapped)
                .into_iter()
                .find_map(|rendered| {
                    result_mark_ui::hit_line(dc, &label, &marks, &rendered.line, point)
                });
        }
        unsafe { RestoreDC(dc, saved) };
    }
    unsafe { ReleaseDC(list, dc) };
    Some(if on_marker {
        HitTarget::FileMarker(row)
    } else {
        HitTarget::Result(click)
    })
}

fn use_font(list: HWND, dc: HDC) {
    let font = send(list, WM_GETFONT, 0, 0);
    if font != 0 {
        unsafe { SelectObject(dc, font as _) };
    }
}

pub(super) fn read_label(list: HWND, index: usize) -> Option<Vec<u16>> {
    let units = usize::try_from(send(list, LB_GETTEXTLEN, index, 0)).ok()?;
    if units > MAX_TEXT_UNITS {
        return None;
    }
    let mut text = vec![0; units + 1];
    let copied = usize::try_from(send(list, LB_GETTEXT, index, text.as_mut_ptr() as isize)).ok()?;
    text.truncate(copied);
    Some(text)
}

struct Dimensions {
    pad: i32,
    line_height: i32,
    width: i32,
}

struct RenderedLine {
    line: Line,
    ellipsis: bool,
}

impl Dimensions {
    fn new(window: HWND, dc: HDC) -> Self {
        let dpi = dpi::window_dpi(window);
        let pad = dpi::scale(2, dpi).max(1);
        let mut font = TEXTMETRICW::default();
        let mut rect = RECT::default();
        unsafe {
            GetTextMetricsW(dc, &mut font);
            GetWindowRect(window, &mut rect);
        }
        // Reserve scrollbar space even before wrapped heights make it visible.
        let width = rect.right - rect.left - dpi::scale(19, dpi) - 2 * pad;
        Self {
            pad,
            line_height: if font.tmHeight > 0 {
                font.tmHeight
            } else {
                dpi::scale(15, dpi).max(1)
            },
            width: width.max(1),
        }
    }

    fn height(&self, lines: usize) -> i32 {
        ((lines.max(1) as i32) * self.line_height + 2 * self.pad).min(MAX_ROW_HEIGHT)
    }

    fn breaks(&self, dc: HDC, text: &[u16]) -> layout::Lines {
        let maximum = ((MAX_ROW_HEIGHT - 2 * self.pad) / self.line_height).max(1) as usize;
        layout::wrap(text, maximum, |line| fitting(dc, line, self.width))
    }

    fn lines(&self, dc: HDC, text: &[u16], rect: RECT, x: i32, wrapped: bool) -> Vec<RenderedLine> {
        let y = rect.top + self.pad;
        if !wrapped {
            return vec![RenderedLine {
                line: Line {
                    units: 0..text.len(),
                    last: true,
                    origin: POINT { x, y },
                    height: self.line_height,
                },
                ellipsis: false,
            }];
        }
        // During a queued reflow this item may still have its old height.
        let visible = ((rect.bottom - y - self.pad) / self.line_height).max(1) as usize;
        let maximum = ((MAX_ROW_HEIGHT - 2 * self.pad) / self.line_height).max(1) as usize;
        let layout = layout::wrap(text, visible.min(maximum), |line| {
            fitting(dc, line, self.width)
        });
        let last = layout.ranges.len().saturating_sub(1);
        layout
            .ranges
            .into_iter()
            .enumerate()
            .map(|(index, mut range)| {
                let ellipsis = layout.clipped && index == last;
                if ellipsis {
                    let ellipsis_width = extent(dc, &ELLIPSIS);
                    let line = &text[range.clone()];
                    let fit = fitting(dc, line, (self.width - ellipsis_width).max(0));
                    let boundary = layout::boundary(line, fit);
                    range.end = range.start + if boundary <= fit { boundary } else { 0 };
                }
                RenderedLine {
                    line: Line {
                        last: range.end == text.len() && !ellipsis,
                        units: range,
                        origin: POINT {
                            x,
                            y: y + index as i32 * self.line_height,
                        },
                        height: self.line_height,
                    },
                    ellipsis,
                }
            })
            .collect()
    }
}

fn fitting(dc: HDC, text: &[u16], width: i32) -> usize {
    let mut fit = 0;
    let mut size = SIZE::default();
    unsafe {
        GetTextExtentExPointW(
            dc,
            text.as_ptr(),
            text.len() as i32,
            width,
            &mut fit,
            null_mut(),
            &mut size,
        );
    }
    fit.max(0) as usize
}

fn extent(dc: HDC, text: &[u16]) -> i32 {
    let mut size = SIZE::default();
    unsafe { GetTextExtentPoint32W(dc, text.as_ptr(), text.len() as i32, &mut size) };
    size.cx.max(0)
}
