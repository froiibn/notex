use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    io,
    path::Path,
    ptr::null,
    rc::Rc,
    sync::Mutex,
};

use windows_sys::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows_sys::Win32::Globalization::{CSTR_EQUAL, CompareStringOrdinal};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{
    BST_CHECKED, BST_UNCHECKED, CheckDlgButton, EM_SETLIMITTEXT, EM_SETSEL,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

use crate::editor::Editor;

use super::search_results::MatchRow;
use super::{
    ContentFingerprint, DialogTemplate, DocumentMatch, MACRO_DOT_NEWLINE, MACRO_FORWARD,
    MACRO_MATCH_CASE, MACRO_WHOLE_WORD, MACRO_WRAP, MAX_DOCUMENT_MATCHES, MacroOptions, Query,
    SCI_LINEFROMPOSITION, SavedMatchSnapshot, SearchDocument, SearchTarget, add_controls,
    at_character_boundary, checked, control, document_match_row, field, length, match_signature,
    read_range, send, set_text,
};

const TERM: u16 = 1712;
const FOUND_LINES: u16 = 1713;
const WHOLE_WORD: u16 = 1714;
const MATCH_CASE: u16 = 1715;
const NORMAL: u16 = 1717;
const EXTENDED: u16 = 1718;
const REGEX: u16 = 1719;
const DOT_NEWLINE: u16 = 1720;
const STATUS: u16 = 1724;
const MAX_CLOSED_SOURCES: usize = 128;
const MAX_CLOSED_DISK_BYTES: u64 = 64 * 1024 * 1024;

// The same modal refinement dialog is used by all Finder result providers.
static LAST_OPTIONS: Mutex<Option<Options>> = Mutex::new(None);

#[derive(Clone)]
pub(crate) struct Options {
    pub query: MacroOptions,
    pub only_found_lines: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            query: MacroOptions {
                flags: MACRO_WRAP | MACRO_FORWARD,
                ..MacroOptions::default()
            },
            only_found_lines: true,
        }
    }
}

pub(super) fn refine<'a>(
    owner: HWND,
    results: &[MatchRow],
    sources: impl IntoIterator<Item = SearchDocument>,
    open_tabs: impl IntoIterator<Item = (usize, Option<&'a Path>)>,
    options: &Options,
) -> io::Result<(Vec<MatchRow>, String)> {
    let mut by_document: HashMap<usize, Vec<&DocumentMatch>> = HashMap::new();
    for row in results {
        by_document
            .entry(row.location.buffer_id)
            .or_default()
            .push(&row.location);
    }
    let query = Query::from_options(&options.query);
    let mut rows = Vec::new();
    let mut searched = 0;
    let mut stale = 0;
    let truncated = Cell::new(false);
    let limited = Cell::new(false);
    let saved = saved_sources(owner, results, open_tabs, &truncated, &limited);
    for source in sources
        .into_iter()
        .map(|source| Ok((source, None)))
        .chain(saved)
    {
        let (source, saved) = source?;
        let Some(hits) = by_document.remove(&source.buffer_id) else {
            continue;
        };
        if truncated.get() {
            continue;
        }
        let editor = source.editor;
        let document_length = length(editor);
        let lines = options.only_found_lines.then(|| {
            let (lines, omitted) =
                found_lines(&hits, |hit| valid_source_hit(editor, hit, document_length));
            stale += omitted;
            lines
        });
        if lines.as_ref().is_some_and(HashSet::is_empty) {
            continue;
        }
        let _target = SearchTarget::save(editor);
        let mut end = document_length;
        let mut snapshot = saved.map(Some);
        let mut fingerprint = None;
        query.scan(editor, 0, &mut end, |found| {
            let next = found.end;
            // Scanning the full buffer keeps regex context and match order intact.
            // The original Finder filters by the line where each match starts.
            if lines
                .as_ref()
                .is_some_and(|lines| !lines.contains(&line_at(editor, found.start)))
            {
                return Ok(Some(next));
            }
            if rows.len() == MAX_DOCUMENT_MATCHES {
                truncated.set(true);
                return Ok(None);
            }
            let saved = snapshot.get_or_insert_with(|| source.saved_match_snapshot());
            let refined_source = *fingerprint
                .get_or_insert_with(|| ContentFingerprint::capture(editor, document_length));
            let refined_source = refined_source
                .ok_or_else(|| io::Error::other("Could not verify the refined document source."))?;
            let mut row = document_match_row(&source, found, saved.clone())?;
            row.location.refined_source = Some(refined_source);
            rows.push(row);
            Ok(Some(next))
        })?;
        searched += 1;
    }
    let mut status = format!(
        "{} {} in {searched} {} searched.",
        rows.len(),
        plural(rows.len(), "match", "matches"),
        plural(searched, "document", "documents")
    );
    if truncated.get() {
        status.push_str(" Additional matches were omitted.");
    }
    if limited.get() {
        status.push_str(" Saved-source scan limit reached.");
    }
    if stale != 0 {
        status.push_str(&format!(
            " Skipped {stale} stale {}.",
            plural(stale, "result", "results")
        ));
    }
    let unavailable = by_document.len();
    if !truncated.get() && unavailable != 0 {
        status.push_str(&format!(
            " Skipped {unavailable} unavailable source {}.",
            plural(unavailable, "document", "documents")
        ));
    }
    Ok((rows, status))
}

