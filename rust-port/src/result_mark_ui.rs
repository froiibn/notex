use std::collections::HashMap;
use std::mem;
use std::ops::Range;
use std::ptr::null_mut;
use std::sync::{Mutex, MutexGuard, OnceLock};

use windows_sys::Win32::Foundation::{HWND, POINT, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    GetTextExtentExPointW, HDC, IntersectClipRect, RestoreDC, SaveDC, SetTextColor, TextOutW,
};

use super::result_match_marks::Mark;
use super::result_theme::{self, Pair};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Click {
    pub(crate) row: usize,
    pub(crate) occurrence: Option<usize>,
}

#[derive(Default)]
struct Marks {
    rows: HashMap<usize, Vec<Mark>>,
    click: Option<Click>,
}

static WINDOWS: OnceLock<Mutex<HashMap<usize, Marks>>> = OnceLock::new();

fn windows() -> MutexGuard<'static, HashMap<usize, Marks>> {
    WINDOWS
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(crate) fn append(list: HWND, row: usize, mark: Mark) {
    if !list.is_null() {
        windows()
            .entry(list as usize)
            .or_default()
            .rows
            .entry(row)
            .or_default()
            .push(mark);
    }
}

pub(crate) fn marks(list: HWND, row: usize) -> Vec<Mark> {
    windows()
        .get(&(list as usize))
        .and_then(|state| state.rows.get(&row))
        .cloned()
        .unwrap_or_default()
}

pub(crate) fn clear(list: HWND) {
    windows().remove(&(list as usize));
}

pub(crate) fn remove_rows(list: HWND, indices: &[usize]) {
    let mut windows = windows();
    let Some(state) = windows.get_mut(&(list as usize)) else {
        return;
    };
    state.click = None;
    state.rows = mem::take(&mut state.rows)
        .into_iter()
        .filter_map(|(row, marks)| match indices.binary_search(&row) {
            Ok(_) => None,
            Err(removed_before) => Some((row - removed_before, marks)),
        })
        .collect();
}

pub(crate) fn remember_click(list: HWND, click: Option<Click>) {
    let mut windows = windows();
    if let Some(click) = click {
        windows.entry(list as usize).or_default().click = Some(click);
    } else if let Some(state) = windows.get_mut(&(list as usize)) {
        state.click = None;
    }
}

pub(crate) fn take_click(list: HWND) -> Option<Click> {
    windows().get_mut(&(list as usize))?.click.take()
}

pub(crate) struct Line {
    pub(crate) units: Range<usize>,
    pub(crate) last: bool,
    pub(crate) origin: POINT,
    pub(crate) height: i32,
}

pub(crate) fn paint_line(dc: HDC, label: &[u16], marks: &[Mark], line: &Line, paint: Pair) {
    let Some((text, advances)) = line_layout(dc, label, marks, line) else {
        return;
    };
    for (mark, bounds) in mark_rectangles(marks, line, &advances) {
        result_theme::fill(dc, &bounds, paint.background);
        if mark.units.is_empty() {
            continue;
        }
        let saved = unsafe { SaveDC(dc) };
        if saved == 0 {
            continue;
        }
        unsafe {
            IntersectClipRect(dc, bounds.left, bounds.top, bounds.right, bounds.bottom);
            SetTextColor(dc, paint.text);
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
}

pub(crate) fn hit_line(
    dc: HDC,
    label: &[u16],
    marks: &[Mark],
    line: &Line,
    point: POINT,
) -> Option<usize> {
    if point.y < line.origin.y || point.y >= line.origin.y + line.height {
        return None;
    }
    let (_, advances) = line_layout(dc, label, marks, line)?;
    mark_rectangles(marks, line, &advances)
        .find(|(_, rect)| point.x >= rect.left && point.x < rect.right)
        .map(|(mark, _)| mark.occurrence)
}

fn line_layout<'a>(
    dc: HDC,
    label: &'a [u16],
    marks: &[Mark],
    line: &Line,
) -> Option<(&'a [u16], Vec<i32>)> {
    if !marks
        .iter()
        .any(|mark| mark.on_line(&line.units, line.last).is_some())
    {
        return None;
    }
    let text = label.get(line.units.clone())?;
    let mut advances = vec![0; text.len()];
    if !text.is_empty() {
        let mut size = SIZE::default();
        if unsafe {
            GetTextExtentExPointW(
                dc,
                text.as_ptr(),
                text.len() as i32,
                i32::MAX,
                null_mut(),
                advances.as_mut_ptr(),
                &mut size,
            )
        } == 0
        {
            return None;
        }
    }
    Some((text, advances))
}

fn mark_rectangles<'a>(
    marks: &'a [Mark],
    line: &'a Line,
    advances: &'a [i32],
) -> impl Iterator<Item = (&'a Mark, RECT)> {
    let x = |unit: usize| {
        let offset = unit - line.units.start;
        let advance = offset
            .checked_sub(1)
            .map_or(Some(0), |index| advances.get(index).copied())?;
        Some(line.origin.x + advance)
    };
    marks.iter().filter_map(move |mark| {
        let range = mark.on_line(&line.units, line.last)?;
        let left = x(range.start)?;
        let right = x(range.end)?.max(left + 2);
        Some((
            mark,
            RECT {
                left,
                top: line.origin.y,
                right,
                bottom: line.origin.y + line.height,
            },
        ))
    })
}
