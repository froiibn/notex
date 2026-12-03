use std::ffi::{OsStr, OsString};
use std::io;
use std::ops::Range;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

use super::result_mark_ui;
use super::result_match_marks::Preview;
use super::result_selection::{Selection, Viewport, ordered_unique_by};
use super::{result_groups_ui, result_wrap, send, wide};

pub(crate) const COPY_ROWS: u16 = 338;
pub(crate) const COPY_LINES: u16 = 339;
pub(crate) const COPY_PATHS: u16 = 340;
pub(crate) const SELECT_ALL: u16 = 341;
pub(crate) const OPEN_PATHS: u16 = 342;
pub(crate) const REMOVE_SELECTED: u16 = 344;
pub(crate) const REMOVE_GROUP: u16 = 346;
pub(crate) const FOLD_ALL: u16 = 347;
pub(crate) const UNFOLD_ALL: u16 = 348;
pub(crate) const SHOW_FILE_GROUPS: u16 = 349;
pub(crate) const TOGGLE_FILE_GROUP: u16 = 350;

const ENTIRE_SELECTION: *const u16 = w!("notex.Finder.EntireSelection");
const FILE_OPEN: isize = 1;
const FILE_FOLDED: isize = 2;
const LINE_DIGIT_BITS: u32 = 5;
const LINE_DIGIT_MASK: usize = (1 << LINE_DIGIT_BITS) - 1;

#[derive(Clone, Copy)]
pub(crate) struct LineNumber(u32);

impl LineNumber {
    pub(crate) fn new(source: &str, line: usize) -> Self {
        let Ok(start) = u16::try_from(source.encode_utf16().count() + 2) else {
            return Self(0);
        };
        let digits = line.saturating_add(1).ilog10() + 1;
        Self((u32::from(start) << LINE_DIGIT_BITS) | digits)
    }
}

pub(super) fn line_number_range(data: usize) -> Option<Range<usize>> {
    // The minimum start is 2, after " (", leaving the file heading tags disjoint.
    let start = data >> LINE_DIGIT_BITS;
    let digits = data & LINE_DIGIT_MASK;
    (start >= 2 && digits != 0).then_some(start..start + digits)
}

pub(crate) fn is_action(command: u16) -> bool {
    matches!(
        command,
        COPY_ROWS
            ..=OPEN_PATHS
                | REMOVE_SELECTED
                | REMOVE_GROUP
                | FOLD_ALL
                | UNFOLD_ALL
                | SHOW_FILE_GROUPS
                | TOGGLE_FILE_GROUP
    )
}

pub(crate) fn append(list: HWND, label: &str) -> io::Result<usize> {
    append_wide(list, &wide(label))
}

fn append_wide(list: HWND, text: &[u16]) -> io::Result<usize> {
    let index = usize::try_from(send(list, LB_ADDSTRING, 0, text.as_ptr() as isize))
        .map_err(|_| io::Error::other("Could not add a result."))?;
    result_wrap::appended(list, index, result_groups_ui::wrap_enabled());
    Ok(index)
}

pub(crate) fn append_file_group(
    list: HWND,
    source: &OsStr,
    matches: usize,
    folded: bool,
) -> io::Result<()> {
    let mut title = OsString::from(if folded { "▸ " } else { "▾ " });
    title.push(source);
    title.push(format!(
        " ({matches} {})",
        if matches == 1 { "match" } else { "matches" }
    ));
    let title: Vec<_> = title.encode_wide().chain([0]).collect();
    let index = append_wide(list, &title)?;
    let data = if folded { FILE_FOLDED } else { FILE_OPEN };
    if send(list, LB_SETITEMDATA, index, data) < 0 {
        return Err(io::Error::other(
            "Could not identify the file result group.",
        ));
    }
    Ok(())
}

pub(crate) fn file_group(list: HWND, index: usize) -> Option<bool> {
    file_group_data(send(list, LB_GETITEMDATA, index, 0))
}

pub(super) fn file_group_data(data: isize) -> Option<bool> {
    match data {
        FILE_OPEN => Some(false),
        FILE_FOLDED => Some(true),
        _ => None,
    }
}

pub(super) fn append_visible_text(list: HWND, index: usize, text: &mut String) {
    if let Some(units) = result_wrap::read_label(list, index) {
        text.push_str(&String::from_utf16_lossy(&units));
        text.push_str("\r\n");
    }
}

pub(crate) fn append_marked<'a>(
    list: HWND,
    label: &str,
    number: LineNumber,
    preview: Option<Preview>,
    copied_line: &str,
    hits: impl IntoIterator<Item = &'a Range<usize>>,
) -> io::Result<()> {
    let index = append(list, label)?;
    if number.0 != 0 && send(list, LB_SETITEMDATA, index, number.0 as isize) < 0 {
        return Err(io::Error::other(
            "Could not identify the result line number.",
        ));
    }
    if let Some(preview) = preview {
        for (ordinal, range) in hits.into_iter().enumerate() {
            if let Some(mark) = preview.project(copied_line, range, ordinal) {
                result_mark_ui::append(list, index, mark);
            }
        }
    }
    Ok(())
}

pub(crate) fn clear(list: HWND) {
    result_mark_ui::clear(list);
    send(list, LB_RESETCONTENT, 0, 0);
}