type RefinementSource = (SearchDocument, Option<Rc<SavedMatchSnapshot>>);

fn saved_sources<'a, 'open>(
    owner: HWND,
    results: &'a [MatchRow],
    open_tabs: impl IntoIterator<Item = (usize, Option<&'open Path>)>,
    truncated: &'a Cell<bool>,
    limited: &'a Cell<bool>,
) -> impl Iterator<Item = io::Result<RefinementSource>> + 'a {
    let mut seen = HashSet::new();
    let mut open_paths = Vec::new();
    for (id, path) in open_tabs {
        seen.insert(id);
        if let Some(path) = path {
            open_paths.push(crate::instance::path_units(path.as_os_str()));
        }
    }
    let mut candidates = results.iter();
    let mut scratch = None;
    let mut remaining_sources = MAX_CLOSED_SOURCES;
    let mut remaining_bytes = MAX_CLOSED_DISK_BYTES;
    std::iter::from_fn(move || {
        if truncated.get() {
            return None;
        }
        for row in candidates.by_ref() {
            let hit = &row.location;
            let Some((path, snapshot)) = hit.source_path.as_deref().zip(hit.reopen.as_ref()) else {
                continue;
            };
            if !seen.insert(hit.buffer_id) || already_open(&open_paths, path) {
                continue;
            }
            let bytes = snapshot.source.stamp.length();
            if remaining_sources == 0 || bytes > remaining_bytes {
                limited.set(true);
                continue;
            }
            remaining_sources -= 1;
            remaining_bytes -= bytes;
            let Some(path) = crate::session_xml::existing_local_file(path) else {
                continue;
            };
            if already_open(&open_paths, &path) {
                continue;
            }
            let Ok(Some(text)) = snapshot.read_exact(&path) else {
                continue;
            };
            if scratch.is_none() {
                scratch = match Scratch::new(owner) {
                    Ok(editor) => Some(editor),
                    Err(error) => return Some(Err(error)),
                };
            }
            let editor = &scratch.as_ref().expect("saved refinement scratch").0;
            editor.set_text(&text);
            if editor.len() != text.len()
                || read_range(editor.hwnd(), 0..text.len(), |bytes| {
                    bytes == text.as_bytes()
                }) != Some(true)
            {
                return Some(Err(io::Error::other(
                    "Could not load saved search source into scratch editor",
                )));
            }
            return Some(Ok((
                SearchDocument {
                    buffer_id: hit.buffer_id,
                    label: row.label[..row.source_label_len].to_owned(),
                    path: Some(Rc::from(path)),
                    saved: None,
                    editor: editor.hwnd(),
                },
                Some(Rc::clone(snapshot)),
            )));
        }
        None
    })
}

fn already_open(open_paths: &[Vec<u16>], path: &Path) -> bool {
    let units = crate::instance::path_units(path.as_os_str());
    open_paths.iter().any(|open| unsafe {
        CompareStringOrdinal(
            open.as_ptr(),
            open.len() as i32,
            units.as_ptr(),
            units.len() as i32,
            1,
        ) == CSTR_EQUAL
    })
}

struct Scratch(Editor);

impl Scratch {
    fn new(owner: HWND) -> io::Result<Self> {
        let editor = Editor::create(owner, unsafe { GetModuleHandleW(null()) })?;
        unsafe { ShowWindow(editor.hwnd(), SW_HIDE) };
        Ok(Self(editor))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        unsafe { DestroyWindow(self.0.hwnd()) };
    }
}

fn plural<'a>(count: usize, singular: &'a str, plural: &'a str) -> &'a str {
    if count == 1 { singular } else { plural }
}

