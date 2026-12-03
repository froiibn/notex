use std::{io, ops::Range, ptr::null_mut};

use windows_sys::Win32::Foundation::{HINSTANCE, HWND};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, GWLP_HINSTANCE, GetWindowLongPtrW, WS_CHILD,
};
use windows_sys::core::w;

use crate::navigation::{BOOKMARK_MARKER, write_clipboard};

use super::{
    Query, SCI_LINEFROMPOSITION, SCI_POSITIONBEFORE, SCI_POSITIONFROMLINE, SearchTarget, length,
    read_range, selection, send,
};

// Reserved legacy indicator IDs. Scintilla stores their ranges on the document.
const MARK_INDICATOR: usize = 31;
const PREVIEW_INDICATOR: usize = 30;
const MAX_PREVIEW_BYTES: usize = 256 * 1024;
const MAX_PREVIEW_MATCHES: usize = 2_500;
const BOOKMARK_MASK: isize = 1 << BOOKMARK_MARKER;

const SCI_MARKERADD: u32 = 2043;
const SCI_MARKERDELETE: u32 = 2044;
const SCI_MARKERDELETEALL: u32 = 2045;
const SCI_MARKERGET: u32 = 2046;
const SCI_MARKERNEXT: u32 = 2047;
const SCI_INDICSETSTYLE: u32 = 2080;
const SCI_INDICSETFORE: u32 = 2082;
const SCI_GETFIRSTVISIBLELINE: u32 = 2152;
const SCI_DOCLINEFROMVISIBLE: u32 = 2221;
const SCI_GETDOCPOINTER: u32 = 2357;
const SCI_SETDOCPOINTER: u32 = 2358;
const SCI_LINESONSCREEN: u32 = 2370;
const SCI_SETINDICATORCURRENT: u32 = 2500;
const SCI_GETINDICATORCURRENT: u32 = 2501;
const SCI_SETINDICATORVALUE: u32 = 2502;
const SCI_GETINDICATORVALUE: u32 = 2503;
const SCI_INDICATORFILLRANGE: u32 = 2504;
const SCI_INDICATORCLEARRANGE: u32 = 2505;
const SCI_INDICATORVALUEAT: u32 = 2507;
const SCI_INDICATOREND: u32 = 2509;
const SCI_INDICSETUNDER: u32 = 2510;
const SCI_INDICSETALPHA: u32 = 2523;
const SCI_INDICSETOUTLINEALPHA: u32 = 2558;
const INDIC_ROUNDBOX: isize = 7;

pub(super) fn configure_editor(editor: HWND) {
    for (indicator, color) in [
        (MARK_INDICATOR, 0x35_4c_d8),
        (PREVIEW_INDICATOR, 0xdb_82_20),
    ] {
        configure_indicator(editor, indicator, color);
    }
}

pub(super) fn configure_indicator(editor: HWND, indicator: usize, color: isize) {
    send(editor, SCI_INDICSETSTYLE, indicator, INDIC_ROUNDBOX);
    send(editor, SCI_INDICSETFORE, indicator, color);
    send(editor, SCI_INDICSETUNDER, indicator, 1);
    send(editor, SCI_INDICSETALPHA, indicator, 100);
    send(editor, SCI_INDICSETOUTLINEALPHA, indicator, 200);
}

pub(super) fn mark_all(
    editor: HWND,
    query: &Query,
    bookmark: bool,
    purge: bool,
) -> io::Result<usize> {
    let scope = query.scope(editor);
    if scope.is_empty() {
        return Ok(0);
    }
    let clear_scope = query.in_selection.then(|| scope.clone());
    let _target = SearchTarget::save(editor);
    let _indicator = Indicator::set(editor, MARK_INDICATOR);
    let mut purge_pending = purge;
    let mut end = scope.end;
    let count = query.scan(editor, scope.start, &mut end, |found| {
        if std::mem::take(&mut purge_pending) {
            clear_ranges(editor, clear_scope.as_ref(), bookmark);
        }
        fill(editor, &found);
        if bookmark {
            for line in affected_lines(editor, &found) {
                if send(editor, SCI_MARKERGET, line, 0) & BOOKMARK_MASK == 0 {
                    send(editor, SCI_MARKERADD, line, BOOKMARK_MARKER as isize);
                }
            }
        }
        Ok(Some(found.end))
    })?;
    if purge_pending {
        clear_ranges(editor, clear_scope.as_ref(), bookmark);
    }
    Ok(count)
}

