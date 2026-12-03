use std::ffi::OsStr;
use std::io;
use std::ops::Range;

use windows_sys::Win32::Foundation::HWND;

use super::result_file_fold::{FileView, VisibleRow};
use super::result_line_rows::{Hit, Rows};
use super::result_listbox::{self as listbox, LineNumber, NavigationAnchor};
use super::result_match_marks::Preview;
use super::result_selection::Selection;

pub(crate) struct Match<'a> {
    pub(crate) source: &'a OsStr,
    pub(crate) label: &'a str,
    pub(crate) line_number: LineNumber,
    pub(crate) copy_line: &'a str,
    pub(crate) preview: Option<Preview>,
    pub(crate) range: &'a Range<usize>,
}

pub(crate) fn copy_text<'a, T>(
    list: HWND,
    selection: &Selection,
    files: &FileView,
    rows: &Rows,
    hits: &'a [T],
    adapt: impl Fn(&'a T) -> Match<'a>,
) -> String {
    let mut text = String::new();
    for &index in selection.rows() {
        listbox::append_visible_text(list, index, &mut text);
        if selection.entire_group()
            && let Some(VisibleRow::File { folded: true, .. }) = files.row(index)
            && let Some(children) = files.matches_under_header(index)
        {
            for child in children {
                if let Some(hit) = rows
                    .first_occurrence(child)
                    .and_then(|first| hits.get(first))
                {
                    text.push_str(adapt(hit).label);
                    text.push_str("\r\n");
                }
            }
        }
    }
    text
}

/// The list's item data marks headings. All positions in Rows stay logical,
/// and the mark registry receives only the native indices of visible hits.
pub(crate) fn append<'a, T>(
    list: HWND,
    hits: &'a [T],
    rows: &Rows,
    files: Option<&FileView>,
    adapt: impl Fn(&'a T) -> Match<'a>,
) -> io::Result<()> {
    let Some(files) = files else {
        return rows
            .spans()
            .try_for_each(|range| append_match(list, hits, range, &adapt));
    };
    for index in 0..files.row_count() {
        let item = files.row(index);
        match item {
            Some(VisibleRow::File { first, folded }) => {
                let children = files
                    .matches_under_header(index)
                    .expect("file heading has child results");
                let first = rows.span(first).expect("first file result");
                let end = rows.span(children.end - 1).expect("last file result").end;
                let source = adapt(&hits[first.start]).source;
                listbox::append_file_group(list, source, end - first.start, folded)?;
            }
            Some(VisibleRow::Match(row)) => {
                let range = rows.span(row).expect("visible logical result");
                append_match(list, hits, range, &adapt)?;
            }
            None => return Err(io::Error::other("Invalid file result projection.")),
        }
    }
    Ok(())
}

fn append_match<'a, T>(
    list: HWND,
    hits: &'a [T],
    range: Range<usize>,
    adapt: &impl Fn(&'a T) -> Match<'a>,
) -> io::Result<()> {
    let line = adapt(&hits[range.start]);
    let matches = hits[range].iter().map(|hit| adapt(hit).range);
    listbox::append_marked(
        list,
        line.label,
        line.line_number,
        line.preview,
        line.copy_line,
        matches,
    )
}

/// A selected heading starts at its first/last exact match if the cursor
/// belongs to another file. Returning from an already active folded file
/// continues from its last exact occurrence.
pub(crate) fn navigate(
    files: Option<&FileView>,
    rows: &mut Rows,
    anchor: Option<NavigationAnchor>,
    backward: bool,
) -> Option<Hit> {
    let native = match anchor {
        Some(NavigationAnchor::Caret(row)) => {
            let logical = match files {
                Some(files) => match files.row(row)? {
                    VisibleRow::Match(row) => row,
                    VisibleRow::File { first, .. } => first,
                },
                None => row,
            };
            // A focused row without a selection starts before its first mark.
            let row = if backward {
                logical
                    .checked_sub(1)
                    .or_else(|| rows.row_count().checked_sub(1))?
            } else {
                logical
            };
            return rows.open_boundary(row, backward);
        }
        Some(NavigationAnchor::Selected(row)) => row,
        None => return rows.step(None, backward),
    };
    let Some(files) = files else {
        return rows.step(Some(native), backward);
    };
    if let Some(children) = files.matches_under_header(native) {
        if let Some(current) = rows.cursor_row().filter(|row| children.contains(row)) {
            return rows.step(Some(current), backward);
        }
        let boundary = if backward {
            children.end - 1
        } else {
            children.start
        };
        return rows.open_boundary(boundary, backward);
    }
    let logical = match files.row(native) {
        Some(VisibleRow::Match(row)) => Some(row),
        _ => None,
    };
    rows.step(logical, backward)
}