fn found_lines(
    hits: &[&DocumentMatch],
    mut valid: impl FnMut(&DocumentMatch) -> bool,
) -> (HashSet<usize>, usize) {
    let mut lines = HashSet::new();
    let mut stale = 0;
    for hit in hits {
        if valid(hit) {
            lines.insert(hit.line);
        } else {
            stale += 1;
        }
    }
    (lines, stale)
}

fn valid_source_hit(editor: HWND, hit: &DocumentMatch, document_length: usize) -> bool {
    hit.range.end <= document_length
        && at_character_boundary(editor, hit.range.start, document_length)
        && at_character_boundary(editor, hit.range.end, document_length)
        && line_at(editor, hit.range.start) == hit.line
        && match_signature(editor, &hit.range, document_length) == Some(hit.signature)
}

fn line_at(editor: HWND, position: usize) -> usize {
    send(editor, SCI_LINEFROMPOSITION, position, 0).max(0) as usize
}

struct Dialog<'a> {
    initial: &'a Options,
    result: io::Result<Option<Options>>,
}

pub(crate) fn prompt(owner: HWND) -> io::Result<Option<Options>> {
    let initial = LAST_OPTIONS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
        .unwrap_or_default();
    let template = DialogTemplate {
        header: DLGTEMPLATE {
            style: WS_POPUP | WS_CAPTION | WS_SYSMENU | (DS_CENTER | DS_MODALFRAME) as u32,
            cx: 365,
            cy: 127,
            ..Default::default()
        },
        menu: 0,
        class: 0,
        title: 0,
    };
    let state = RefCell::new(Dialog {
        initial: &initial,
        result: Ok(None),
    });
    let result = unsafe {
        DialogBoxIndirectParamW(
            GetModuleHandleW(null()),
            &template.header,
            owner,
            Some(dialog_proc),
            (&raw const state) as LPARAM,
        )
    };
    if result == -1 {
        return Err(io::Error::last_os_error());
    }
    let accepted = state.into_inner().result?;
    if let Some(options) = &accepted {
        *LAST_OPTIONS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(options.clone());
    }
    Ok(accepted)
}