pub(super) fn clear_marks(editor: HWND, in_selection: bool, bookmark: bool) {
    let scope = in_selection.then(|| selection(editor));
    let _indicator = Indicator::set(editor, MARK_INDICATOR);
    clear_ranges(editor, scope.as_ref(), bookmark);
}

fn clear_ranges(editor: HWND, scope: Option<&Range<usize>>, bookmark: bool) {
    if let Some(range) = scope {
        if range.is_empty() {
            return;
        }
        clear_indicator(editor, range.clone());
        if bookmark {
            let lines = affected_lines(editor, range);
            let mut next = *lines.start();
            while let Ok(line) = usize::try_from(send(editor, SCI_MARKERNEXT, next, BOOKMARK_MASK))
            {
                if !lines.contains(&line) {
                    break;
                }
                send(editor, SCI_MARKERDELETE, line, BOOKMARK_MARKER as isize);
                next = line + 1;
            }
        }
    } else {
        clear_indicator(editor, 0..length(editor));
        if bookmark {
            send(editor, SCI_MARKERDELETEALL, BOOKMARK_MARKER, 0);
        }
    }
}

fn affected_lines(editor: HWND, range: &Range<usize>) -> std::ops::RangeInclusive<usize> {
    let last = if range.is_empty() {
        range.start
    } else {
        range.end - 1
    };
    send(editor, SCI_LINEFROMPOSITION, range.start, 0).max(0) as usize
        ..=send(editor, SCI_LINEFROMPOSITION, last, 0).max(0) as usize
}

pub(super) fn fill(editor: HWND, range: &Range<usize>) {
    if !range.is_empty() {
        send(
            editor,
            SCI_INDICATORFILLRANGE,
            range.start,
            range.len() as isize,
        );
    }
}

pub(super) fn clear_indicator(editor: HWND, range: Range<usize>) {
    if !range.is_empty() {
        send(
            editor,
            SCI_INDICATORCLEARRANGE,
            range.start,
            range.len() as isize,
        );
    }
}

pub(super) fn copy_marked(owner: HWND, editor: HWND) -> io::Result<bool> {
    copy_styles(owner, editor, &[MARK_INDICATOR])
}

pub(super) fn copy_styles(owner: HWND, editor: HWND, indicators: &[usize]) -> io::Result<bool> {
    let Some(text) = marked_text(editor, indicators)? else {
        return Ok(false);
    };
    write_clipboard(owner, &text)?;
    Ok(true)
}

fn marked_text(editor: HWND, indicators: &[usize]) -> io::Result<Option<String>> {
    let length = length(editor);
    let mut fragments = Vec::new();
    for &indicator in indicators {
        let mut position = 0;
        while position < length {
            let end = send(editor, SCI_INDICATOREND, indicator, position as isize).max(0) as usize;
            if end <= position || end > length {
                break;
            }
            if send(editor, SCI_INDICATORVALUEAT, indicator, position as isize) != 0 {
                let fragment = read_range(editor, position..end, |bytes| {
                    String::from_utf8_lossy(bytes).into_owned()
                })
                .ok_or_else(|| io::Error::other("Could not read the marked text."))?;
                fragments.push((position, fragment));
            }
            position = end;
        }
    }
    if fragments.is_empty() {
        return Ok(None);
    }
    if indicators.len() > 1 {
        fragments.sort_unstable();
    }
    let fragments: Vec<_> = fragments.into_iter().map(|(_, text)| text).collect();
    let multiple = fragments.len() > 1;
    let delimiter = if multiple && fragments.iter().any(|text| text.contains(['\r', '\n'])) {
        "\r\n----\r\n"
    } else {
        "\r\n"
    };
    let mut result = fragments.join(delimiter);
    if multiple {
        result.push_str("\r\n");
    }
    Ok(Some(result))
}

#[derive(Default)]
pub(super) struct Preview {
    // This view retains the previous document so transient indicators can be
    // cleared after the application has switched the visible view to a new one.
    shadow: HWND,
    attached: bool,
}

