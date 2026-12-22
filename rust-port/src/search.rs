use std::cell::RefCell;
use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::rc::Rc;

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST,
    MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromRect,
};
use windows_sys::Win32::UI::Controls::{
    BST_CHECKED, BST_UNCHECKED, COMBOBOXINFO, CheckDlgButton, EM_GETSEL, EM_REPLACESEL, EM_SETSEL,
    GetComboBoxInfo, IsDlgButtonChecked, NMHDR, TCIF_TEXT, TCITEMW, TCM_GETCURSEL, TCM_INSERTITEMW,
    TCM_SETCURSEL, TCN_SELCHANGE, WC_TABCONTROLW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetFocus, GetKeyState, IsWindowEnabled, SetFocus, VK_DELETE, VK_DOWN, VK_SHIFT,
    VK_UP,
};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::{PCWSTR, w};

#[path = "mark_search.rs"]
mod mark_search;
#[path = "result_file_fold.rs"]
pub(crate) mod result_file_fold;
#[path = "result_file_fold_render.rs"]
pub(crate) mod result_file_fold_render;
#[path = "result_file_fold_selection.rs"]
pub(crate) mod result_file_fold_selection;
#[path = "result_groups.rs"]
pub(crate) mod result_groups;
#[path = "result_groups_ui.rs"]
pub(crate) mod result_groups_ui;
#[path = "result_line_rows.rs"]
pub(crate) mod result_line_rows;
#[path = "result_listbox.rs"]
pub(crate) mod result_listbox;
#[path = "result_mark_ui.rs"]
pub(crate) mod result_mark_ui;
#[path = "result_match_marks.rs"]
pub(crate) mod result_match_marks;
#[path = "result_removal.rs"]
pub(crate) mod result_removal;
#[path = "result_selection.rs"]
pub(crate) mod result_selection;
#[path = "result_theme.rs"]
pub(crate) mod result_theme;
#[path = "result_wrap.rs"]
mod result_wrap;
#[path = "results_dock.rs"]
pub(crate) mod results_dock;
#[path = "results_panel.rs"]
pub(crate) mod results_panel;
#[path = "results_refinement.rs"]
mod results_refinement;
#[path = "saved_result_source.rs"]
mod saved_result_source;
#[path = "search_history.rs"]
mod search_history;
#[path = "search_results.rs"]
mod search_results;
#[path = "style_marks.rs"]
mod style_marks;
use crate::incremental_search::Options as IncrementalOptions;
pub(crate) use results_refinement::prompt as prompt_refinement;
pub(crate) use saved_result_source::SavedSource;
use saved_result_source::Snapshot as SavedMatchSnapshot;
pub use search_results::DocumentMatch;
use search_results::{MatchRow, SearchResults};

pub const FIND: u16 = 310;
pub const REPLACE: u16 = 311;
pub const FIND_NEXT: u16 = 312;
pub const FIND_PREVIOUS: u16 = 313;
pub const VOLATILE_NEXT: u16 = 43014;
pub const VOLATILE_PREVIOUS: u16 = 43015;
pub const SELECT_FIND_NEXT: u16 = 43048;
pub const SELECT_FIND_PREVIOUS: u16 = 43049;
pub const OPEN_DOCUMENT_MATCH: u16 = 320;
pub const REFINE_DOCUMENT_RESULTS: u16 = 330;
pub const BACK_DOCUMENT_RESULTS: u16 = 331;
pub const PREVIEW_REFRESH: u16 = 322;
pub const REPLACE_ALL_OPEN: u16 = 1635;
pub const FIND_ALL_OPEN: u16 = 1636;
pub const FIND_ALL_CURRENT: u16 = 1641;
pub const MARK: u16 = 43054;
pub const COPY_MARKED_TEXT: u16 = 43061;
pub const MULTI_SELECT_FIRST: u16 = 42090;
pub const MULTI_SELECT_UNDO: u16 = 42098;
pub const MULTI_SELECT_SKIP: u16 = 42099;
const MARK_ALL: u16 = 1615;
const BOOKMARK_LINE: u16 = 1616;
const PURGE_MARKS: u16 = 1618;
const CLEAR_MARKS: u16 = 1633;
const COPY_MARKS_BUTTON: u16 = 1725;
const REPLACE_AND_STOP: u16 = 1631;
const REPLACE_ONE: u16 = 314;
pub const REPLACE_ALL: u16 = 315;
const COUNT: u16 = 318;
const FIND_DIRECTION: u16 = 319;
const FIND_OPPOSITE_DIRECTION: u16 = 323;
const REFRESH_SELECTION_SCOPE: u16 = 2923;
/// Sent to the owner when the Find in Files tab is chosen: the owner takes the dialog's
/// place and text with `hand_over` and opens Find in Files there.
pub const SWITCH_TO_FILES: u16 = 2924;
/// The tab that is the Find in Files dialog, between Replace and Mark as in the original.
const FILES_TAB: usize = 2;
const DELETE_FIND_HISTORY: u16 = 351;
const DELETE_REPLACE_HISTORY: u16 = 352;
const HISTORY_SUBCLASS: usize = 1;
const REOPEN_HISTORY: u32 = WM_APP + 1;
const MAX_SEARCH_EDIT_UNITS: i32 = 16_383;
const CONTROL_BACKSPACE_CHAR: WPARAM = 0x7f;

const FIND_FIELD: u16 = 500;
const REPLACE_FIELD: u16 = 501;
const MATCH_CASE: u16 = 502;
const WHOLE_WORD: u16 = 503;
const WRAP: u16 = 504;
const REGEX: u16 = 505;
const FEEDBACK: u16 = 506;
const NORMAL: u16 = 507;
const EXTENDED: u16 = 508;
const BACKWARD: u16 = 509;
const IN_SELECTION: u16 = 510;
const DOT_MATCHES_NEWLINE: u16 = 511;
const SEARCH_TABS: u16 = 512;
const TOGGLE_COMPACT: u16 = 1640;
/// The columns the Find dialog and Find in Files share, in dialog units, so that choosing
/// a tab of the other dialog changes neither the width nor where anything lines up:
/// labels, fields, three option columns under the fields, and the action column.
pub(crate) mod grid {
    pub const WIDTH: u16 = 414;
    pub const LABEL: [i32; 2] = [8, 56];
    pub const FIELD: [i32; 2] = [66, 208];
    /// Options in three columns, or two when the second takes the third's room too.
    pub const OPTIONS: [i32; 3] = [8, 98, 188];
    pub const OPTION_WIDTH: i32 = 86;
    pub const OPTION_WIDE: i32 = FIELD[0] + FIELD[1] - OPTIONS[1];
    pub const ACTION: [i32; 2] = [282, 124];
    /// Both dialogs are this tall too, so going from one to the other only changes
    /// what is inside (the Find dialog's compact size aside).
    pub const HEIGHT: u16 = 170;
    /// Everything left of the action column.
    pub const LEFT_WIDTH: i32 = FIELD[0] + FIELD[1] - LABEL[0];
    // The standard margin of 8 around everything and the gap of 8 before the action column;
    // labels, then the gap of 2 the earlier layout had, then fields; options stay above
    // the end of the fields.
    const _: () = assert!(ACTION[0] + ACTION[1] + 8 == WIDTH as i32);
    const _: () = assert!(FIELD[0] + FIELD[1] + 8 == ACTION[0]);
    const _: () = assert!(LABEL[0] + LABEL[1] + 2 == FIELD[0]);
    const _: () = assert!(OPTIONS[2] + OPTION_WIDTH <= FIELD[0] + FIELD[1]);
    const _: () = assert!(OPTIONS[1] + OPTION_WIDTH <= OPTIONS[2] - 4);
}
use grid::{ACTION, FIELD, LABEL, OPTIONS, OPTION_WIDE, OPTION_WIDTH};

// Find/Replace/Mark layout in dialog units. Page controls are placed relative
// to `SEARCH_PAGE_TOP`; the action column uses a pitch of 18.
const SEARCH_PAGE_TOP: i32 = 26;
const SEARCH_DIALOG_HEIGHT: u16 = grid::HEIGHT;
/// Close sits on the bottom margin, in page coordinates.
const CLOSE_TOP: i32 = SEARCH_DIALOG_HEIGHT as i32 - 8 - 14 - SEARCH_PAGE_TOP;
const SEARCH_COMPACT_HEIGHT: i32 = 84;
const SEARCH_COMPACT_FEEDBACK_TOP: i32 = 38;
const COUNT_RECT: [i32; 4] = [ACTION[0], 36, ACTION[1], 14];
const FEEDBACK_RECT: [i32; 4] = [LABEL[0], 114, grid::LEFT_WIDTH, 10];
/// Replace leaves room for Stop beside it.
const REPLACE_ONE_RECT: [i32; 4] = [ACTION[0], 36, ACTION[1] - 38, 14];
const REPLACE_LABEL: u16 = 513;
const LIVE_HIGHLIGHT: u16 = 514;
const PREVIEW_TIMER: usize = 1;
const PREVIEW_DELAY_MS: u32 = 180;

// Messages and flags from Scintilla.h and BoostRegexSearch.h.
const SCI_GETLENGTH: u32 = 2006;
const SCI_GETCHARAT: u32 = 2007;
const SCI_GETCURRENTPOS: u32 = 2008;
const SCI_BEGINUNDOACTION: u32 = 2078;
const SCI_ENDUNDOACTION: u32 = 2079;
const SCI_GETCOLUMN: u32 = 2129;
const SCI_GETLINEENDPOSITION: u32 = 2136;
const SCI_GETLINECOUNT: u32 = 2154;
const SCI_GETSELECTIONSTART: u32 = 2143;
const SCI_GETSELECTIONEND: u32 = 2145;
const SCI_GETREADONLY: u32 = 2140;
const SCI_SETSEL: u32 = 2160;
const SCI_GETSELTEXT: u32 = 2161;
const SCI_LINEFROMPOSITION: u32 = 2166;
const SCI_POSITIONFROMLINE: u32 = 2167;
const SCI_SCROLLCARET: u32 = 2169;
const SCI_GETTARGETSTART: u32 = 2191;
const SCI_GETTARGETEND: u32 = 2193;
const SCI_REPLACETARGET: u32 = 2194;
const SCI_REPLACETARGETRE: u32 = 2195;
const SCI_SEARCHINTARGET: u32 = 2197;
const SCI_SETSEARCHFLAGS: u32 = 2198;
const SCI_GETSEARCHFLAGS: u32 = 2199;
const SCI_ENSUREVISIBLE: u32 = 2232;
const SCI_ENSUREVISIBLEENFORCEPOLICY: u32 = 2234;
const SCI_WORDSTARTPOSITION: u32 = 2266;
const SCI_WORDENDPOSITION: u32 = 2267;
const SCI_GETDOCPOINTER: u32 = 2357;
const SCI_SETMODEVENTMASK: u32 = 2359;
const SCI_GETMODEVENTMASK: u32 = 2378;
const SCI_SETSTATUS: u32 = 2382;
const SCI_GETSTATUS: u32 = 2383;
const SCI_CHOOSECARETX: u32 = 2399;
const SCI_POSITIONBEFORE: u32 = 2417;
const SCI_POSITIONAFTER: u32 = 2418;
const SCI_GETSELECTIONMODE: u32 = 2423;
const SCI_COUNTCHARACTERS: u32 = 2633;
const SCI_GETRANGEPOINTER: u32 = 2643;
const SCI_SETMULTIPLESELECTION: u32 = 2563;
const SCI_SETADDITIONALSELECTIONTYPING: u32 = 2565;
const SCI_SCROLLRANGE: u32 = 2569;
const SCI_GETSELECTIONS: u32 = 2570;
const SCI_SETMULTIPASTE: u32 = 2614;
const SCI_DROPSELECTIONN: u32 = 2671;
const SCI_SETTARGETRANGE: u32 = 2686;
const SCI_MULTIPLESELECTADDNEXT: u32 = 2688;
const SCI_MULTIPLESELECTADDEACH: u32 = 2689;
const SCI_TARGETWHOLEDOCUMENT: u32 = 2690;
const SCI_SETTARGETSTARTVIRTUALSPACE: u32 = 2728;
const SCI_GETTARGETSTARTVIRTUALSPACE: u32 = 2729;
const SCI_SETTARGETENDVIRTUALSPACE: u32 = 2730;
const SCI_GETTARGETENDVIRTUALSPACE: u32 = 2731;
const SCI_GETUNDOCURRENT: u32 = 2798;

const SCFIND_WHOLEWORD: usize = 0x2;
const SCFIND_MATCHCASE: usize = 0x4;
const SCFIND_REGEXP: usize = 0x0020_0000;
const SCFIND_REGEXP_SKIPCRLFASONE: usize = 0x0800_0000;
const SCFIND_REGEXP_DOTMATCHESNL: usize = 0x1000_0000;
const SCFIND_REGEXP_EMPTYMATCH_NOTAFTERMATCH: usize = 0x2000_0000;
const SCFIND_REGEXP_EMPTYMATCH_ALL: usize = 0x4000_0000;
const SCFIND_REGEXP_EMPTYMATCH_ALLOWATSTART: usize = 0x8000_0000;
const SC_STATUS_WARN_REGEX: isize = 1001;
const SC_SEL_RECTANGLE: isize = 1;
const SC_SEL_THIN: isize = 3;
const REGEX_BACKWARD_PROP: PCWSTR = w!("notex.Find.RegexBackward");
const MAX_DOCUMENT_MATCHES: usize = 5_000;
const MATCH_CONTEXT: usize = 16;
const MATCH_PREVIEW_BYTES: usize = 240;