unsafe extern "system" fn dialog_proc(
    dialog: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    if message == WM_INITDIALOG {
        let state = unsafe { &*(lparam as *const RefCell<Dialog<'_>>) };
        unsafe { SetWindowLongPtrW(dialog, GWLP_USERDATA, lparam as _) };
        let initial = state.borrow().initial;
        if let Err(error) = initialize(dialog, initial) {
            state.borrow_mut().result = Err(error);
            unsafe { EndDialog(dialog, 0) };
        } else {
            crate::dark_mode::style_dialog(dialog);
        }
        return 0;
    }
    let command = wparam as u16;
    if message == WM_CLOSE || message == WM_COMMAND && command == IDCANCEL as u16 {
        unsafe { EndDialog(dialog, 0) };
        return 1;
    }
    if message == WM_COMMAND {
        if matches!(command, NORMAL | EXTENDED | REGEX) {
            update_mode(dialog);
            return 1;
        }
        if command == IDOK as u16 {
            let options = match from_dialog(dialog) {
                Ok(Some(options)) => options,
                Ok(None) => {
                    set_text(dialog, STATUS, "Enter text to find.");
                    unsafe { SetFocus(control(dialog, TERM)) };
                    return 1;
                }
                Err(error) => {
                    set_text(dialog, STATUS, &error.to_string());
                    return 1;
                }
            };
            let state =
                unsafe { GetWindowLongPtrW(dialog, GWLP_USERDATA) } as *const RefCell<Dialog<'_>>;
            if let Some(state) = unsafe { state.as_ref() } {
                state.borrow_mut().result = Ok(Some(options));
                unsafe { EndDialog(dialog, 1) };
            }
            return 1;
        }
    }
    0
}

fn initialize(dialog: HWND, initial: &Options) -> io::Result<()> {
    let instance = unsafe { GetModuleHandleW(null()) };
    let label = w!("STATIC");
    let button = w!("BUTTON");
    let input = WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32;
    let check = WS_TABSTOP | BS_AUTOCHECKBOX as u32;
    let radio = WS_TABSTOP | BS_AUTORADIOBUTTON as u32;
    let push = WS_TABSTOP | BS_PUSHBUTTON as u32;
    let controls = [
        (0, label, w!("&Find what:"), 0, [7, 12, 65, 10]),
        (TERM, w!("EDIT"), w!(""), input, [75, 9, 185, 14]),
        (
            FOUND_LINES,
            button,
            w!("Search &only in found lines"),
            check,
            [12, 31, 235, 10],
        ),
        (
            WHOLE_WORD,
            button,
            w!("Match &whole word only"),
            check,
            [12, 43, 150, 10],
        ),
        (
            MATCH_CASE,
            button,
            w!("Match &case"),
            check,
            [12, 55, 140, 10],
        ),
        (
            0,
            button,
            w!("Search Mode"),
            BS_GROUPBOX as u32,
            [6, 70, 250, 51],
        ),
        (
            NORMAL,
            button,
            w!("&Normal"),
            radio | WS_GROUP,
            [12, 82, 165, 10],
        ),
        (
            EXTENDED,
            button,
            w!("E&xtended (\\n, \\r, \\t, \\0, \\x...)"),
            radio,
            [12, 94, 165, 10],
        ),
        (
            REGEX,
            button,
            w!("Re&gular expression"),
            radio,
            [12, 106, 99, 10],
        ),
        (
            DOT_NEWLINE,
            button,
            w!("&. matches newline"),
            check | WS_GROUP,
            [114, 106, 131, 10],
        ),
        (
            IDOK as u16,
            button,
            w!("Find &All"),
            WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
            [268, 9, 90, 14],
        ),
        (
            IDCANCEL as u16,
            button,
            w!("Close"),
            push,
            [268, 27, 90, 14],
        ),
        (STATUS, label, w!(""), 0, [268, 50, 90, 62]),
    ];
    add_controls(dialog, instance, &controls)?;
    unsafe { SetWindowTextW(dialog, w!("Find in Search Results")) };
    let term = control(dialog, TERM);
    send(term, EM_SETLIMITTEXT, 16_383, 0);
    set_text(dialog, TERM, &initial.query.find);
    for (id, active) in [
        (FOUND_LINES, initial.only_found_lines),
        (WHOLE_WORD, initial.query.has(MACRO_WHOLE_WORD)),
        (MATCH_CASE, initial.query.has(MACRO_MATCH_CASE)),
        (DOT_NEWLINE, initial.query.has(MACRO_DOT_NEWLINE)),
        (NORMAL, initial.query.mode == 0),
        (EXTENDED, initial.query.mode == 1),
        (REGEX, initial.query.mode == 2),
    ] {
        unsafe { CheckDlgButton(dialog, i32::from(id), if active { BST_CHECKED } else { 0 }) };
    }
    update_mode(dialog);
    send(dialog, DM_SETDEFID, IDOK as usize, 0);
    unsafe { SetFocus(term) };
    send(term, EM_SETSEL, 0, -1);
    Ok(())
}

fn update_mode(dialog: HWND) {
    let regex = checked(dialog, REGEX);
    unsafe {
        EnableWindow(control(dialog, WHOLE_WORD), i32::from(!regex));
        EnableWindow(control(dialog, DOT_NEWLINE), i32::from(regex));
        if regex {
            CheckDlgButton(dialog, i32::from(WHOLE_WORD), BST_UNCHECKED);
        }
    }
}

fn from_dialog(dialog: HWND) -> io::Result<Option<Options>> {
    let find = field(dialog, TERM)?;
    if find.is_empty() {
        return Ok(None);
    }
    let regex = checked(dialog, REGEX);
    let mut flags = MACRO_FORWARD | MACRO_WRAP;
    if !regex && checked(dialog, WHOLE_WORD) {
        flags |= MACRO_WHOLE_WORD;
    }
    if checked(dialog, MATCH_CASE) {
        flags |= MACRO_MATCH_CASE;
    }
    if checked(dialog, DOT_NEWLINE) {
        flags |= MACRO_DOT_NEWLINE;
    }
    Ok(Some(Options {
        query: MacroOptions {
            find,
            replacement: String::new(),
            mode: if regex {
                2
            } else {
                u8::from(checked(dialog, EXTENDED))
            },
            flags,
        },
        only_found_lines: checked(dialog, FOUND_LINES),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn found_lines_keep_a_valid_duplicate_and_omit_only_stale_hits() {
        let hit = |line, start, signature| DocumentMatch {
            buffer_id: 5,
            range: start..start + 3,
            line,
            signature,
            source_path: None,
            reopen: None,
            refined_source: None,
        };
        let hits = [
            hit(0, 0, 0),
            hit(1, 8, 0),
            hit(1, 12, 1),
            hit(1, 16, 1),
            hit(4, 30, 1),
        ];
        let (lines, stale) =
            found_lines(&hits.iter().collect::<Vec<_>>(), |hit| hit.signature != 0);
        assert_eq!(lines, HashSet::from([1, 4]));
        assert_eq!(stale, 2);
    }
}