impl Preview {
    pub(super) fn update(
        &mut self,
        owner: HWND,
        editor: HWND,
        query: Option<&Query>,
    ) -> io::Result<()> {
        self.clear();
        let Some(query) = query.filter(|query| query.pattern.len() > 1) else {
            return Ok(());
        };
        let scope = preview_scope(editor);
        if scope.is_empty() {
            return Ok(());
        }
        let document = send(editor, SCI_GETDOCPOINTER, 0, 0);
        if document == 0 {
            return Ok(());
        }
        if self.shadow.is_null() {
            self.shadow = create_shadow(owner)?;
        }
        send(self.shadow, SCI_SETDOCPOINTER, 0, document);
        self.attached = true;
        let result = {
            let _target = SearchTarget::save(editor);
            let _indicator = Indicator::set(editor, PREVIEW_INDICATOR);
            let mut matches = 0;
            let mut end = scope.end;
            query.scan(editor, scope.start, &mut end, |found| {
                if matches == MAX_PREVIEW_MATCHES {
                    return Ok(None);
                }
                fill(editor, &found);
                matches += 1;
                Ok(Some(found.end))
            })
        };
        if result.is_err() {
            // While a regex is being typed, retain the normal dialog feedback.
            self.clear();
        }
        Ok(())
    }

    fn clear(&mut self) {
        if self.attached {
            {
                let _indicator = Indicator::set(self.shadow, PREVIEW_INDICATOR);
                clear_indicator(self.shadow, 0..length(self.shadow));
            }
            send(self.shadow, SCI_SETDOCPOINTER, 0, 0);
            self.attached = false;
        }
    }
}

fn create_shadow(owner: HWND) -> io::Result<HWND> {
    let instance = unsafe { GetWindowLongPtrW(owner, GWLP_HINSTANCE) } as HINSTANCE;
    let editor = unsafe {
        CreateWindowExW(
            0,
            w!("Scintilla"),
            std::ptr::null(),
            WS_CHILD,
            0,
            0,
            0,
            0,
            owner,
            null_mut(),
            instance,
            std::ptr::null(),
        )
    };
    if editor.is_null() {
        Err(io::Error::last_os_error())
    } else {
        Ok(editor)
    }
}

fn preview_scope(editor: HWND) -> Range<usize> {
    let size = length(editor);
    let first = send(editor, SCI_GETFIRSTVISIBLELINE, 0, 0).max(0) as usize;
    let visible = send(editor, SCI_LINESONSCREEN, 0, 0).max(1) as usize;
    let first_line = send(editor, SCI_DOCLINEFROMVISIBLE, first, 0).max(0) as usize;
    let last_line = send(
        editor,
        SCI_DOCLINEFROMVISIBLE,
        first.saturating_add(visible.saturating_mul(2)),
        0,
    );
    let start = send(editor, SCI_POSITIONFROMLINE, first_line, 0).max(0) as usize;
    let end = if last_line < 0 {
        size
    } else {
        usize::try_from(send(
            editor,
            SCI_POSITIONFROMLINE,
            last_line as usize + 1,
            0,
        ))
        .unwrap_or(size)
    };
    let limit = start.saturating_add(MAX_PREVIEW_BYTES);
    let end = if end > limit {
        send(editor, SCI_POSITIONBEFORE, limit, 0).max(0) as usize
    } else {
        end
    };
    start..end
}

pub(super) struct Indicator {
    editor: HWND,
    previous: usize,
    value: usize,
}

impl Indicator {
    pub(super) fn set(editor: HWND, indicator: usize) -> Self {
        let previous = send(editor, SCI_GETINDICATORCURRENT, 0, 0) as usize;
        let value = send(editor, SCI_GETINDICATORVALUE, 0, 0) as usize;
        send(editor, SCI_SETINDICATORCURRENT, indicator, 0);
        send(editor, SCI_SETINDICATORVALUE, 1, 0);
        Self {
            editor,
            previous,
            value,
        }
    }
}

impl Drop for Indicator {
    fn drop(&mut self) {
        send(self.editor, SCI_SETINDICATORCURRENT, self.previous, 0);
        send(self.editor, SCI_SETINDICATORVALUE, self.value, 0);
    }
}