pub(crate) fn selection(list: HWND) -> Selection {
    let count = usize::try_from(send(list, LB_GETCOUNT, 0, 0)).unwrap_or_default();
    let caret = usize::try_from(send(list, LB_GETCARETINDEX, 0, 0)).ok();
    let selected = usize::try_from(send(list, LB_GETSELCOUNT, 0, 0))
        .unwrap_or_default()
        .min(count);
    let mut indices = vec![-1i32; selected];
    if selected != 0 {
        let filled = usize::try_from(send(
            list,
            LB_GETSELITEMS,
            indices.len(),
            indices.as_mut_ptr() as isize,
        ))
        .unwrap_or_default();
        indices.truncate(filled);
    }
    let top_row = usize::try_from(send(list, LB_GETTOPINDEX, 0, 0)).ok();
    let viewport = top_row.filter(|&row| row < count).map(|top_row| Viewport {
        top_row,
        horizontal: u16::try_from(unsafe { GetScrollPos(list, SB_HORZ) }).unwrap_or_default(),
    });
    let entire_group = count != 0
        && indices.len() == count
        && !unsafe { GetPropW(list, ENTIRE_SELECTION) }.is_null();
    Selection::new(
        caret,
        indices
            .into_iter()
            .filter_map(|index| usize::try_from(index).ok()),
        count,
    )
    .with_viewport(viewport)
    .with_entire_group(entire_group)
}

pub(crate) enum NavigationAnchor {
    Selected(usize),
    Caret(usize),
}

pub(crate) fn navigation_anchor(list: HWND) -> Option<NavigationAnchor> {
    let selected = selection(list);
    if let Some(row) = selected.navigation_row() {
        return Some(NavigationAnchor::Selected(row));
    }
    if !list.is_null() && unsafe { GetFocus() } == list {
        return selected.caret().map(NavigationAnchor::Caret);
    }
    None
}

pub(crate) fn restore(list: HWND, selected: &Selection, count: usize) {
    send(list, LB_SETSEL, 0, -1);
    let rows = selected.rows();
    if selected.entire_group() && count != 0 {
        select_all(list);
    } else if rows.len() == count && rows.last().is_some_and(|&row| row < count) {
        send(list, LB_SETSEL, 1, -1);
    } else {
        for &row in rows.iter().filter(|&&row| row < count) {
            send(list, LB_SETSEL, 1, row as isize);
        }
    }
    if let Some(caret) = selected.caret().filter(|&row| row < count) {
        send(list, LB_SETCARETINDEX, caret, 0);
    }
    // Archived lists restore their viewport after the caret, which can scroll it.
    if let Some(viewport) = selected.viewport().filter(|_| count != 0) {
        send(list, LB_SETTOPINDEX, viewport.top_row.min(count - 1), 0);
        // The native scrollbar can still report the old thumb until redraw.
        let thumb = SB_THUMBPOSITION as usize | (usize::from(viewport.horizontal) << 16);
        send(list, WM_HSCROLL, thumb, 0);
    }
}

pub(crate) fn select_all(list: HWND) {
    if send(list, LB_SETSEL, 1, -1) >= 0 && send(list, LB_GETCOUNT, 0, 0) > 0 {
        unsafe { SetPropW(list, ENTIRE_SELECTION, list) };
    }
}

pub(super) fn clear_entire_selection(list: HWND) {
    unsafe { RemovePropW(list, ENTIRE_SELECTION) };
}

pub(crate) fn remove_rows(
    list: HWND,
    indices: &[usize],
    count: usize,
    selection: &Selection,
) -> bool {
    const MAX_INCREMENTAL: usize = 32;
    if send(list, LB_GETCOUNT, 0, 0) != (count + indices.len()) as isize
        || count != 0 && indices.len() > MAX_INCREMENTAL
    {
        return false;
    }
    send(list, WM_SETREDRAW, 0, 0);
    let removed = if count == 0 {
        clear(list);
        true
    } else {
        indices
            .iter()
            .rev()
            .all(|&row| send(list, LB_DELETESTRING, row, 0) >= 0)
    };
    if removed {
        if count != 0 {
            result_mark_ui::remove_rows(list, indices);
        }
        restore(list, selection, count);
    }
    send(list, WM_SETREDRAW, 1, 0);
    unsafe { InvalidateRect(list, std::ptr::null(), 1) };
    removed
}

pub(crate) fn shortcut(message: &MSG, list: HWND) -> Option<u16> {
    if list.is_null() || message.hwnd != list || message.message != WM_KEYDOWN {
        return None;
    }
    let pressed = |key| unsafe { GetKeyState(i32::from(key)) < 0 };
    if pressed(VK_MENU) || pressed(VK_SHIFT) {
        return None;
    }
    match (pressed(VK_CONTROL), message.wParam) {
        (true, 0x41) => Some(SELECT_ALL),
        (true, 0x43) => Some(COPY_ROWS),
        (false, 0x2e) => Some(REMOVE_SELECTED),
        _ => None,
    }
}

pub(crate) fn unique_paths(paths: impl IntoIterator<Item = PathBuf>) -> Vec<PathBuf> {
    ordered_unique_by(
        paths
            .into_iter()
            .filter(|path| !path.as_os_str().is_empty()),
        |left, right| left.as_os_str().cmp(right.as_os_str()),
    )
}

pub(crate) fn path_text(paths: &[PathBuf]) -> OsString {
    let mut text = Vec::new();
    for path in paths {
        text.extend(path.as_os_str().encode_wide());
        text.extend([13, 10]);
    }
    OsString::from_wide(&text)
}