pub struct SearchDocument {
    pub buffer_id: usize,
    pub label: String,
    pub path: Option<Rc<Path>>,
    pub(crate) saved: Option<SavedSource>,
    pub editor: HWND,
}

impl SearchDocument {
    fn saved_match_snapshot(&self) -> Option<Rc<SavedMatchSnapshot>> {
        const SCI_GETMODIFY: u32 = 2159;
        let source = self.saved?;
        let length = length(self.editor);
        if self.path.is_none()
            || !source.bounded(length)
            || send(self.editor, SCI_GETMODIFY, 0, 0) != 0
        {
            return None;
        }
        read_range(self.editor, 0..length, |bytes| {
            SavedMatchSnapshot::capture(source, bytes).map(Rc::new)
        })
        .flatten()
    }
}

#[derive(Default)]
pub struct ReplaceOutcome {
    pub occurrences: usize,
    pub changed: bool,
}

#[derive(Default)]
pub struct ReplaceOpenOutcome {
    pub changed_buffers: Vec<usize>,
    pub occurrences: usize,
    pub feedback: Option<String>,
}

pub fn configure_mark_editor(editor: HWND, theme: Option<&crate::editor::Theme>) {
    mark_search::configure_editor(editor);
    style_marks::configure(editor, crate::editor::Theme::mark_backgrounds(theme));
}

pub fn is_styled_mark(command: u16) -> bool {
    style_marks::is_command(command)
}

pub fn styled_mark(command: u16, owner: HWND, editor: HWND) -> io::Result<()> {
    style_marks::command(command, owner, editor)
}

pub fn configure_multi_select(editor: HWND) {
    send(editor, SCI_SETMULTIPLESELECTION, 1, 0);
    send(editor, SCI_SETADDITIONALSELECTIONTYPING, 1, 0);
    send(editor, SCI_SETMULTIPASTE, 1, 0); // SC_MULTIPASTE_EACH
}

const INCREMENTAL_INDICATOR: usize = 28; // SCE_UNIVERSAL_FOUND_STYLE_INC
const SCI_SETINDICATORCURRENT: u32 = 2500;
const SCI_GETINDICATORCURRENT: u32 = 2501;
const SCI_INDICATORFILLRANGE: u32 = 2504;
const SCI_INDICATORCLEARRANGE: u32 = 2505;

pub fn clear_incremental(editor: HWND) {
    let previous = send(editor, SCI_GETINDICATORCURRENT, 0, 0) as usize;
    send(editor, SCI_SETINDICATORCURRENT, INCREMENTAL_INDICATOR, 0);
    send(editor, SCI_INDICATORCLEARRANGE, 0, length(editor) as isize);
    send(editor, SCI_SETINDICATORCURRENT, previous, 0);
}

pub enum IncrementalDirection {
    Current,
    Next,
    Previous,
}

pub fn incremental(
    editor: HWND,
    options: &IncrementalOptions,
    direction: IncrementalDirection,
) -> io::Result<String> {
    clear_incremental(editor);
    if options.text.is_empty() {
        return Ok(String::new());
    }
    let query = Query {
        pattern: query_bytes(&options.text, false),
        replacement: vec![0],
        flags: if options.match_case {
            SCFIND_MATCHCASE
        } else {
            0
        },
        wrap: true,
        regex: false,
        backward: false,
        in_selection: false,
    };
    let _target = SearchTarget::save(editor);
    let selection = selection(editor);
    let limit = length(editor);
    let (start, end, wrap) = match direction {
        IncrementalDirection::Current => (selection.start, limit, 0),
        IncrementalDirection::Next => (selection.start.saturating_add(1), limit, 0),
        IncrementalDirection::Previous => (selection.end.saturating_sub(1), 0, limit),
    };
    let skip_to_wrap =
        start > limit || matches!(direction, IncrementalDirection::Previous) && selection.end == 0;
    let first = if skip_to_wrap {
        None
    } else {
        query.range(editor, start, end, 0)?
    };
    let matched = match first {
        Some(found) => Some(found),
        None if skip_to_wrap || start != wrap => query.range(editor, wrap, end, 0)?,
        None => None,
    };
    let Some(matched) = matched else {
        select(editor, selection.start..selection.start, false);
        return Ok("No matches".to_owned());
    };
    select(editor, matched.clone(), false);
    if !options.count && !options.highlight {
        return Ok("Match found".to_owned());
    }

    let previous = send(editor, SCI_GETINDICATORCURRENT, 0, 0) as usize;
    if options.highlight {
        send(editor, 2080, INCREMENTAL_INDICATOR, 7); // SCI_INDICSETSTYLE, INDIC_ROUNDBOX
        send(editor, 2082, INCREMENTAL_INDICATOR, 0x0090_a821); // SCI_INDICSETFORE
        send(editor, 2523, INCREMENTAL_INDICATOR, 75); // SCI_INDICSETALPHA
        send(editor, SCI_SETINDICATORCURRENT, INCREMENTAL_INDICATOR, 0);
    }
    let mut end = limit;
    let mut ordinal = 0;
    let mut matched_ordinal = 0;
    let count = query.scan(editor, 0, &mut end, |found| {
        ordinal += 1;
        if found == matched {
            matched_ordinal = ordinal;
        }
        if options.highlight {
            send(
                editor,
                SCI_INDICATORFILLRANGE,
                found.start,
                found.len() as isize,
            );
        }
        Ok(Some(found.end))
    });
    send(editor, SCI_SETINDICATORCURRENT, previous, 0);
    let count = count?;
    Ok(if options.count && matched_ordinal != 0 {
        format!("{matched_ordinal} of {count}")
    } else if options.count {
        format!("{count} matches")
    } else {
        "Match found".to_owned()
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Find,
    Replace,
    Mark,
}

#[derive(Default)]
pub struct Search {
    dialog: HWND,
    history: search_history::History,
    results: SearchResults,
    preview: mark_search::Preview,
    multi_select_flags: usize,
    behavior: FindBehavior,
}

impl Search {
    pub fn multi_select(&mut self, command: u16, editor: HWND) -> bool {
        if !(MULTI_SELECT_FIRST..=MULTI_SELECT_SKIP).contains(&command) {
            return false;
        }
        let count = send(editor, SCI_GETSELECTIONS, 0, 0).max(0) as usize;
        if command == MULTI_SELECT_UNDO {
            if count > 1 {
                send(editor, SCI_DROPSELECTIONN, count - 1, 0);
            }
            return true;
        }
        let all = command < MULTI_SELECT_FIRST + 4;
        if command != MULTI_SELECT_SKIP {
            self.multi_select_flags = [
                0,
                SCFIND_MATCHCASE,
                SCFIND_WHOLEWORD,
                SCFIND_MATCHCASE | SCFIND_WHOLEWORD,
            ][usize::from(command - MULTI_SELECT_FIRST) % 4];
        }
        let selected = selection(editor);
        if selected.is_empty() {
            let caret = selected.start;
            let start = send(editor, SCI_WORDSTARTPOSITION, caret, 1) as usize;
            let end = send(editor, SCI_WORDENDPOSITION, caret, 1) as usize;
            if start >= end {
                return true;
            }
            select(editor, start..end, false);
            if !all {
                return true;
            }
        }
        let _target = SearchTarget::save(editor);
        send(editor, SCI_TARGETWHOLEDOCUMENT, 0, 0);
        send(editor, SCI_SETSEARCHFLAGS, self.multi_select_flags, 0);
        send(
            editor,
            if all {
                SCI_MULTIPLESELECTADDEACH
            } else {
                SCI_MULTIPLESELECTADDNEXT
            },
            0,
            0,
        );
        if command == MULTI_SELECT_SKIP
            && count > 0
            && send(editor, SCI_GETSELECTIONS, 0, 0) as usize > count
        {
            send(editor, SCI_DROPSELECTIONN, count - 1, 0);
        }
        true
    }

    pub fn dialog(&self) -> HWND {
        if unsafe { IsWindowVisible(self.dialog) } != 0 {
            self.dialog
        } else {
            null_mut()
        }
    }

    /// Gives the origin and search text of the dialog, if it is shown, for Find in Files
    /// to open in its place. The dialog stays until `finish_hand_over`, so that there is
    /// no moment without a search window.
    pub fn hand_over(&mut self) -> Option<([i32; 2], String)> {
        let dialog = self.dialog();
        let mut bounds = RECT::default();
        if dialog.is_null() || unsafe { GetWindowRect(dialog, &mut bounds) } == 0 {
            return None;
        }
        let text = field(dialog, FIND_FIELD).unwrap_or_default();
        Some(([bounds.left, bounds.top], text))
    }

    /// Hides the dialog once Find in Files is shown in its place.
    pub fn finish_hand_over(&mut self) {
        let dialog = self.dialog();
        if !dialog.is_null() {
            hide_dialog(dialog);
        }
    }

    /// Fills in the text of the dialog, just opened where Find in Files was.
    pub fn take_over(&mut self, text: &str) {
        if self.dialog().is_null() {
            return;
        }
        if !text.is_empty() {
            set_text(self.dialog, FIND_FIELD, text);
            send(control(self.dialog, FIND_FIELD), CB_SETEDITSEL, 0, 0xffff_0000u32 as isize);
            self.schedule_preview();
        }
    }

    pub fn results_dialog(&self) -> HWND {
        self.results.dialog()
    }

    pub fn owns_results_panel(&self, window: HWND) -> bool {
        self.results.owns_panel(window)
    }

    pub fn schedule_preview(&self) {
        let dialog = self.dialog();
        if !dialog.is_null() && preview_enabled(dialog) {
            unsafe { SetTimer(dialog, PREVIEW_TIMER, PREVIEW_DELAY_MS, None) };
        }
    }

    pub fn report_stale_document_match(&self, refined: bool) {
        self.results.report_stale_match(refined);
    }

    pub fn selected_document_match(&mut self) -> Option<DocumentMatch> {
        self.results.selected()
    }

    pub fn step_document_match(&mut self, backward: bool) -> Option<DocumentMatch> {
        self.results.step_match(backward)
    }

    pub fn result_list(&self) -> Option<crate::results_navigation::List> {
        self.results.result_list()
    }

    pub fn selected_result_text(&self, whole_rows: bool) -> String {
        self.results.selected_text(whole_rows)
    }

    pub fn selected_result_paths(&self) -> Vec<PathBuf> {
        self.results.selected_paths()
    }

    pub fn remove_selected_results(&mut self) -> io::Result<()> {
        self.results.remove_selected()
    }

    pub fn layout_results(
        &self,
        content: RECT,
        status: i32,
        metrics: &crate::dpi::Metrics,
        available: bool,
        files: Option<&results_panel::Panel>,
    ) -> RECT {
        self.results
            .layout(content, status, metrics, available, files)
    }

    pub fn toggle_results_focus(&self, editor: HWND) {
        self.results.toggle_focus(editor);
    }

    pub fn show_document_results(&self) {
        self.results.activate();
    }

    pub fn select_result_group(&mut self, index: usize) -> io::Result<()> {
        self.results.select_group(index)
    }

    pub fn toggle_file_result_groups(&mut self, selected_file: bool) -> io::Result<()> {
        self.results.toggle_file_groups(selected_file)
    }

    pub(crate) fn set_result_folds(&mut self, folded: bool) -> io::Result<()> {
        self.results.set_all_folds(folded)
    }

    pub fn remove_result_group(&mut self) -> io::Result<()> {
        self.results.remove_group()
    }

    pub fn clear_result_groups(&mut self, keep_panel: bool) -> io::Result<()> {
        self.results.clear_groups(keep_panel)
    }

    pub fn results_dock_message(
        &mut self,
        action: WPARAM,
        value: LPARAM,
        owner: HWND,
        editor: HWND,
        files: Option<&results_panel::Panel>,
    ) -> io::Result<bool> {
        match action {
            results_dock::LAYOUT => {
                self.results.ensure_dock(owner)?;
                Ok(true)
            }
            results_dock::HIDE => Ok(self.results.hide(value as HWND, editor, files)),
            results_dock::RESIZE => Ok(self.results.resize(value as i32)),
            results_dock::PREVIEW_SIZE => Ok(self.results.preview_size(value as i32)),
            results_dock::CANCEL_SIZE => Ok(self.results.cancel_resize()),
            results_dock::SAVE_SIZE => self.results.save_size().map(|()| false),
            _ => Ok(false),
        }
    }

    pub fn document_result_sources(&self) -> HashSet<usize> {
        self.results
            .rows()
            .iter()
            .map(|row| row.location.buffer_id)
            .collect()
    }

    pub(crate) fn refine_document_results<'a>(
        &mut self,
        owner: HWND,
        sources: impl IntoIterator<Item = SearchDocument>,
        open_tabs: impl IntoIterator<Item = (usize, Option<&'a Path>)>,
    ) -> io::Result<()> {
        let dialog = self.results.dialog();
        if dialog.is_null() || self.results.rows().is_empty() {
            return Ok(());
        }
        let Some(options) = results_refinement::prompt(dialog)? else {
            return Ok(());
        };
        let (rows, status) =
            results_refinement::refine(dialog, self.results.rows(), sources, open_tabs, &options)?;
        self.results.show_refinement(owner, rows, &status)
    }

    pub fn back_document_results(&mut self) -> io::Result<()> {
        self.results.back()
    }

    pub fn find_all(
        &mut self,
        owner: HWND,
        current_only: bool,
        sources: impl IntoIterator<Item = SearchDocument>,
        recorded: Option<&MacroOptions>,
    ) -> io::Result<()> {
        let options = if let Some(options) = recorded {
            options.clone()
        } else {
            if self.dialog.is_null() {
                self.open(owner, null_mut(), Page::Find)?;
            }
            MacroOptions::from_dialog(self.dialog)?
        };
        let query = Query::from_options(&options);
        if query.pattern.len() == 1 {
            self.feedback(owner, "Enter text to find.", false);
            return Ok(());
        }
        if recorded.is_none() {
            self.remember(&options, false);
        }
        let mut rows = Vec::new();
        let mut searched = 0;
        let mut truncated = false;
        for source in sources {
            let editor = source.editor;
            let _target = SearchTarget::save(editor);
            let scope = if current_only && query.in_selection {
                selection(editor)
            } else {
                0..length(editor)
            };
            let mut end = scope.end;
            let mut snapshot = None;
            let result = query.scan(editor, scope.start, &mut end, |found| {
                if rows.len() == MAX_DOCUMENT_MATCHES {
                    truncated = true;
                    return Ok(None);
                }
                let next = found.end;
                let saved = snapshot.get_or_insert_with(|| source.saved_match_snapshot());
                rows.push(document_match_row(&source, found, saved.clone())?);
                Ok(Some(next))
            });
            if let Err(error) = result {
                self.feedback(owner, &error.to_string(), true);
                return Ok(());
            }
            searched += 1;
            if truncated {
                break;
            }
        }
        let total = rows.len();
        let status = if truncated {
            format!("Showing the first {total} matches. Additional matches were omitted.")
        } else {
            format!(
                "{total} {} in {searched} {} searched.",
                if total == 1 { "match" } else { "matches" },
                if searched == 1 {
                    "document"
                } else {
                    "documents"
                },
            )
        };
        let scope = if current_only {
            "Current document"
        } else {
            "Open documents"
        };
        let title = result_groups::title(scope, &options.find, total);
        self.results.show(owner, rows, &crate::ui_text::tr(&status), title)?;
        self.feedback(owner, &status, false);
        if total>0&&!crate::preferences::extra::with_current(|s|s.search_remains_open)&&!self.dialog.is_null(){unsafe{ShowWindow(self.dialog,SW_HIDE);}}
        if recorded.is_none() {
            let id = if current_only {
                FIND_ALL_CURRENT
            } else {
                FIND_ALL_OPEN
            };
            crate::macros::record_search(MacroSearch::capture(id, options));
        }
        Ok(())
    }

    pub fn command(&mut self, id: u16, owner: HWND, editor: HWND) -> io::Result<bool> {
        match id {
            FIND => self.open(owner, editor, Page::Find)?,
            REPLACE => self.open(owner, editor, Page::Replace)?,
            MARK => self.open(owner, editor, Page::Mark)?,
            VOLATILE_NEXT | VOLATILE_PREVIOUS | SELECT_FIND_NEXT | SELECT_FIND_PREVIOUS => {
                self.find_selection(owner, editor, id)?;
            }
            PREVIEW_REFRESH => {
                let dialog = self.dialog();
                let query = if !dialog.is_null() && preview_enabled(dialog) {
                    Some(Query::from_dialog(dialog)?)
                } else {
                    None
                };
                self.preview.update(owner, editor, query.as_ref())?;
            }
            REFRESH_SELECTION_SCOPE => {
                if !self.dialog().is_null() {
                    self.refresh_selection_scope(editor, true);
                }
            }
            CLEAR_MARKS if !self.dialog.is_null() => {
                let feedback = self.execute(id, editor)?;
                self.feedback(owner, &feedback, false);
            }
            COPY_MARKED_TEXT => {
                let copied = mark_search::copy_marked(owner, editor)?;
                if !self.dialog.is_null() {
                    let status = if copied {
                        "Copied marked text."
                    } else {
                        "No marked text."
                    };
                    self.feedback(owner, status, false);
                }
            }
            DELETE_FIND_HISTORY | DELETE_REPLACE_HISTORY => {
                let field = if id == DELETE_REPLACE_HISTORY {
                    REPLACE_FIELD
                } else {
                    FIND_FIELD
                };
                if let Err(error) = self.delete_history_entry(field) {
                    self.feedback(owner, &error.to_string(), false);
                }
            }
            REPLACE_AND_STOP if !self.dialog.is_null() => {
                let mut preferences = self.history.preferences;
                preferences.replace_stop = Some(checked(self.dialog, REPLACE_AND_STOP));
                self.history.remember(preferences, None, None)?;
            }
            FIND_NEXT
            | FIND_PREVIOUS
            | FIND_DIRECTION
            | FIND_OPPOSITE_DIRECTION
            | REPLACE_ONE
            | COUNT
            | MARK_ALL => {
                if self.dialog.is_null()
                    || self.dialog().is_null() && field(self.dialog, FIND_FIELD)?.is_empty()
                {
                    let page = if id == MARK_ALL {
                        Page::Mark
                    } else {
                        Page::Find
                    };
                    self.open(owner, editor, page)?;
                }
                let result = self.execute(id, editor);
                match result {
                    Ok(feedback) => self.feedback(owner, &feedback, false),
                    Err(error) => self.feedback(owner, &error.to_string(), true),
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub fn replace_all(
        &mut self,
        owner: HWND,
        editor: HWND,
        views: [HWND; 2],
    ) -> io::Result<ReplaceOutcome> {
        if self.dialog.is_null()
            || self.dialog().is_null() && field(self.dialog, FIND_FIELD)?.is_empty()
        {
            self.open(owner, editor, Page::Replace)?;
        }
        let options = MacroOptions::from_dialog(self.dialog)?;
        let query = Query::from_options(&options);
        if query.pattern.len() == 1 {
            self.feedback(owner, "Enter text to find.", false);
            return Ok(ReplaceOutcome::default());
        }
        self.remember(&options, true);
        crate::macros::record_search(MacroSearch::capture(REPLACE_ALL, options));
        let (outcome, result) =
            crate::macros::without_recording(|| query.replace_all(editor, views, false));
        match result {
            Ok(()) => self.feedback(owner, &replacement_count(outcome.occurrences), false),
            Err(error) => self.feedback(owner, &error.to_string(), true),
        }
        Ok(outcome)
    }

    pub fn replace_all_open(
        &mut self,
        owner: HWND,
        views: [HWND; 2],
        sources: impl IntoIterator<Item = SearchDocument>,
        recorded: Option<&MacroOptions>,
        mut before_change: impl FnMut(HWND),
    ) -> io::Result<ReplaceOpenOutcome> {
        let options = if let Some(options) = recorded {
            options.clone()
        } else {
            if self.dialog.is_null() {
                self.open(owner, null_mut(), Page::Replace)?;
            }
            MacroOptions::from_dialog(self.dialog)?
        };
        let query = Query::from_options(&options);
        let mut outcome = ReplaceOpenOutcome::default();
        if query.pattern.len() == 1 {
            self.feedback(owner, "Enter text to find.", false);
            outcome.feedback = Some("Enter text to find.".into());
            return Ok(outcome);
        }
        if searching_config(|node| node.attribute("confirmReplaceInAllOpenDocs"))
            .unwrap_or_default()
            .as_deref()
            != Some("no")
        {
            let dialog = self.dialog();
            let answer = unsafe {
                crate::confirmation::message_box(
                    if dialog.is_null() { owner } else { dialog },
                    w!("Replace all occurrences in all open documents?"),
                    w!("Replace in Open Documents"),
                    MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
                )
            };
            if answer != IDYES {
                return Ok(outcome);
            }
        }
        if recorded.is_none() {
            self.remember(&options, true);
            crate::macros::record_search(MacroSearch::capture(REPLACE_ALL_OPEN, options));
        }

        let mut seen = HashSet::new();
        for source in sources {
            if !seen.insert(source.buffer_id) || send(source.editor, SCI_GETREADONLY, 0, 0) != 0 {
                continue;
            }
            let (document, result) = crate::macros::without_recording(|| {
                query.replace_all_with(source.editor, views, true, || before_change(source.editor))
            });
            outcome.occurrences += document.occurrences;
            if document.changed {
                outcome.changed_buffers.push(source.buffer_id);
            }
            if let Err(error) = result {
                self.feedback(owner, &error.to_string(), true);
                return Ok(outcome);
            }
        }
        let feedback = format!(
            "Replaced {} in {} open document{}.",
            outcome.occurrences,
            outcome.changed_buffers.len(),
            if outcome.changed_buffers.len() == 1 {
                ""
            } else {
                "s"
            },
        );
        self.feedback(owner, &feedback, false);
        outcome.feedback = Some(feedback);
        Ok(outcome)
    }

    fn ensure_dialog(&mut self, owner: HWND) -> io::Result<()> {
        if self.dialog.is_null() {
            self.dialog = create_dialog(owner)?;
            self.history = search_history::History::load().unwrap_or_default();
            self.behavior = FindBehavior::load().unwrap_or_default();
            if self.behavior.regex_backward {
                unsafe { SetPropW(self.dialog, REGEX_BACKWARD_PROP, 1 as _) };
            }
            if self.history.compact() {
                set_compact_dialog(self.dialog, true);
            }
            if let Some(origin) = self.history.origin {
                restore_dialog_origin(self.dialog, origin);
            }
            apply_search_preferences(self.dialog, self.history.preferences);
            set_history(
                self.dialog,
                FIND_FIELD,
                &self.history.find,
                self.history
                    .find
                    .first()
                    .map(String::as_str)
                    .unwrap_or_default(),
            );
            set_history(
                self.dialog,
                REPLACE_FIELD,
                &self.history.replace,
                self.history
                    .replace
                    .first()
                    .map(String::as_str)
                    .unwrap_or_default(),
            );
        }
        Ok(())
    }

    fn open(&mut self, owner: HWND, editor: HWND, page: Page) -> io::Result<()> {
        self.ensure_dialog(owner)?;
        self.behavior = FindBehavior::load().unwrap_or_default();
        crate::preferences::extra::native::apply_dialog_font(self.dialog, crate::preferences::extra::with_current(|s|s.search_monospace));
        set_page(self.dialog, page);
        if page==Page::Mark{let(case,whole)=crate::preferences::extra::with_current(|s|(s.mark_match_case,s.mark_whole_word));unsafe{CheckDlgButton(self.dialog,MATCH_CASE.into(),u32::from(case));CheckDlgButton(self.dialog,WHOLE_WORD.into(),u32::from(whole));}}
        if self.behavior.fill_selection && !editor.is_null() {
            let selected = selection(editor);
            let source = if selected.is_empty()
                && self.behavior.fill_word
                && send(editor, SCI_GETSELECTIONS, 0, 0) == 1
            {
                let word = word_or_selection(editor);
                if !word.is_empty() {
                    select(editor, word.clone(), false);
                }
                word
            } else {
                selected
            };
            let count = send(
                editor,
                SCI_COUNTCHARACTERS,
                source.start,
                source.end as isize,
            );
            if (1..=self.behavior.fill_limit as isize).contains(&count) {
                // Scintilla includes all ranges for multiple selections.
                let selected_bytes = send(editor, SCI_GETSELTEXT, 0, 0);
                if (1..=(self.behavior.fill_limit * 4) as isize).contains(&selected_bytes) {
                    let mut bytes = vec![0; selected_bytes as usize + 1];
                    send(editor, SCI_GETSELTEXT, 0, bytes.as_mut_ptr() as isize);
                    if let Ok(text) = std::str::from_utf8(&bytes[..selected_bytes as usize]) {
                        if checked(self.dialog, EXTENDED) {
                            set_text(self.dialog, FIND_FIELD, &quote_extended(text));
                        } else if !text.contains(['\r', '\n', '\0']) {
                            set_text(self.dialog, FIND_FIELD, text);
                        }
                    }
                }
            }
        }
        self.refresh_selection_scope(editor, false);
        set_text(self.dialog, FEEDBACK, "");
        let replacement_has_query =
            page == Page::Replace && !field(self.dialog, FIND_FIELD)?.is_empty();
        let field_id = if replacement_has_query {
            REPLACE_FIELD
        } else {
            FIND_FIELD
        };
        place_handed_over(self.dialog);
        unsafe {
            ShowWindow(self.dialog, SW_SHOW);
            SetForegroundWindow(self.dialog);
            let input = control(self.dialog, field_id);
            SetFocus(input);
            SendMessageW(input, CB_SETEDITSEL, 0, 0xffff_0000u32 as isize);
        }
        if page == Page::Mark {
            self.preview.update(owner, editor, None)?;
        } else {
            self.schedule_preview();
        }
        Ok(())
    }

    fn refresh_selection_scope(&self, editor: HWND, reactivated: bool) {
        let count = scope_selection_characters(editor);
        let was_checked = checked(self.dialog, IN_SELECTION);
        let enabled = count != 0;
        unsafe { EnableWindow(control(self.dialog, IN_SELECTION), i32::from(enabled)) };
        if self.behavior.selection_threshold == 0 {
            return;
        }
        let checked = enabled && count >= self.behavior.selection_threshold;
        set_checked(self.dialog, IN_SELECTION, checked);
        if reactivated && checked != was_checked {
            for id in [COUNT, FIND_ALL_CURRENT, REPLACE_ALL, MARK_ALL, CLEAR_MARKS] {
                let mut message = MSG::default();
                if unsafe {
                    PeekMessageW(
                        &mut message,
                        control(self.dialog, id),
                        WM_LBUTTONDOWN,
                        WM_LBUTTONUP,
                        PM_REMOVE,
                    )
                } != 0
                {
                    self.feedback(
                        self.dialog,
                        "Selection scope changed. Review In selection and run the search again.",
                        true,
                    );
                    break;
                }
            }
        }
    }

    fn find_selection(&mut self, owner: HWND, editor: HWND, id: u16) -> io::Result<()> {
        let remember = matches!(id, SELECT_FIND_NEXT | SELECT_FIND_PREVIOUS);
        let backward = matches!(id, VOLATILE_PREVIOUS | SELECT_FIND_PREVIOUS);
        let selected = selection(editor);
        let range = word_or_selection(editor);
        if selected.is_empty() && !range.is_empty() {
            select(editor, range.clone(), false);
        }
        if range.len() > 16_383 * 4 {
            return Ok(());
        }
        let Some(text) = read_range(editor, range, |bytes| {
            let end = bytes
                .iter()
                .position(|&byte| byte == 0)
                .unwrap_or(bytes.len());
            String::from_utf8_lossy(&bytes[..end]).into_owned()
        })
        .filter(|text| !text.is_empty()) else {
            return Ok(());
        };
        let options = if remember {
            self.ensure_dialog(owner)?;
            let limit = self.behavior.fill_limit;
            if text.chars().take(limit + 1).count() > limit {
                return Ok(());
            }
            set_text(self.dialog, FIND_FIELD, &text);
            let mut options = MacroOptions::from_dialog(self.dialog)?;
            options.find = text;
            self.remember(&options, false);
            options
        } else {
            MacroOptions {
                find: text,
                flags: MACRO_WRAP,
                ..MacroOptions::default()
            }
        };
        let query = Query::from_options(&MacroOptions { mode: 0, ..options });
        let status = query.find(editor, backward)?;
        if !self.dialog.is_null() {
            set_text(self.dialog, FEEDBACK, &crate::ui_text::tr(status));
        }
        Ok(())
    }

    fn execute(&mut self, id: u16, editor: HWND) -> io::Result<String> {
        let options = MacroOptions::from_dialog(self.dialog)?;
        let mut query = Query::from_options(&options);
        let opposite = id == FIND_OPPOSITE_DIRECTION;
        if opposite {
            query.backward = !query.backward;
        }
        let backward = match id {
            FIND_PREVIOUS => true,
            FIND_NEXT => false,
            FIND_DIRECTION | FIND_OPPOSITE_DIRECTION | REPLACE_ONE => query.backward,
            _ => false,
        };
        if query.regex && backward && !self.behavior.regex_backward {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "Backward regular expression search is disabled.",
            ));
        }
        let mut action = MacroSearch::capture(id, options);
        let result = crate::macros::without_recording(|| {
            action.execute_query(editor, &query, checked(self.dialog, REPLACE_AND_STOP))
        });
        if result.is_ok() && (query.pattern.len() > 1 || id == CLEAR_MARKS) {
            self.remember(&action.options, id == REPLACE_ONE);
            if opposite {
                action.options.flags ^= MACRO_FORWARD;
            }
            crate::macros::record_search(action);
        }
        result
    }

    fn delete_history_entry(&mut self, id: u16) -> io::Result<()> {
        let combo = control(self.dialog, id);
        if send(combo, CB_GETDROPPEDSTATE, 0, 0) == 0 {
            return Ok(());
        }
        let Ok(index) = usize::try_from(send(combo, CB_GETCURSEL, 0, 0)) else {
            return Ok(());
        };
        let count = send(combo, CB_GETLBTEXTLEN, index, 0);
        if !(0..=search_history::MAX_TEXT_UNITS as isize).contains(&count) {
            return Ok(());
        }
        let mut text = vec![0u16; count as usize + 1];
        let copied = send(combo, CB_GETLBTEXT, index, text.as_mut_ptr() as isize);
        if copied != count {
            return Ok(());
        }
        let value = String::from_utf16(&text[..count as usize]).map_err(io::Error::other)?;
        self.history.forget(id == REPLACE_FIELD, &value)?;
        let remaining = send(combo, CB_DELETESTRING, index, 0);
        send(combo, CB_SHOWDROPDOWN, 0, 0);
        if remaining > 0 {
            send(combo, CB_SETCURSEL, index.min(remaining as usize - 1), 0);
        }
        update_preview_later(self.dialog, false);
        Ok(())
    }

    fn remember(&mut self, options: &MacroOptions, replace: bool) {
        let preferences = search_history::Preferences {
            mode: options.mode,
            flags: options.flags,
            live_highlight: checked(self.dialog, LIVE_HIGHLIGHT),
            replace_stop: Some(checked(self.dialog, REPLACE_AND_STOP)),
        };
        if let Ok(true) = self.history.remember(
            preferences,
            (!options.find.is_empty()).then_some(options.find.as_str()),
            replace.then_some(options.replacement.as_str()),
        ) {
            for (id, entries) in [
                (FIND_FIELD, &self.history.find),
                (REPLACE_FIELD, &self.history.replace),
            ] {
                if let Ok(text) = field(self.dialog, id) {
                    set_history(self.dialog, id, entries, &text);
                }
            }
        }
    }

    pub fn preference_find_flags(&self)->u16 { self.history.preferences.flags }

    pub fn replace_stops(&self) -> bool {
        if self.dialog.is_null() {
            search_history::History::load()
                .unwrap_or_default()
                .preferences
                .replace_stop
                .unwrap_or_default()
        } else {
            checked(self.dialog, REPLACE_AND_STOP)
        }
    }

    fn feedback(&self, owner: HWND, text: &str, error: bool) {
        crate::preferences::extra::sound::feedback(crate::preferences::extra::with_current(|s|s.mute_sounds),text,error);
        set_text(self.dialog, FEEDBACK, &crate::ui_text::tr(text));
        if self.dialog().is_null() && (error || text == "No match found.") {
            let text = wide(text);
            unsafe {
                crate::confirmation::message_box(
                    owner,
                    text.as_ptr(),
                    w!("Find and Replace"),
                    MB_OK | MB_ICONINFORMATION,
                )
            };
        }
    }
}

struct Query {
    pattern: Vec<u8>,
    replacement: Vec<u8>,
    flags: usize,
    wrap: bool,
    regex: bool,
    backward: bool,
    in_selection: bool,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
pub enum MacroCommand {
    Find,
    FindNext,
    FindPrevious,
    FindAllCurrent,
    FindAllOpen,
    FindInFiles,
    FindInProjects,
    ReplaceInFiles,
    ReplaceInProjects,
    Replace,
    ReplaceAll,
    ReplaceAllOpen,
    Count,
    Mark,
    ClearMarks,
}

impl MacroCommand {
    pub fn from_legacy(value: i32) -> Option<Self> {
        Some(match value {
            1 => Self::Find,
            1723 => Self::FindNext,
            1721 => Self::FindPrevious,
            1641 => Self::FindAllCurrent,
            1636 => Self::FindAllOpen,
            1656 => Self::FindInFiles,
            1666 => Self::FindInProjects,
            1660 => Self::ReplaceInFiles,
            1665 => Self::ReplaceInProjects,
            1608 => Self::Replace,
            1609 => Self::ReplaceAll,
            1635 => Self::ReplaceAllOpen,
            1614 => Self::Count,
            1615 => Self::Mark,
            1633 => Self::ClearMarks,
            _ => return None,
        })
    }

    fn from_dialog_command(id: u16) -> Self {
        match id {
            FIND_NEXT => Self::FindNext,
            FIND_PREVIOUS => Self::FindPrevious,
            FIND_DIRECTION | FIND_OPPOSITE_DIRECTION => Self::Find,
            FIND_ALL_CURRENT => Self::FindAllCurrent,
            FIND_ALL_OPEN => Self::FindAllOpen,
            REPLACE_ONE => Self::Replace,
            REPLACE_ALL => Self::ReplaceAll,
            REPLACE_ALL_OPEN => Self::ReplaceAllOpen,
            COUNT => Self::Count,
            MARK_ALL => Self::Mark,
            CLEAR_MARKS => Self::ClearMarks,
            _ => unreachable!(),
        }
    }

    pub fn file_search_in_projects(self) -> Option<bool> {
        match self {
            Self::FindInFiles | Self::ReplaceInFiles => Some(false),
            Self::FindInProjects | Self::ReplaceInProjects => Some(true),
            _ => None,
        }
    }

    pub fn replaces_files(self) -> bool {
        matches!(self, Self::ReplaceInFiles | Self::ReplaceInProjects)
    }
}

pub const MACRO_WHOLE_WORD: u16 = 1;
pub const MACRO_MATCH_CASE: u16 = 2;
const MACRO_PURGE: u16 = 4;
const MACRO_BOOKMARK: u16 = 16;
const MACRO_SELECTION: u16 = 128;
const MACRO_WRAP: u16 = 256;
const MACRO_FORWARD: u16 = 512;
pub const MACRO_DOT_NEWLINE: u16 = 1024;
pub const MACRO_FILE_RECURSIVE: u16 = 32;
pub const MACRO_FILE_HIDDEN: u16 = 64;
pub const MACRO_PROJECT_PANELS: [u16; 3] = [128, 256, 512];

#[derive(Clone, Deserialize, Serialize)]
pub struct MacroOptions {
    pub find: String,
    pub replacement: String,
    pub mode: u8,
    pub flags: u16,
}

impl Default for MacroOptions {
    fn default() -> Self {
        Self {
            find: String::new(),
            replacement: String::new(),
            mode: 0,
            flags: MACRO_WHOLE_WORD | MACRO_MATCH_CASE | MACRO_WRAP | MACRO_FORWARD,
        }
    }
}

impl MacroOptions {
    fn from_dialog(dialog: HWND) -> io::Result<Self> {
        let mut flags = 0;
        for (id, bit, invert) in [
            (WHOLE_WORD, MACRO_WHOLE_WORD, false),
            (MATCH_CASE, MACRO_MATCH_CASE, false),
            (PURGE_MARKS, MACRO_PURGE, false),
            (BOOKMARK_LINE, MACRO_BOOKMARK, false),
            (IN_SELECTION, MACRO_SELECTION, false),
            (WRAP, MACRO_WRAP, false),
            (BACKWARD, MACRO_FORWARD, true),
            (DOT_MATCHES_NEWLINE, MACRO_DOT_NEWLINE, false),
        ] {
            if (id != IN_SELECTION || unsafe { IsWindowEnabled(control(dialog, id)) } != 0)
                && checked(dialog, id) != invert
            {
                flags |= bit;
            }
        }
        Ok(Self {
            find: field(dialog, FIND_FIELD)?,
            replacement: field(dialog, REPLACE_FIELD)?,
            mode: if checked(dialog, REGEX) {
                2
            } else {
                u8::from(checked(dialog, EXTENDED))
            },
            flags,
        })
    }

    pub fn has(&self, flag: u16) -> bool {
        self.flags & flag != 0
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
pub struct MacroFileOptions {
    pub directory: Vec<u16>,
    pub filters: String,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct MacroSearch {
    pub command: MacroCommand,
    pub options: MacroOptions,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<MacroFileOptions>,
}

impl MacroSearch {
    fn capture(id: u16, options: MacroOptions) -> Self {
        let mut options = options;
        if id == CLEAR_MARKS {
            options.find.clear();
            options.replacement.clear();
        }
        Self {
            command: MacroCommand::from_dialog_command(id),
            options,
            file: None,
        }
    }

    pub fn execute(
        &self,
        editor: HWND,
        views: [HWND; 2],
        replace_stop: bool,
    ) -> (bool, io::Result<String>) {
        let query = Query::from_options(&self.options);
        let backward = matches!(self.command, MacroCommand::FindPrevious)
            || matches!(self.command, MacroCommand::Find | MacroCommand::Replace) && query.backward;
        if query.regex && backward && !FindBehavior::load().unwrap_or_default().regex_backward {
            return (
                false,
                Ok("Backward regular expression search is disabled.".into()),
            );
        }
        if matches!(self.command, MacroCommand::ReplaceAll) && query.pattern.len() > 1 {
            let (outcome, result) = query.replace_all(editor, views, false);
            return (
                outcome.changed,
                result.map(|()| replacement_count(outcome.occurrences)),
            );
        }
        (false, self.execute_query(editor, &query, replace_stop))
    }

    fn execute_query(&self, editor: HWND, query: &Query, replace_stop: bool) -> io::Result<String> {
        if matches!(self.command, MacroCommand::ClearMarks) {
            mark_search::clear_marks(editor, query.in_selection, self.options.has(MACRO_BOOKMARK));
            return Ok(String::new());
        }
        if query.pattern.len() == 1 {
            return Ok("Enter text to find.".into());
        }
        match self.command {
            MacroCommand::Find => Ok(query.find(editor, query.backward)?.into()),
            MacroCommand::FindNext => Ok(query.find(editor, false)?.into()),
            MacroCommand::FindPrevious => Ok(query.find(editor, true)?.into()),
            MacroCommand::Replace => query.replace_one(editor, replace_stop),
            MacroCommand::Count => {
                let count = query.count(editor)?;
                Ok(format!(
                    "Count: {count} match{}",
                    if count == 1 { "" } else { "es" }
                ))
            }
            MacroCommand::Mark => {
                let count = mark_search::mark_all(
                    editor,
                    query,
                    self.options.has(MACRO_BOOKMARK),
                    self.options.has(MACRO_PURGE),
                )?;
                Ok(format!(
                    "Mark: {count} match{}",
                    if count == 1 { "" } else { "es" }
                ))
            }
            MacroCommand::ReplaceAll
            | MacroCommand::ReplaceAllOpen
            | MacroCommand::ClearMarks
            | MacroCommand::FindAllCurrent
            | MacroCommand::FindAllOpen
            | MacroCommand::FindInFiles
            | MacroCommand::FindInProjects
            | MacroCommand::ReplaceInFiles
            | MacroCommand::ReplaceInProjects => unreachable!(),
        }
    }
}

fn replacement_count(count: usize) -> String {
    format!(
        "Replaced {count} occurrence{}.",
        if count == 1 { "" } else { "s" }
    )
}

struct ReplaceBatch {
    editor: HWND,
    masks: [Option<(HWND, usize)>; 3],
}

impl ReplaceBatch {
    fn new(editor: HWND, views: [HWND; 2]) -> Self {
        let document = send(editor, SCI_GETDOCPOINTER, 0, 0);
        let [first, second] = views;
        let peers = [first, if second == first { null_mut() } else { second }];
        let mut masks = [None; 3];
        for (index, view) in std::iter::once(editor).chain(peers).enumerate() {
            if view.is_null()
                || index != 0 && (view == editor || send(view, SCI_GETDOCPOINTER, 0, 0) != document)
            {
                continue;
            }
            let mask = send(view, SCI_GETMODEVENTMASK, 0, 0) as usize;
            send(view, SCI_SETMODEVENTMASK, 0, 0);
            masks[index] = Some((view, mask));
        }
        send(editor, SCI_BEGINUNDOACTION, 0, 0);
        Self { editor, masks }
    }
}

impl Drop for ReplaceBatch {
    fn drop(&mut self) {
        send(self.editor, SCI_ENDUNDOACTION, 0, 0);
        for (view, mask) in self.masks.into_iter().flatten() {
            send(view, SCI_SETMODEVENTMASK, mask, 0);
        }
    }
}

impl Query {
    fn from_dialog(dialog: HWND) -> io::Result<Self> {
        Ok(Self::from_options(&MacroOptions::from_dialog(dialog)?))
    }

    fn from_options(options: &MacroOptions) -> Self {
        let regex = options.mode == 2;
        let extended = options.mode == 1;
        let mut flags = 0;
        if options.has(MACRO_MATCH_CASE) {
            flags |= SCFIND_MATCHCASE;
        }
        if regex {
            flags |= SCFIND_REGEXP | SCFIND_REGEXP_SKIPCRLFASONE;
            if options.has(MACRO_DOT_NEWLINE) {
                flags |= SCFIND_REGEXP_DOTMATCHESNL;
            }
        } else if options.has(MACRO_WHOLE_WORD) {
            flags |= SCFIND_WHOLEWORD;
        }
        Self {
            pattern: query_bytes(&options.find, extended),
            replacement: query_bytes(&options.replacement, extended),
            flags,
            wrap: options.has(MACRO_WRAP),
            regex,
            backward: !options.has(MACRO_FORWARD),
            in_selection: options.has(MACRO_SELECTION),
        }
    }

    fn range(
        &self,
        editor: HWND,
        start: usize,
        end: usize,
        empty_flags: usize,
    ) -> io::Result<Option<Range<usize>>> {
        let flags = self.flags | if self.regex { empty_flags } else { 0 };
        send(editor, SCI_SETSTATUS, 0, 0);
        send(editor, SCI_SETSEARCHFLAGS, flags, 0);
        send(editor, SCI_SETTARGETRANGE, start, end as isize);
        let found = send(
            editor,
            SCI_SEARCHINTARGET,
            self.pattern.len() - 1,
            self.pattern.as_ptr() as isize,
        );
        let status = send(editor, SCI_GETSTATUS, 0, 0);
        if found == -2 || status == SC_STATUS_WARN_REGEX {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Invalid regular expression.",
            ));
        }
        if found < -1 || status != 0 {
            return Err(io::Error::other("Search failed."));
        }
        Ok((found >= 0).then(|| found as usize..send(editor, SCI_GETTARGETEND, 0, 0) as usize))
    }

    fn find(&self, editor: HWND, backward: bool) -> io::Result<&'static str> {
        let selected = selection(editor);
        let (start, skip_to_wrap) = if backward {
            // Keep one byte less than the current match's right edge so
            // an earlier overlapping match can still be found.
            (selected.end.saturating_sub(1), selected.end == 0)
        } else {
            (selected.end, false)
        };
        let (found, status) = self.find_from(
            editor,
            start,
            backward,
            skip_to_wrap,
            SCFIND_REGEXP_EMPTYMATCH_ALL,
        )?;
        if let Some(found) = found {
            select(editor, found, false);
        }
        Ok(status)
    }

    fn find_from(
        &self,
        editor: HWND,
        start: usize,
        backward: bool,
        skip_to_wrap: bool,
        mut empty_flags: usize,
    ) -> io::Result<(Option<Range<usize>>, &'static str)> {
        // An explicit caret/target can sit between CR and LF even though
        // ordinary caret movement treats the pair as one line ending.
        if start != 0
            && send(editor, SCI_GETCHARAT, start - 1, 0) == isize::from(b'\r')
            && send(editor, SCI_GETCHARAT, start, 0) == isize::from(b'\n')
        {
            empty_flags = 0;
        }
        let length = length(editor);
        let end = if backward { 0 } else { length };
        if !skip_to_wrap && let Some(found) = self.range(editor, start, end, empty_flags)? {
            return Ok((Some(found), "Match found."));
        }
        let wrap_start = if backward { length } else { 0 };
        if self.wrap
            && (skip_to_wrap || start != wrap_start || self.regex)
            && let Some(found) = self.range(editor, wrap_start, end, empty_flags)?
        {
            return Ok((
                Some(found),
                if backward {
                    "Continued from the end of the document."
                } else {
                    "Continued from the start of the document."
                },
            ));
        }
        Ok((None, "No match found."))
    }

    fn replace_one(&self, editor: HWND, stop: bool) -> io::Result<String> {
        check_writable(editor)?;
        let selected = selection(editor);
        let (found, status) = self.find_from(
            editor,
            if self.backward {
                selected.end
            } else {
                selected.start
            },
            self.backward,
            self.backward && selected.end == 0,
            SCFIND_REGEXP_EMPTYMATCH_ALL | SCFIND_REGEXP_EMPTYMATCH_ALLOWATSTART,
        )?;
        let Some(found) = found else {
            return Ok(status.into());
        };
        if found != selected {
            select(editor, found, false);
            return Ok(status.into());
        }
        let end = self.replace_target(editor, selected.start)?;
        select(editor, end..end, false);
        if stop {
            return Ok("Replaced 1 occurrence.".into());
        }
        let (next, _) = self.find_from(
            editor,
            end,
            self.backward,
            self.backward && end == 0,
            SCFIND_REGEXP_EMPTYMATCH_NOTAFTERMATCH,
        )?;
        if let Some(found) = next {
            select(editor, found, false);
            Ok("Replaced 1 occurrence and found another match.".into())
        } else {
            Ok("Replaced 1 occurrence.".into())
        }
    }

    fn replace_all(
        &self,
        editor: HWND,
        views: [HWND; 2],
        entire_document: bool,
    ) -> (ReplaceOutcome, io::Result<()>) {
        self.replace_all_with(editor, views, entire_document, || {})
    }

    fn replace_all_with(
        &self,
        editor: HWND,
        views: [HWND; 2],
        entire_document: bool,
        mut before_change: impl FnMut(),
    ) -> (ReplaceOutcome, io::Result<()>) {
        if let Err(error) = check_writable(editor) {
            return (ReplaceOutcome::default(), Err(error));
        }
        let original_length = length(editor);
        let original_undo = send(editor, SCI_GETUNDOCURRENT, 0, 0);
        let scope = if entire_document {
            0..original_length
        } else {
            self.scope(editor)
        };
        let _batch = ReplaceBatch::new(editor, views);
        let mut occurrences = 0;
        let mut end = scope.end;
        let result = self.scan(editor, scope.start, &mut end, |found| {
            if occurrences == 0 {
                before_change();
            }
            let replacement_end = self.replace_target(editor, found.start)?;
            occurrences += 1;
            Ok(Some(replacement_end))
        });
        if !entire_document && self.in_selection && result.is_ok() && occurrences != 0 {
            select(editor, scope.start..end, false);
        }
        let changed = occurrences != 0
            || result.is_err()
                && (length(editor) != original_length
                    || send(editor, SCI_GETUNDOCURRENT, 0, 0) != original_undo);
        (
            ReplaceOutcome {
                occurrences,
                changed,
            },
            result.map(|_| ()),
        )
    }

    fn count(&self, editor: HWND) -> io::Result<usize> {
        let _target = SearchTarget::save(editor);
        let scope = self.scope(editor);
        let mut end = scope.end;
        self.scan(editor, scope.start, &mut end, |found| Ok(Some(found.end)))
    }

    fn scope(&self, editor: HWND) -> Range<usize> {
        let selected = selection(editor);
        if self.in_selection {
            selected
        } else if self.wrap {
            0..length(editor)
        } else if self.backward {
            0..selected.end
        } else {
            selected.start..length(editor)
        }
    }

    fn scan(
        &self,
        editor: HWND,
        mut cursor: usize,
        end: &mut usize,
        mut visit: impl FnMut(Range<usize>) -> io::Result<Option<usize>>,
    ) -> io::Result<usize> {
        let mut count = 0;
        if cursor == *end {
            return Ok(count);
        }
        while cursor <= *end {
            let flags = SCFIND_REGEXP_EMPTYMATCH_NOTAFTERMATCH
                | if count == 0 {
                    SCFIND_REGEXP_EMPTYMATCH_ALLOWATSTART
                } else {
                    0
                };
            let Some(found) = self.range(editor, cursor, *end, flags)? else {
                break;
            };
            if found.end > *end {
                break;
            }
            if count > 0 && found.is_empty() && found.start == cursor {
                // Boost suppresses an empty continuation at the previous end.
                // Ensure progress even if a replacement invalidated that state.
                let next = position_after(editor, cursor);
                if next <= cursor {
                    break;
                }
                cursor = next;
                continue;
            }
            let match_end = found.end;
            let final_match = match_end == *end;
            let Some(next) = visit(found)? else {
                break;
            };
            *end = *end - match_end + next;
            cursor = next;
            count += 1;
            if final_match {
                break;
            }
        }
        Ok(count)
    }

    fn replace_target(&self, editor: HWND, start: usize) -> io::Result<usize> {
        let message = if self.regex {
            SCI_REPLACETARGETRE
        } else {
            SCI_REPLACETARGET
        };
        let replaced = send(
            editor,
            message,
            self.replacement.len() - 1,
            self.replacement.as_ptr() as isize,
        );
        if replaced < 0 || send(editor, SCI_GETSTATUS, 0, 0) != 0 {
            return Err(io::Error::other("Could not replace the match."));
        }
        Ok(start + replaced as usize)
    }
}

pub(crate) fn valid_document_match(editor: HWND, hit: &DocumentMatch, length: usize) -> bool {
    let range = &hit.range;
    range.start <= range.end
        && range.end <= length
        && at_character_boundary(editor, range.start, length)
        && at_character_boundary(editor, range.end, length)
        && match_signature(editor, range, length) == Some(hit.signature)
}

pub fn select_document_match(editor: HWND, hit: &DocumentMatch) -> bool {
    if valid_document_match(editor, hit, length(editor)) {
        reveal_match(editor, hit.range.clone());
        return true;
    }
    if hit.is_refined() {
        return false;
    }
    let lines = send(editor, SCI_GETLINECOUNT, 0, 0).max(1) as usize;
    let line = hit.line.min(lines - 1);
    let start = send(editor, SCI_POSITIONFROMLINE, line, 0).max(0) as usize;
    reveal_match(editor, start..start);
    false
}

pub(crate) fn select_verified_file_range(
    editor: HWND,
    range: Range<usize>,
    current: impl FnOnce(&[u8]) -> bool,
) -> bool {
    if !verify_file_range(editor, &range, current) {
        return false;
    }
    reveal_match(editor, range);
    true
}

pub(crate) fn verify_file_range(
    editor: HWND,
    range: &Range<usize>,
    current: impl FnOnce(&[u8]) -> bool,
) -> bool {
    let length = length(editor);
    range.start <= range.end
        && range.end <= length
        && at_character_boundary(editor, range.start, length)
        && at_character_boundary(editor, range.end, length)
        && read_range(editor, 0..length, current) == Some(true)
}

fn document_match_row(
    source: &SearchDocument,
    range: Range<usize>,
    reopen: Option<Rc<SavedMatchSnapshot>>,
) -> io::Result<MatchRow> {
    let editor = source.editor;
    let line = send(editor, SCI_LINEFROMPOSITION, range.start, 0).max(0) as usize;
    let column = send(editor, SCI_GETCOLUMN, range.start, 0).max(0) as usize;
    let line_start = send(editor, SCI_POSITIONFROMLINE, line, 0).max(0) as usize;
    let line_end = send(editor, SCI_GETLINEENDPOSITION, line, 0).max(0) as usize;
    let start = line_start.max(range.start.saturating_sub(MATCH_PREVIEW_BYTES / 3));
    let end = line_end.min(start + MATCH_PREVIEW_BYTES);
    let (raw, clip, valid) =
        read_range(
            editor,
            start..end,
            |bytes| match result_match_marks::clip_utf8(bytes) {
                Some((text, clip)) => (text.to_owned(), clip, true),
                None => (
                    String::from_utf8_lossy(bytes).into_owned(),
                    0..bytes.len(),
                    false,
                ),
            },
        )
        .unwrap_or_default();
    let preview_start = start + clip.start;
    let preview_end = start + clip.end;
    let leading = preview_start > line_start;
    let trailing = preview_end < line_end;
    let prefix = format!("{} ({}:{}): ", source.label, line + 1, column + 1);
    let projection = if valid {
        result_match_marks::Preview::new(
            preview_start,
            &raw,
            true,
            leading,
            prefix.encode_utf16().count(),
        )
    } else {
        None
    };
    let preview = raw.trim().replace('\0', "␀").replace('\t', " ");
    let display = result_selection::source_excerpt(&preview, leading, trailing);
    let label = prefix + &display;
    let copy_line = result_selection::source_excerpt(&raw, leading, trailing);
    let signature = match_signature(editor, &range, length(editor))
        .ok_or_else(|| io::Error::other("Could not read the matched text."))?;
    Ok(MatchRow {
        location: DocumentMatch {
            buffer_id: source.buffer_id,
            range,
            line,
            signature,
            source_path: source.path.clone(),
            reopen,
            refined_source: None,
        },
        label,
        source_label_len: source.label.len(),
        line_number: result_listbox::LineNumber::new(&source.label, line),
        copy_line,
        preview: projection,
    })
}

fn match_signature(editor: HWND, range: &Range<usize>, length: usize) -> Option<u64> {
    let span = if range.is_empty() {
        range.start.saturating_sub(MATCH_CONTEXT)
            ..range.end.saturating_add(MATCH_CONTEXT).min(length)
    } else {
        range.clone()
    };
    read_range(editor, span, |bytes| {
        let mut hash = DefaultHasher::new();
        bytes.hash(&mut hash);
        hash.finish()
    })
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct ContentFingerprint {
    length: usize,
    hash: u64,
}

impl ContentFingerprint {
    fn capture(editor: HWND, length: usize) -> Option<Self> {
        const CHUNK: usize = 64 * 1024;
        let mut hash = DefaultHasher::new();
        for start in (0..length).step_by(CHUNK) {
            let end = start.saturating_add(CHUNK).min(length);
            read_range(editor, start..end, |bytes| hash.write(bytes))?;
        }
        Some(Self {
            length,
            hash: hash.finish(),
        })
    }

    fn matches(self, editor: HWND, length: usize) -> bool {
        self.length == length && Self::capture(editor, length) == Some(self)
    }
}

fn read_range<T>(editor: HWND, range: Range<usize>, read: impl FnOnce(&[u8]) -> T) -> Option<T> {
    if range.is_empty() {
        return Some(read(&[]));
    }
    let pointer = send(
        editor,
        SCI_GETRANGEPOINTER,
        range.start,
        range.len() as isize,
    ) as *const u8;
    if pointer.is_null() {
        return None;
    }
    // The range remains valid while these local readers copy or hash it.
    // Neither reader sends messages back to Scintilla.
    Some(read(unsafe {
        std::slice::from_raw_parts(pointer, range.len())
    }))
}

fn at_character_boundary(editor: HWND, position: usize, length: usize) -> bool {
    position == length || send(editor, SCI_GETCHARAT, position, 0) as u8 & 0xc0 != 0x80
}

fn reveal_match(editor: HWND, range: Range<usize>) {
    let [start_line, end_line] = [range.start, range.end]
        .map(|position| send(editor, SCI_LINEFROMPOSITION, position, 0).max(0) as usize);
    for line in [start_line, end_line] {
        send(editor, SCI_ENSUREVISIBLE, line, 0);
    }
    // The native default visible policy centers an offscreen line and leaves a
    // visible one in place. Do not change the editor's configured policy.
    send(editor, SCI_ENSUREVISIBLEENFORCEPOLICY, end_line, 0);
    send(editor, SCI_SCROLLRANGE, range.start, range.end as isize);
    send(editor, SCI_SETSEL, range.start, range.end as isize);
    send(editor, SCI_CHOOSECARETX, 0, 0);
}

pub(crate) fn query_bytes(text: &str, extended: bool) -> Vec<u8> {
    let mut bytes = if extended {
        decode_extended(text).into_bytes()
    } else {
        text.as_bytes().to_vec()
    };
    // Boost requires a terminator for regex. Scintilla's literal searches and
    // replacements use the explicit length and can contain embedded NULs.
    bytes.push(0);
    bytes
}

fn decode_extended(text: &str) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut result = Vec::with_capacity(units.len());
    let mut index = 0;
    while index < units.len() {
        if units[index] == u16::from(b'\\')
            && let Some(&escaped) = units.get(index + 1)
        {
            let escape = u8::try_from(escaped).ok();
            let simple = match escape {
                Some(b'r') => Some(b'\r'),
                Some(b'n') => Some(b'\n'),
                Some(b'0') => Some(0),
                Some(b't') => Some(b'\t'),
                Some(b'\\') => Some(b'\\'),
                _ => None,
            };
            if let Some(value) = simple {
                result.push(u16::from(value));
                index += 2;
                continue;
            }
            let numeric = match escape {
                Some(b'b') => Some((8, 2)),
                Some(b'o') => Some((3, 8)),
                Some(b'd') => Some((3, 10)),
                Some(b'x') => Some((2, 16)),
                Some(b'u') => Some((4, 16)),
                _ => None,
            };
            if let Some((width, radix)) = numeric
                && let Some(digits) = units.get(index + 2..index + 2 + width)
                && let Some(value) = digits.iter().try_fold(0_u16, |value, &digit| {
                    let digit = char::from_u32(u32::from(digit))?.to_digit(radix)? as u16;
                    Some(value * radix as u16 + digit)
                })
            {
                result.push(value);
                index += 2 + width;
                continue;
            }
            result.extend([units[index], escaped]);
            index += 2;
        } else {
            result.push(units[index]);
            index += 1;
        }
    }
    String::from_utf16_lossy(&result)
}

fn quote_extended(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '\\' => result.push_str("\\\\"),
            '\r' => result.push_str("\\r"),
            '\n' => result.push_str("\\n"),
            '\t' => result.push_str("\\t"),
            '\0' => result.push_str("\\0"),
            character => result.push(character),
        }
    }
    result
}

struct SearchTarget {
    editor: HWND,
    start: usize,
    end: isize,
    virtual_start: usize,
    virtual_end: usize,
    flags: usize,
    status: usize,
}

impl SearchTarget {
    fn save(editor: HWND) -> Self {
        Self {
            editor,
            start: send(editor, SCI_GETTARGETSTART, 0, 0) as usize,
            end: send(editor, SCI_GETTARGETEND, 0, 0),
            virtual_start: send(editor, SCI_GETTARGETSTARTVIRTUALSPACE, 0, 0) as usize,
            virtual_end: send(editor, SCI_GETTARGETENDVIRTUALSPACE, 0, 0) as usize,
            flags: send(editor, SCI_GETSEARCHFLAGS, 0, 0) as usize,
            status: send(editor, SCI_GETSTATUS, 0, 0) as usize,
        }
    }
}

impl Drop for SearchTarget {
    fn drop(&mut self) {
        send(self.editor, SCI_SETTARGETRANGE, self.start, self.end);
        send(
            self.editor,
            SCI_SETTARGETSTARTVIRTUALSPACE,
            self.virtual_start,
            0,
        );
        send(
            self.editor,
            SCI_SETTARGETENDVIRTUALSPACE,
            self.virtual_end,
            0,
        );
        send(self.editor, SCI_SETSEARCHFLAGS, self.flags, 0);
        send(self.editor, SCI_SETSTATUS, self.status, 0);
    }
}

fn check_writable(editor: HWND) -> io::Result<()> {
    if send(editor, SCI_GETREADONLY, 0, 0) == 0 {
        Ok(())
    } else {
        Err(io::Error::other("This document is read-only."))
    }
}

fn selection(editor: HWND) -> Range<usize> {
    send(editor, SCI_GETSELECTIONSTART, 0, 0) as usize
        ..send(editor, SCI_GETSELECTIONEND, 0, 0) as usize
}

fn word_or_selection(editor: HWND) -> Range<usize> {
    let selected = selection(editor);
    if !selected.is_empty() {
        return selected;
    }
    let caret = selected.start;
    send(editor, SCI_WORDSTARTPOSITION, caret, 1).max(0) as usize
        ..send(editor, SCI_WORDENDPOSITION, caret, 1).max(0) as usize
}

fn searching_config<T>(
    read: impl FnOnce(&crate::shortcuts_xml::Element<'_>) -> io::Result<Option<T>>,
) -> io::Result<Option<T>> {
    match crate::identity::profile_dir() {
        Some(profile) => crate::shortcuts_xml::read_profile(&profile, "config.xml", |root| {
            if let Some(config) = root.children("GUIConfigs").next() {
                for node in config.children("GUIConfig") {
                    if node.attribute("name")?.as_deref() == Some("Searching") {
                        return read(node);
                    }
                }
            }
            Ok(None)
        }),
        None => Ok(None),
    }
}

struct FindBehavior {
    fill_selection: bool,
    fill_word: bool,
    fill_limit: usize,
    selection_threshold: usize,
    regex_backward: bool,
}

impl Default for FindBehavior {
    fn default() -> Self {
        Self {
            fill_selection: true,
            fill_word: true,
            fill_limit: 1024,
            selection_threshold: 1024,
            regex_backward: false,
        }
    }
}

impl FindBehavior {
    fn load() -> io::Result<Self> {
        let Some(profile) = crate::identity::profile_dir() else {
            return Ok(Self::default());
        };
        crate::shortcuts_xml::read_profile(&profile, "config.xml", |root| {
            let mut settings = Self::default();
            if let Some(history) = root.children("FindHistory").next() {
                settings.regex_backward =
                    history.attribute("regexBackward4PowerUser")?.as_deref() == Some("yes");
            }
            if let Some(config) = root.children("GUIConfigs").next() {
                for node in config.children("GUIConfig") {
                    if node.attribute("name")?.as_deref() != Some("Searching") {
                        continue;
                    }
                    if let Some(value) = node.attribute("stopFillingFindField")? {
                        settings.fill_selection = value == "no";
                        settings.fill_word = settings.fill_selection;
                    }
                    if let Some(value) = node.attribute("fillFindFieldWithSelected")? {
                        settings.fill_selection = value == "yes";
                    }
                    if let Some(value) = node.attribute("fillFindFieldSelectCaret")? {
                        settings.fill_word = value == "yes";
                    }
                    if let Some(limit) = node
                        .number::<usize>("fillFindWhatThreshold")?
                        .filter(|n| (1..=16_383).contains(n))
                    {
                        settings.fill_limit = limit;
                    }
                    if let Some(threshold) = node
                        .number::<usize>("inSelectionAutocheckThreshold")?
                        .filter(|&n| n <= 1024)
                    {
                        settings.selection_threshold = threshold;
                    }
                    break;
                }
            }
            crate::preferences::extra::with_current(|extra| {
                settings.fill_selection = extra.search_fill_selection;
                settings.fill_word = extra.search_fill_word;
                settings.fill_limit = usize::from(extra.search_fill_limit);
                settings.selection_threshold = usize::from(extra.selection_threshold);
            });
            Ok(settings)
        })
    }
}

fn scope_selection_characters(editor: HWND) -> usize {
    if send(editor, SCI_GETSELECTIONS, 0, 0) != 1
        || matches!(
            send(editor, SCI_GETSELECTIONMODE, 0, 0),
            SC_SEL_RECTANGLE | SC_SEL_THIN
        )
    {
        return 0;
    }
    let range = selection(editor);
    send(editor, SCI_COUNTCHARACTERS, range.start, range.end as isize).max(0) as usize
}

fn length(editor: HWND) -> usize {
    send(editor, SCI_GETLENGTH, 0, 0) as usize
}

fn position_after(editor: HWND, position: usize) -> usize {
    let next = send(editor, SCI_POSITIONAFTER, position, 0) as usize;
    if send(editor, SCI_GETCHARAT, position, 0) == isize::from(b'\r')
        && send(editor, SCI_GETCHARAT, next, 0) == isize::from(b'\n')
    {
        send(editor, SCI_POSITIONAFTER, next, 0) as usize
    } else {
        next
    }
}

fn select(editor: HWND, range: Range<usize>, backward: bool) {
    let (anchor, caret) = if backward {
        (range.end, range.start)
    } else {
        (range.start, range.end)
    };
    send(editor, SCI_SETSEL, anchor, caret as isize);
    send(editor, SCI_SCROLLCARET, 0, 0);
}

fn send(editor: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    // Scintilla consumes pointer parameters synchronously on this GUI thread.
    unsafe { SendMessageW(editor, message, wparam, lparam) }
}

// The standard dialog template ends in three WORDs for menu, class and title.
#[repr(C, align(4))]
struct DialogTemplate {
    header: DLGTEMPLATE,
    menu: u16,
    class: u16,
    title: u16,
}

fn create_dialog(owner: HWND) -> io::Result<HWND> {
    let instance = unsafe { GetWindowLongPtrW(owner, GWLP_HINSTANCE) } as HINSTANCE;
    let template = crate::dialog_layout::Template::modeless("Find and Replace", [grid::WIDTH, SEARCH_DIALOG_HEIGHT], false).finish();
    let dialog = unsafe {
        CreateDialogIndirectParamW(instance, template.as_ptr().cast(), owner, Some(dialog_proc), 0)
    };
    if dialog.is_null() {
        return Err(io::Error::last_os_error());
    }
    disable_transitions(dialog);
    if let Err(error) = create_controls(dialog, instance) {
        unsafe { DestroyWindow(dialog) };
        return Err(error);
    }
    if let Err(error) = insert_pages(dialog).and_then(|()| attach_history_keys(dialog)) {
        unsafe { DestroyWindow(dialog) };
        return Err(error);
    }
    unsafe {
        CheckDlgButton(dialog, WRAP.into(), BST_CHECKED);
        CheckDlgButton(dialog, NORMAL.into(), BST_CHECKED);
    }
    update_mode_controls(dialog);
    set_page(dialog, Page::Find);
    crate::dark_mode::style_dialog(dialog);
    Ok(dialog)
}

struct HistoryKeys {
    command: u16,
    draft: RefCell<Option<Vec<u16>>>,
}

fn attach_history_keys(dialog: HWND) -> io::Result<()> {
    for (id, command) in [
        (FIND_FIELD, DELETE_FIND_HISTORY),
        (REPLACE_FIELD, DELETE_REPLACE_HISTORY),
    ] {
        let edit = combo_edit(control(dialog, id))?;
        // Each edit owns its draft until the subclass receives WM_NCDESTROY.
        let state = Box::into_raw(Box::new(HistoryKeys {
            command,
            draft: RefCell::new(None),
        }));
        if unsafe {
            SetWindowSubclass(
                edit,
                Some(history_key_proc),
                HISTORY_SUBCLASS,
                state as usize,
            )
        } == 0
        {
            unsafe { drop(Box::from_raw(state)) };
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

unsafe extern "system" fn history_key_proc(
    edit: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    data: usize,
) -> isize {
    let state = data as *mut HistoryKeys;
    if message == WM_NCDESTROY {
        unsafe {
            RemoveWindowSubclass(edit, Some(history_key_proc), subclass);
            drop(Box::from_raw(state));
        }
        return unsafe { DefSubclassProc(edit, message, wparam, lparam) };
    }
    if message == WM_CHAR && wparam == CONTROL_BACKSPACE_CHAR {
        erase_edit_word(edit);
        return 0;
    }
    if message == REOPEN_HISTORY {
        let combo = unsafe { GetParent(edit) };
        if unsafe { GetFocus() } == edit && send(combo, CB_GETCURSEL, 0, 0) >= 0 {
            send(combo, CB_SHOWDROPDOWN, 1, 0);
        }
        return 0;
    }
    let key = wparam as u16;
    if message == WM_KEYDOWN && matches!(key, VK_DELETE | VK_DOWN | VK_UP) {
        let state = unsafe { &*state };
        let combo = unsafe { GetParent(edit) };
        let selection = send(combo, CB_GETCURSEL, 0, 0);
        match key {
            VK_DELETE if selection >= 0 && send(combo, CB_GETDROPPEDSTATE, 0, 0) != 0 => {
                let dialog = unsafe { GetParent(combo) };
                let owner = unsafe { GetWindow(dialog, GW_OWNER) };
                if !owner.is_null() {
                    let count = send(combo, CB_GETCOUNT, 0, 0);
                    send(owner, WM_COMMAND, usize::from(state.command), 0);
                    let remaining = send(combo, CB_GETCOUNT, 0, 0);
                    if remaining > 0 && remaining < count {
                        // Reopen after the native key dispatch and the host refresh.
                        unsafe { PostMessageW(edit, REOPEN_HISTORY, 0, 0) };
                    }
                    return 0;
                }
            }
            VK_DOWN if selection < 0 => {
                let draft = bounded_edit_text(edit);
                *state.draft.borrow_mut() = draft;
            }
            VK_UP if selection < 0 => {
                send(combo, CB_SETEDITSEL, 0, 0xffff_0000u32 as isize);
                return 0;
            }
            VK_UP if selection == 0 => {
                if let Some(draft) = state.draft.take() {
                    send(combo, CB_SETCURSEL, usize::MAX, 0);
                    unsafe { SetWindowTextW(combo, draft.as_ptr()) };
                    send(combo, CB_SETEDITSEL, 0, 0xffff_0000u32 as isize);
                    return 0;
                }
            }
            _ => {}
        }
    }
    unsafe { DefSubclassProc(edit, message, wparam, lparam) }
}

fn combo_edit(combo: HWND) -> io::Result<HWND> {
    let mut info = COMBOBOXINFO {
        cbSize: std::mem::size_of::<COMBOBOXINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetComboBoxInfo(combo, &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if info.hwndItem.is_null() {
        return Err(io::Error::other(
            "Could not find the editable search field.",
        ));
    }
    Ok(info.hwndItem)
}

pub(crate) fn attach_edit_word_erase(combo: HWND) -> io::Result<()> {
    let edit = combo_edit(combo)?;
    if unsafe { SetWindowSubclass(edit, Some(edit_word_proc), HISTORY_SUBCLASS, 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

unsafe extern "system" fn edit_word_proc(
    edit: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    _: usize,
) -> isize {
    if message == WM_CHAR && wparam == CONTROL_BACKSPACE_CHAR {
        erase_edit_word(edit);
        return 0;
    }
    if message == WM_NCDESTROY {
        unsafe { RemoveWindowSubclass(edit, Some(edit_word_proc), subclass) };
    }
    unsafe { DefSubclassProc(edit, message, wparam, lparam) }
}

fn erase_edit_word(edit: HWND) {
    let mut cursor = 0u32;
    send(edit, EM_GETSEL, (&raw mut cursor) as usize, 0);
    let cursor = cursor as usize;
    if cursor == 0 {
        return;
    }
    let Some(text) = bounded_edit_text(edit) else {
        return;
    };
    if cursor >= text.len()
        || (0xd800..=0xdbff).contains(&text[cursor - 1])
            && (0xdc00..=0xdfff).contains(&text[cursor])
    {
        return;
    }
    let separator = |unit: u16| matches!(unit, 0x20 | 0x09);
    let mut start = cursor;
    while start > 0 && separator(text[start - 1]) {
        start -= 1;
    }
    while start > 0 && !separator(text[start - 1]) {
        start -= 1;
    }
    if start < cursor {
        send(edit, EM_SETSEL, start, cursor as isize);
        send(edit, EM_REPLACESEL, 1, w!("") as isize);
    }
}

fn bounded_edit_text(edit: HWND) -> Option<Vec<u16>> {
    let units = unsafe { GetWindowTextLengthW(edit) };
    if !(1..=MAX_SEARCH_EDIT_UNITS).contains(&units) {
        return None;
    }
    let mut draft = vec![0; units as usize + 1];
    let copied = unsafe { GetWindowTextW(edit, draft.as_mut_ptr(), units + 1) };
    (copied == units).then_some(draft)
}

fn insert_pages(dialog: HWND) -> io::Result<()> {
    let tabs = control(dialog, SEARCH_TABS);
    for (index, title) in [w!("Find"), w!("Replace"), w!("Find in Files"), w!("Mark")]
        .into_iter()
        .enumerate()
    {
        let item = TCITEMW {
            mask: TCIF_TEXT,
            pszText: crate::ui_text::tr_w(title).cast_mut(),
            ..Default::default()
        };
        if send(tabs, TCM_INSERTITEMW, index, &raw const item as isize) < 0 {
            return Err(io::Error::other("Could not create the search tabs."));
        }
    }
    Ok(())
}

fn control(dialog: HWND, id: u16) -> HWND {
    unsafe { GetDlgItem(dialog, i32::from(id)) }
}

fn page(dialog: HWND) -> Page {
    match send(control(dialog, SEARCH_TABS), TCM_GETCURSEL, 0, 0) {
        1 => Page::Replace,
        3 => Page::Mark,
        _ => Page::Find,
    }
}

fn set_page(dialog: HWND, page: Page) {
    let tab = match page {
        Page::Find => 0,
        Page::Replace => 1,
        Page::Mark => 3,
    };
    send(control(dialog, SEARCH_TABS), TCM_SETCURSEL, tab, 0);
    update_page(dialog, page);
}

fn update_page(dialog: HWND, page: Page) {
    update_page_controls(dialog, page);
    let default = if page == Page::Mark {
        usize::from(MARK_ALL)
    } else {
        IDOK as usize
    };
    send(dialog, DM_SETDEFID, default, 0);
    set_text(dialog, FEEDBACK, "");
}

fn update_page_controls(dialog: HWND, page: Page) {
    let expanded = !compact_dialog(dialog);
    for (ids, visible) in [
        (
            &[REPLACE_LABEL, REPLACE_FIELD, REPLACE_ONE][..],
            page == Page::Replace,
        ),
        (
            &[REPLACE_AND_STOP, REPLACE_ALL, REPLACE_ALL_OPEN][..],
            expanded && page == Page::Replace,
        ),
        (&[COUNT][..], page == Page::Find),
        (
            &[FIND_ALL_CURRENT, FIND_ALL_OPEN][..],
            expanded && page == Page::Find,
        ),
        (&[MARK_ALL, CLEAR_MARKS][..], page == Page::Mark),
        (
            &[BOOKMARK_LINE, PURGE_MARKS, COPY_MARKS_BUTTON][..],
            expanded && page == Page::Mark,
        ),
        (&[LIVE_HIGHLIGHT][..], expanded && page != Page::Mark),
        (
            &[
                MATCH_CASE,
                WHOLE_WORD,
                WRAP,
                BACKWARD,
                NORMAL,
                EXTENDED,
                REGEX,
                IN_SELECTION,
                DOT_MATCHES_NEWLINE,
                IDCANCEL as u16,
            ][..],
            expanded,
        ),
        (&[IDOK as u16, FIND_PREVIOUS][..], page != Page::Mark),
    ] {
        for &id in ids {
            unsafe { ShowWindow(control(dialog, id), if visible { SW_SHOW } else { SW_HIDE }) };
        }
    }
}

fn compact_dialog(dialog: HWND) -> bool {
    unsafe { GetWindowLongPtrW(dialog, GWLP_USERDATA) != 0 }
}

fn set_compact_dialog(dialog: HWND, compact: bool) {
    unsafe {
        SetWindowLongPtrW(dialog, GWLP_USERDATA, i32::from(compact) as _);
        SetWindowTextW(
            control(dialog, TOGGLE_COMPACT),
            if compact { w!("˅") } else { w!("˄") },
        );
    }
    update_page_controls(dialog, page(dialog));
    update_mode_controls(dialog);
    let [mut count, mut feedback, mut replace] = [COUNT_RECT, FEEDBACK_RECT, REPLACE_ONE_RECT];
    if compact {
        count[1] = REPLACE_ONE_RECT[1];
        feedback[1] = SEARCH_COMPACT_FEEDBACK_TOP;
        replace[2] = COUNT_RECT[2];
    }
    for (id, [x, y, width, height]) in
        [(COUNT, count), (FEEDBACK, feedback), (REPLACE_ONE, replace)]
    {
        let top = y + SEARCH_PAGE_TOP;
        let mut rect = RECT {
            left: x,
            top,
            right: x + width,
            bottom: top + height,
        };
        if unsafe { MapDialogRect(dialog, &mut rect) } != 0 {
            unsafe {
                SetWindowPos(
                    control(dialog, id),
                    null_mut(),
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                )
            };
        }
    }
    let mut desired = RECT {
        bottom: if compact {
            SEARCH_COMPACT_HEIGHT
        } else {
            i32::from(SEARCH_DIALOG_HEIGHT)
        },
        ..Default::default()
    };
    let mut window = RECT::default();
    let mut client = RECT::default();
    unsafe {
        if MapDialogRect(dialog, &mut desired) != 0
            && GetWindowRect(dialog, &mut window) != 0
            && GetClientRect(dialog, &mut client) != 0
        {
            let width = window.right - window.left;
            let frame_height = window.bottom - window.top - client.bottom;
            SetWindowPos(
                dialog,
                null_mut(),
                0,
                0,
                width,
                desired.bottom + frame_height,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOZORDER,
            );
        }
    }
}

thread_local! {
    /// Where the next search dialog to be shown goes, when it takes over from the other.
    static HANDED_OVER_ORIGIN: std::cell::Cell<Option<[i32; 2]>> = const { std::cell::Cell::new(None) };
}

/// Makes the next search dialog to be shown open at `origin`, the place of the one it
/// replaces. `None` forgets a place that was not used.
pub(crate) fn hand_over_origin(origin: Option<[i32; 2]>) {
    HANDED_OVER_ORIGIN.with(|cell| cell.set(origin));
}

/// Called just before a search dialog is shown: moves it while it is still hidden.
pub(crate) fn place_handed_over(dialog: HWND) {
    if let Some(origin) = HANDED_OVER_ORIGIN.with(std::cell::Cell::take) {
        restore_dialog_origin(dialog, origin);
    }
}

/// The two search dialogs act as one window, so neither fades in or out when they swap.
pub(crate) fn disable_transitions(dialog: HWND) {
    let disabled: i32 = 1;
    unsafe {
        windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
            dialog,
            windows_sys::Win32::Graphics::Dwm::DWMWA_TRANSITIONS_FORCEDISABLED as u32,
            (&raw const disabled).cast(),
            size_of::<i32>() as u32,
        );
    }
}

/// Moves a dialog to `left` and `top`, or to the middle of the nearest work area when it
/// would be out of reach there.
pub(crate) fn restore_dialog_origin(dialog: HWND, [left, top]: [i32; 2]) {
    let mut current = RECT::default();
    if unsafe { GetWindowRect(dialog, &mut current) } == 0 {
        return;
    }
    let width = current.right - current.left;
    let height = current.bottom - current.top;
    let requested = RECT {
        left,
        top,
        right: left.saturating_add(width),
        bottom: top.saturating_add(height),
    };
    let mut monitor = unsafe { MonitorFromRect(&requested, MONITOR_DEFAULTTONULL) };
    let intersects = !monitor.is_null();
    if !intersects {
        monitor = unsafe { MonitorFromRect(&requested, MONITOR_DEFAULTTONEAREST) };
    }
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
        return;
    }
    let work = info.rcWork;
    let margin = unsafe {
        GetSystemMetrics(SM_CYBORDER)
            + GetSystemMetrics(SM_CYSIZEFRAME)
            + GetSystemMetrics(SM_CYCAPTION)
    };
    let reachable = intersects
        && top >= work.top
        && top.saturating_add(margin) <= work.bottom
        && requested.right.saturating_sub(2 * margin) > work.left
        && left.saturating_add(2 * margin) < work.right;
    let (x, y) = if reachable {
        (left, top)
    } else {
        (
            work.left + ((work.right - work.left - width).max(0) / 2),
            work.top + ((work.bottom - work.top - height).max(0) / 2),
        )
    };
    unsafe {
        SetWindowPos(
            dialog,
            null_mut(),
            x,
            y,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOSIZE,
        )
    };
}

fn save_dialog_origin(dialog: HWND) {
    let mut bounds = RECT::default();
    if unsafe { IsWindowVisible(dialog) != 0 && GetWindowRect(dialog, &mut bounds) != 0 } {
        let _ = search_history::History::set_origin([bounds.left, bounds.top]);
    }
}

fn create_controls(dialog: HWND, instance: HINSTANCE) -> io::Result<()> {
    let label = w!("STATIC");
    let combo = w!("COMBOBOX");
    let button = w!("BUTTON");
    let input = WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWN as u32 | CBS_AUTOHSCROLL as u32;
    let push = WS_TABSTOP | BS_PUSHBUTTON as u32;
    let check = WS_TABSTOP | BS_AUTOCHECKBOX as u32;
    let radio = WS_TABSTOP | BS_AUTORADIOBUTTON as u32;
    // Pages share one set of rows; controls of other pages are hidden, so
    // several of them occupy the same slot of the action column.
    let [action, action_width] = ACTION;
    let [field, field_width] = FIELD;
    let [first, second, third] = OPTIONS;
    let compact_toggle = i32::from(grid::WIDTH) - 8 - 14;
    let mut controls = [
        (SEARCH_TABS, WC_TABCONTROLW, w!(""), WS_TABSTOP | WS_GROUP, [8, 6, compact_toggle - 4 - 8, 16]),
        (TOGGLE_COMPACT, button, w!("˄"), push, [compact_toggle, 7, 14, 14]),
        (0, label, w!("Find what:"), 0, [LABEL[0], 2, LABEL[1], 10]),
        (FIND_FIELD, combo, w!(""), input, [field, 0, field_width, 90]),
        (REPLACE_LABEL, label, w!("Replace with:"), 0, [LABEL[0], 20, LABEL[1], 10]),
        (REPLACE_FIELD, combo, w!(""), input, [field, 18, field_width, 90]),
        (MATCH_CASE, button, w!("Match &case"), check, [first, 38, OPTION_WIDTH, 12]),
        (WHOLE_WORD, button, w!("&Whole word"), check, [second, 38, OPTION_WIDE, 12]),
        (WRAP, button, w!("Wra&p around"), check, [first, 52, OPTION_WIDTH, 12]),
        (BACKWARD, button, w!("&Backward direction"), check, [second, 52, OPTION_WIDE, 12]),
        (NORMAL, button, w!("N&ormal"), radio | WS_GROUP, [first, 68, OPTION_WIDTH, 12]),
        (EXTENDED, button, w!("E&xtended"), radio, [second, 68, OPTION_WIDTH, 12]),
        (REGEX, button, w!("Regular &expression"), radio, [third, 68, OPTION_WIDTH, 12]),
        (IN_SELECTION, button, w!("&In selection"), check | WS_GROUP, [first, 82, OPTION_WIDTH, 12]),
        (DOT_MATCHES_NEWLINE, button, w!(". matches new&line"), check, [second, 82, OPTION_WIDE, 12]),
        (BOOKMARK_LINE, button, w!("Bookmar&k line"), check, [first, 98, OPTION_WIDTH, 12]),
        (PURGE_MARKS, button, w!("&Purge for each search"), check, [second, 98, OPTION_WIDE, 12]),
        (FEEDBACK, label, w!(""), 0, FEEDBACK_RECT),
        (LIVE_HIGHLIGHT, button, w!("&Highlight matches"), check, [first, 98, grid::LEFT_WIDTH, 12]),
        (IDOK as u16, button, w!("Find &Next"), WS_TABSTOP | BS_DEFPUSHBUTTON as u32, [action, 0, action_width, 14]),
        (FIND_PREVIOUS, button, w!("Find Pre&vious"), push, [action, 18, action_width, 14]),
        (REPLACE_ONE, button, w!("&Replace"), push, REPLACE_ONE_RECT),
        (REPLACE_AND_STOP, button, w!("Stop"), check, [action + action_width - 34, 37, 34, 12]),
        (REPLACE_ALL, button, w!("Replace &All"), push, [action, 54, action_width, 14]),
        (REPLACE_ALL_OPEN, button, w!("Replace All in Open &Documents"), push, [action, 72, action_width, 14]),
        (COUNT, button, w!("Coun&t"), push, COUNT_RECT),
        (FIND_ALL_CURRENT, button, w!("Find All in Current &Document"), push, [action, 54, action_width, 14]),
        (FIND_ALL_OPEN, button, w!("Find All in &Open Documents"), push, [action, 72, action_width, 14]),
        (MARK_ALL, button, w!("&Mark All"), push, [action, 0, action_width, 14]),
        (CLEAR_MARKS, button, w!("Clear &All Marks"), push, [action, 18, action_width, 14]),
        (COPY_MARKS_BUTTON, button, w!("Copy Marked Te&xt"), push, [action, 36, action_width, 14]),
        (IDCANCEL as u16, button, w!("Close"), push, [action, CLOSE_TOP, action_width, 14]),
    ];
    for (_, _, _, _, rect) in &mut controls[2..] {
        rect[1] += SEARCH_PAGE_TOP;
    }
    add_controls(dialog, instance, &controls)
}

type DialogControl = (u16, PCWSTR, PCWSTR, u32, [i32; 4]);

fn add_controls(dialog: HWND, instance: HINSTANCE, controls: &[DialogControl]) -> io::Result<()> {
    crate::dialog_layout::add_controls(dialog, instance, controls)
}

unsafe extern "system" fn dialog_proc(
    dialog: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    let command = wparam as u16;
    if message == WM_ACTIVATE && matches!(command as u32, WA_ACTIVE | WA_CLICKACTIVE) {
        unsafe {
            PostMessageW(
                GetWindow(dialog, GW_OWNER),
                WM_COMMAND,
                REFRESH_SELECTION_SCOPE.into(),
                0,
            )
        };
    }
    if message == WM_NCDESTROY {
        unsafe { RemovePropW(dialog, REGEX_BACKWARD_PROP) };
    }
    if message == WM_EXITSIZEMOVE {
        save_dialog_origin(dialog);
        return 0;
    }
    if message == WM_CLOSE || message == WM_COMMAND && command == IDCANCEL as u16 {
        hide_dialog(dialog);
        return 1;
    }
    if message == WM_TIMER && wparam == PREVIEW_TIMER {
        unsafe { KillTimer(dialog, PREVIEW_TIMER) };
        post_preview(dialog);
        return 1;
    }
    if message == WM_NOTIFY
        && let Some(notification) = unsafe { (lparam as *const NMHDR).as_ref() }
        && notification.idFrom == usize::from(SEARCH_TABS)
        && notification.code == TCN_SELCHANGE
    {
        if send(control(dialog, SEARCH_TABS), TCM_GETCURSEL, 0, 0) == FILES_TAB as isize {
            unsafe {
                PostMessageW(GetWindow(dialog, GW_OWNER), WM_COMMAND, SWITCH_TO_FILES.into(), 0)
            };
            return 1;
        }
        update_page(dialog, page(dialog));
        update_preview_later(dialog, true);
        return 1;
    }
    if message == WM_COMMAND {
        let action = match i32::from(command) {
            IDOK if page(dialog) == Page::Mark => MARK_ALL,
            IDOK if unsafe { GetKeyState(i32::from(VK_SHIFT)) } < 0 => FIND_OPPOSITE_DIRECTION,
            IDOK => FIND_DIRECTION,
            _ if command == COPY_MARKS_BUTTON => COPY_MARKED_TEXT,
            _ => command,
        };
        match action {
            TOGGLE_COMPACT => {
                let compact = !compact_dialog(dialog);
                match search_history::History::set_compact(compact) {
                    Ok(()) => set_compact_dialog(dialog, compact),
                    Err(error) => set_text(dialog, FEEDBACK, &crate::ui_text::tr(&error.to_string())),
                }
                return 1;
            }
            FIND_NEXT
            | FIND_PREVIOUS
            | FIND_DIRECTION
            | FIND_OPPOSITE_DIRECTION
            | REPLACE_ONE
            | REPLACE_ALL
            | REPLACE_ALL_OPEN
            | REPLACE_AND_STOP
            | COUNT
            | FIND_ALL_CURRENT
            | FIND_ALL_OPEN
            | MARK_ALL
            | CLEAR_MARKS
            | COPY_MARKED_TEXT => {
                unsafe { PostMessageW(GetWindow(dialog, GW_OWNER), WM_COMMAND, action.into(), 0) };
                return 1;
            }
            NORMAL | EXTENDED | REGEX => {
                update_mode_controls(dialog);
                update_preview_later(dialog, false);
            }
            FIND_FIELD | MATCH_CASE | WHOLE_WORD | DOT_MATCHES_NEWLINE => {
                update_preview_later(dialog, false);
            }
            LIVE_HIGHLIGHT => update_preview_later(dialog, true),
            _ => {}
        }
    }
    0
}

fn preview_enabled(dialog: HWND) -> bool {
    page(dialog) != Page::Mark && checked(dialog, LIVE_HIGHLIGHT)
}

fn update_preview_later(dialog: HWND, clear_if_disabled: bool) {
    if preview_enabled(dialog) {
        unsafe { SetTimer(dialog, PREVIEW_TIMER, PREVIEW_DELAY_MS, None) };
    } else if clear_if_disabled {
        unsafe { KillTimer(dialog, PREVIEW_TIMER) };
        post_preview(dialog);
    }
}

/// Closing: the dialog only hides, and keeps its place for the next time.
fn hide_dialog(dialog: HWND) {
    save_dialog_origin(dialog);
    unsafe {
        KillTimer(dialog, PREVIEW_TIMER);
        ShowWindow(dialog, SW_HIDE);
    }
    post_preview(dialog);
}

fn post_preview(dialog: HWND) {
    unsafe {
        PostMessageW(
            GetWindow(dialog, GW_OWNER),
            WM_COMMAND,
            usize::from(PREVIEW_REFRESH),
            0,
        )
    };
}

fn update_mode_controls(dialog: HWND) {
    let expanded = !compact_dialog(dialog);
    let regex = checked(dialog, REGEX);
    let can_search_backward = !regex || !unsafe { GetPropW(dialog, REGEX_BACKWARD_PROP) }.is_null();
    if regex {
        set_checked(dialog, WHOLE_WORD, false);
    }
    if !can_search_backward {
        set_checked(dialog, BACKWARD, false);
    }
    for (id, enabled) in [
        (MATCH_CASE, expanded),
        (WHOLE_WORD, expanded && !regex),
        (BACKWARD, expanded && can_search_backward),
        (FIND_PREVIOUS, can_search_backward),
        (NORMAL, expanded),
        (EXTENDED, expanded),
        (REGEX, expanded),
        (DOT_MATCHES_NEWLINE, expanded && regex),
    ] {
        unsafe { EnableWindow(control(dialog, id), i32::from(enabled)) };
    }
}

fn checked(dialog: HWND, id: u16) -> bool {
    unsafe { IsDlgButtonChecked(dialog, id.into()) == BST_CHECKED }
}

fn set_checked(dialog: HWND, id: u16, enabled: bool) {
    unsafe {
        CheckDlgButton(
            dialog,
            id.into(),
            if enabled { BST_CHECKED } else { BST_UNCHECKED },
        )
    };
}

fn apply_search_preferences(dialog: HWND, preferences: search_history::Preferences) {
    for (id, enabled) in [
        (NORMAL, preferences.mode == 0),
        (EXTENDED, preferences.mode == 1),
        (REGEX, preferences.mode == 2),
        (MATCH_CASE, preferences.flags & MACRO_MATCH_CASE != 0),
        (WHOLE_WORD, preferences.flags & MACRO_WHOLE_WORD != 0),
        (WRAP, preferences.flags & MACRO_WRAP != 0),
        (BACKWARD, preferences.flags & MACRO_FORWARD == 0),
        (
            DOT_MATCHES_NEWLINE,
            preferences.flags & MACRO_DOT_NEWLINE != 0,
        ),
        (BOOKMARK_LINE, preferences.flags & MACRO_BOOKMARK != 0),
        (PURGE_MARKS, preferences.flags & MACRO_PURGE != 0),
        (LIVE_HIGHLIGHT, preferences.live_highlight),
        (
            REPLACE_AND_STOP,
            preferences.replace_stop.unwrap_or_default(),
        ),
    ] {
        unsafe {
            CheckDlgButton(
                dialog,
                id.into(),
                if enabled { BST_CHECKED } else { BST_UNCHECKED },
            )
        };
    }
    update_mode_controls(dialog);
}

fn set_history(dialog: HWND, id: u16, entries: &[String], text: &str) {
    let field = control(dialog, id);
    send(field, CB_RESETCONTENT, 0, 0);
    for entry in entries {
        let entry = wide(entry);
        send(field, CB_ADDSTRING, 0, entry.as_ptr() as isize);
    }
    set_text(dialog, id, text);
}

fn field(dialog: HWND, id: u16) -> io::Result<String> {
    let input = unsafe { GetDlgItem(dialog, id.into()) };
    let length = unsafe { GetWindowTextLengthW(input) };
    let mut text = vec![0; length as usize + 1];
    let written = unsafe { GetWindowTextW(input, text.as_mut_ptr(), length + 1) };
    String::from_utf16(&text[..written as usize]).map_err(io::Error::other)
}

fn set_text(dialog: HWND, id: u16, text: &str) {
    let text = wide(text);
    unsafe { SetDlgItemTextW(dialog, id.into(), text.as_ptr()) };
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
