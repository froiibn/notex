use std::cell::RefCell;
use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::io::{self, Read};
use std::mem;
use std::ops::Range;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
};
use windows_sys::Win32::UI::Controls::{
    BST_CHECKED, BST_UNCHECKED, CheckDlgButton, EM_SETSEL, IsDlgButtonChecked, NMHDR, TCIF_TEXT,
    TCITEMW, TCM_GETCURSEL, TCM_INSERTITEMW, TCM_SETCURSEL, TCM_SETITEMW, TCN_SELCHANGE,
    TOOLTIPS_CLASSW, TTF_IDISHWND, TTF_SUBCLASS, TTM_ADDTOOLW, TTTOOLINFOW, WC_TABCONTROLW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, IsWindowEnabled, SetFocus};
use windows_sys::Win32::UI::Shell::PathMatchSpecW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

use crate::document::{self, Encoding};
use crate::editor::Editor;
use crate::literal_search;
use crate::search::result_file_fold::{FileView, VisibleRow};
use crate::search::result_file_fold_render as file_render;
use crate::search::result_file_fold_selection::{Anchors, logical_selection};
use crate::search::result_groups::{self, Groups, Size, Snapshot as GroupSnapshot};
use crate::search::result_groups_ui;
use crate::search::result_line_rows::Rows;
use crate::search::result_listbox;
use crate::search::result_mark_ui;
use crate::search::result_match_marks::{self, Preview};
use crate::search::result_removal::Removal;
use crate::search::result_selection::{self, Selection};
use crate::search::results_panel::{Kind as ResultKind, Panel};
use crate::search::{
    MACRO_DOT_NEWLINE, MACRO_FILE_HIDDEN, MACRO_FILE_RECURSIVE, MACRO_MATCH_CASE,
    MACRO_PROJECT_PANELS, MACRO_WHOLE_WORD, MacroCommand, MacroFileOptions, MacroOptions,
    MacroSearch,
};
use crate::session::FileStamp;
use crate::ui_text::{tr, tr_w};
use crate::unicode_search;
use crate::word_boundary;

#[path = "file_result_refinement.rs"]
mod refinement;
#[path = "file_search_snapshot.rs"]
mod snapshot;
use snapshot::{OpenPaths, Snapshot};

#[path = "file_search_history.rs"]
mod file_search_history;

pub const FIND_IN_FILES: u16 = 316;
pub const OPEN_FILE_MATCH: u16 = 317;
pub const FIND_IN_PROJECTS: u16 = 324;
pub const REFINE_FILE_RESULTS: u16 = 332;
pub const BACK_FILE_RESULTS: u16 = 333;
pub const USE_ACTIVE_DIRECTORY: u16 = 1661;
pub const PUMP_MESSAGE: u32 = WM_APP + 2;

const TERM: u16 = 600;
const FILTERS: u16 = 601;
const DIRECTORY: u16 = 602;
const RECURSIVE: u16 = 603;
const MATCH_CASE: u16 = 604;
const REGEX: u16 = 605;
pub(crate) const RESULTS: u16 = 606;
pub(crate) const STATUS: u16 = 607;
const STOP: u16 = 608;
const REPLACEMENT: u16 = 610;
const REPLACE: u16 = 611;
const EXTENDED: u16 = 612;
const WHOLE_WORD: u16 = 613;
const DOT_MATCHES_NEWLINE: u16 = 614;
const BROWSE: u16 = 615;
const PROJECT_FIRST: u16 = 616;
const DIRECTORY_LABEL: u16 = 619;
const HIDDEN_DIRECTORIES: u16 = 620;
const FIND_SAVED: u16 = 622;
/// The tabs it shares with the Find dialog: Find, Replace, this one and Mark.
const SEARCH_TABS: u16 = 625;
const FILES_TAB: usize = 2;
/// How far the fields sit below the tabs, in dialog units.
const TABS_HEIGHT: i32 = 18;
/// Sent to the owner when another tab is chosen: the owner takes the dialog's place and
/// text with `hand_over` and opens the Find dialog on that page there.
pub const SWITCH_TO_FIND: u16 = 2925;
pub const SWITCH_TO_REPLACE: u16 = 2926;
pub const SWITCH_TO_MARK: u16 = 2927;
const TIMER: usize = 1;
const MAX_RESULTS: usize = 5_000;
const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_REPLACED_BYTES: usize = 64 * 1024 * 1024;
const MAX_PREVIOUS_RESULTS: usize = 8;
const MAX_PREVIOUS_LABEL_BYTES: usize = 8 * 1024 * 1024;

// Values from the vendored Scintilla.h and BoostRegexSearch.h.
const SCI_GETLINEENDPOSITION: u32 = 2136;
const SCI_LINEFROMPOSITION: u32 = 2166;
const SCI_POSITIONFROMLINE: u32 = 2167;
const SCI_GETTARGETEND: u32 = 2193;
const SCI_REPLACETARGET: u32 = 2194;
const SCI_REPLACETARGETRE: u32 = 2195;
const SCI_SEARCHINTARGET: u32 = 2197;
const SCI_SETSEARCHFLAGS: u32 = 2198;
const SCI_SETUNDOCOLLECTION: u32 = 2012;
const SCI_SETSTATUS: u32 = 2382;
const SCI_GETSTATUS: u32 = 2383;
const SCI_POSITIONAFTER: u32 = 2418;
const SCI_SETTARGETRANGE: u32 = 2686;
const SCFIND_MATCHCASE: usize = 0x4;
const SCFIND_WHOLEWORD: usize = 0x2;
const SCFIND_REGEXP: usize = 0x0020_0000;
const SCFIND_REGEXP_DOTMATCHESNL: usize = 0x1000_0000;
const SCFIND_REGEXP_SKIPCRLFASONE: usize = 0x0800_0000;
const SCFIND_REGEXP_EMPTYMATCH_NOTAFTERMATCH: usize = 0x2000_0000;
const SCFIND_REGEXP_EMPTYMATCH_ALL: usize = 0x4000_0000;
const SCFIND_REGEXP_EMPTYMATCH_ALLOWATSTART: usize = 0x8000_0000;
const SC_STATUS_WARN_REGEX: isize = 1001;

#[derive(Clone)]
pub struct MatchLocation {
    pub path: PathBuf,
    line: usize,
    range: Range<usize>,
    snapshot: Snapshot,
    refined: bool,
    label: String,
    line_number: result_listbox::LineNumber,
    copy_line: String,
    preview: Option<Preview>,
}

impl MatchLocation {
    fn file_render(&self) -> file_render::Match<'_> {
        file_render::Match {
            source: self.path.as_os_str(),
            label: &self.label,
            line_number: self.line_number,
            copy_line: &self.copy_line,
            preview: self.preview,
            range: &self.range,
        }
    }

    pub fn is_refined(&self) -> bool {
        self.refined
    }

    pub fn open_buffer(&self) -> Option<usize> {
        self.snapshot.buffer()
    }

    pub fn current_disk_path(&self) -> Option<PathBuf> {
        let path = if self.refined {
            crate::session_xml::existing_local_file(&self.path)?
        } else {
            self.path.clone()
        };
        let stamp = self.snapshot.disk_stamp()?;
        (FileStamp::read(&path).ok().flatten() == Some(stamp)).then_some(path)
    }

    pub fn read_disk_match(&self, path: &Path) -> Option<(String, Encoding, FileStamp)> {
        read_file(path, false, &ReadProgress::default())
            .ok()
            .flatten()
            .filter(|disk| self.snapshot.matches(disk.stamp, disk.text.as_bytes()))
            .map(|disk| (disk.text, disk.encoding, disk.stamp))
    }

    fn matches_origin(&self, buffer: usize, stamp: Option<FileStamp>) -> bool {
        match self.open_buffer() {
            Some(expected) => expected == buffer,
            None => self.snapshot.disk_stamp() == stamp,
        }
    }

    pub fn verify_in(&self, editor: HWND, buffer: usize, stamp: Option<FileStamp>) -> bool {
        self.matches_origin(buffer, stamp)
            && crate::search::verify_file_range(editor, &self.range, |bytes| {
                self.snapshot.matches_bytes(bytes)
            })
    }

    pub fn select_in(&self, editor: HWND, buffer: usize, stamp: Option<FileStamp>) -> bool {
        self.matches_origin(buffer, stamp)
            && crate::search::select_verified_file_range(editor, self.range.clone(), |bytes| {
                self.snapshot.matches_bytes(bytes)
            })
    }
}

pub struct OpenFile {
    pub id: usize,
    pub text: String,
    pub encoding: Encoding,
}

pub struct Replacement<'a> {
    pub path: &'a Path,
    pub stamp: FileStamp,
    pub approval: &'a document::SaveTarget,
    pub open_id: Option<usize>,
    pub original: &'a str,
    pub updated: &'a str,
    pub encoding: Encoding,
    pub local_only: bool,
    pub saved_only: bool,
}

pub trait ReplaceHost {
    fn project_paths(&self, selected: [bool; 3]) -> io::Result<Vec<PathBuf>>;
    fn open_search_paths(&self) -> Vec<(PathBuf, usize)>;
    fn open_search_source(
        &mut self,
        buffer: usize,
        max_bytes: usize,
    ) -> io::Result<Option<OpenFile>>;
    fn replace_source(&mut self, path: &Path, stamp: FileStamp) -> io::Result<Option<OpenFile>>;
    fn replace_commit(
        &mut self,
        replacement: Replacement<'_>,
        before_open_edit: &mut dyn FnMut(HWND),
    ) -> io::Result<()>;
}

#[derive(Clone, Copy, Default)]
pub struct FindInFiles {
    dialog: HWND,
}

impl FindInFiles {
    pub fn open(&mut self, owner: HWND, initial_directory: Option<&Path>) -> io::Result<()> {
        self.open_with_options(owner, initial_directory, None, None)
    }

    pub fn open_projects(&mut self, owner: HWND, available: [bool; 3]) -> io::Result<()> {
        self.open(owner, None)?;
        self.scope(Some(available));
        Ok(())
    }

    pub fn open_projects_selected(
        &mut self,
        owner: HWND,
        available: [bool; 3],
        selected: usize,
    ) -> io::Result<()> {
        self.open_projects(owner, available)?;
        let state = unsafe { dialog_state(self.dialog).as_ref() }
            .ok_or_else(|| io::Error::other("The file search dialog is unavailable"))?;
        let mut state = state.try_borrow_mut().map_err(io::Error::other)?;
        if !state.busy() {
            let choices = std::array::from_fn(|index| index == selected && available[index]);
            state.history.remember_projects(choices)?;
            update_scope(self.dialog, Some(available), choices);
        }
        Ok(())
    }

    pub fn open_recorded(&mut self, owner: HWND, projects: Option<[bool; 3]>) -> io::Result<()> {
        let state = dialog_state(self.dialog);
        if let Some(state) = unsafe { state.as_ref() }
            && state.try_borrow().map_err(io::Error::other)?.busy()
        {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "A file search is already running",
            ));
        }
        if let Some(available) = projects {
            self.open_projects(owner, available)
        } else {
            self.open(owner, None)
        }
    }

    pub fn run_recorded(
        self,
        search: &MacroSearch,
        host: &mut impl ReplaceHost,
        mut before_open_edit: impl FnMut(HWND),
    ) -> io::Result<bool> {
        let state = unsafe { dialog_state(self.dialog).as_ref() }
            .ok_or_else(|| io::Error::other("The file search dialog is unavailable"))?;
        let scope = request_scope(search, host, true)?;
        {
            let mut state = state.try_borrow_mut().map_err(io::Error::other)?;
            if state.busy() {
                return Err(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    "A file search is already running",
                ));
            }
            if search.command.replaces_files()
                && !confirm_replace(
                    self.dialog,
                    search,
                    &scope,
                    result_groups_ui::find_saved_only(),
                )
            {
                set_text(self.dialog, STATUS, "Replacement skipped");
                return Ok(true);
            }
            state.start_scan(self.dialog, search, scope, false, Some(host))?;
            state.recorded = true;
        }
        let mut completion = None;
        let mut quit = None;
        loop {
            if quit.is_none() {
                quit = pump_recorded_dialog(self.dialog);
            }
            {
                let mut state = state.borrow_mut();
                if quit.is_some() {
                    state.stop(self.dialog, "Stopped");
                }
                if let Some(result) = state.step(self.dialog, host, &mut before_open_edit) {
                    completion = Some(result);
                }
                if state.scan.is_none() && state.stopping.is_none() {
                    state.recorded = false;
                    state.update_refinement_actions(self.dialog);
                    break;
                }
            }
            thread::sleep(Duration::from_millis(12));
        }
        if let Some(code) = quit {
            unsafe { PostQuitMessage(code) };
            return Ok(false);
        }
        completion.transpose().map(|result| result.is_some())
    }

    pub fn open_with_options(
        &mut self,
        owner: HWND,
        initial_directory: Option<&Path>,
        directory: Option<&Path>,
        filters: Option<&OsStr>,
    ) -> io::Result<()> {
        if self.dialog.is_null() {
            self.dialog = create_dialog(owner)?;
            let state = unsafe { dialog_state(self.dialog).as_ref() }
                .ok_or_else(|| io::Error::other("The file search dialog is unavailable"))?
                .try_borrow()
                .map_err(io::Error::other)?;
            let history = &state.history;
            let folder = history.initial_folder(initial_directory)?;
            let filter = history.filters.first().map(String::as_str).unwrap_or("*.*");
            set_path_history(self.dialog, history, folder.as_os_str(), OsStr::new(filter));
            for (id, enabled) in [
                (RECURSIVE, history.recursive),
                (HIDDEN_DIRECTORIES, history.hidden),
            ] {
                unsafe {
                    CheckDlgButton(
                        self.dialog,
                        id.into(),
                        if enabled { BST_CHECKED } else { BST_UNCHECKED },
                    )
                };
            }
        } else if directory.is_none()
            && let Some(initial) = initial_directory.filter(|path| !path.as_os_str().is_empty())
        {
            let state = unsafe { dialog_state(self.dialog).as_ref() }
                .and_then(|state| state.try_borrow().ok());
            if state.is_some_and(|state| crate::preferences::extra::with_current(|s|s.search_fill_directory) && !state.busy()) {
                set_text(self.dialog, DIRECTORY, initial.as_os_str());
            }
        }
        if let Some(directory) = directory {
            set_text(self.dialog, DIRECTORY, directory.as_os_str());
        }
        if let Some(filters) = filters {
            set_text(self.dialog, FILTERS, filters);
        }
        self.scope(None);
        crate::search::place_handed_over(self.dialog);
        unsafe {
            ShowWindow(self.dialog, SW_SHOW);
            SetForegroundWindow(self.dialog);
            let input = item(self.dialog, TERM);
            SetFocus(input);
            SendMessageW(input, EM_SETSEL, 0, -1);
        }
        Ok(())
    }

    fn scope(&self, projects: Option<[bool; 3]>) {
        let state = dialog_state(self.dialog);
        if state.is_null() {
            return;
        }
        let Ok(mut state) = unsafe { &*state }.try_borrow_mut() else {
            return;
        };
        if state.busy() {
            return;
        }
        state.projects = projects.is_some();
        update_scope(self.dialog, projects, state.history.projects);
    }

    pub fn fill_active_directory(self, path: Option<&Path>) {
        if !crate::preferences::extra::with_current(|s|s.search_fill_directory){return;}
        let Some(state) =
            search_window(self.dialog).and_then(|window| window.state.try_borrow().ok())
        else {
            return;
        };
        if self.dialog().is_null() || state.busy() || state.projects {
            return;
        }
        if let Some(directory) = path.filter(|path| path.is_file()).and_then(Path::parent) {
            set_text(self.dialog, DIRECTORY, directory.as_os_str());
        }
    }

    pub fn dialog(&self) -> HWND {
        if unsafe { IsWindowVisible(self.dialog) } == 0 {
            null_mut()
        } else {
            self.dialog
        }
    }

    /// Gives the origin and search text of the dialog, if it is shown and not searching,
    /// for the Find dialog to open in its place. It stays until `finish_hand_over`.
    pub fn hand_over(&self) -> Option<([i32; 2], String)> {
        let dialog = self.dialog();
        let state = search_window(dialog)?.state.try_borrow().ok()?;
        let mut bounds = RECT::default();
        if state.busy() || state.recorded || unsafe { GetWindowRect(dialog, &mut bounds) } == 0 {
            return None;
        }
        let text = String::from_utf16_lossy(&read_text(dialog, TERM));
        Some(([bounds.left, bounds.top], text))
    }

    /// Hides the dialog once the Find dialog is shown in its place.
    pub fn finish_hand_over(&self) {
        let dialog = self.dialog();
        if !dialog.is_null() {
            unsafe { ShowWindow(dialog, SW_HIDE) };
        }
    }

    /// Fills in the text of the dialog, just opened where the Find dialog was.
    pub fn take_over(&self, text: &str) {
        let dialog = self.dialog();
        if dialog.is_null() {
            return;
        }
        if !text.is_empty() {
            set_text(dialog, TERM, text);
            send(item(dialog, TERM), EM_SETSEL, 0, -1);
        }
    }

    pub(crate) fn results_panel(&self) -> Option<&Panel> {
        Some(&search_window(self.dialog)?.panel)
    }

    pub fn results_dialog(&self) -> HWND {
        self.results_panel().map_or(null_mut(), Panel::dialog)
    }

    pub fn show_results(&self) {
        if let Some(panel) = self.results_panel()
            && panel.order() != 0
        {
            panel.promote(true);
        }
    }

    pub fn toggle_results_focus(&self, editor: HWND) {
        if let Some(panel) = self.results_panel() {
            panel.toggle_focus(editor);
        }
    }

    pub fn results_busy(&self) -> bool {
        search_window(self.dialog)
            .is_some_and(|window| window.state.try_borrow().map_or(true, |state| state.busy()))
    }

    pub fn select_result_group(self, index: usize) -> io::Result<()> {
        let Some(window) = search_window(self.dialog) else {
            return Ok(());
        };
        window
            .state
            .try_borrow_mut()
            .map_err(io::Error::other)?
            .select_group(self.dialog, index)
    }

    pub fn toggle_file_result_groups(self, selected_file: bool) -> io::Result<()> {
        let Some(window) = search_window(self.dialog) else {
            return Ok(());
        };
        window
            .state
            .try_borrow_mut()
            .map_err(io::Error::other)?
            .toggle_file_groups(self.dialog, selected_file)
    }

    pub(crate) fn set_result_folds(self, folded: bool) -> io::Result<()> {
        let Some(window) = search_window(self.dialog) else {
            return Ok(());
        };
        window
            .state
            .try_borrow_mut()
            .map_err(io::Error::other)?
            .set_all_folds(self.dialog, folded)
    }

    pub fn remove_result_group(self) -> io::Result<()> {
        let Some(window) = search_window(self.dialog) else {
            return Ok(());
        };
        window
            .state
            .try_borrow_mut()
            .map_err(io::Error::other)?
            .remove_group(self.dialog)
    }

    pub fn clear_result_groups(self, keep_panel: bool) -> io::Result<()> {
        let Some(window) = search_window(self.dialog) else {
            return Ok(());
        };
        window
            .state
            .try_borrow_mut()
            .map_err(io::Error::other)?
            .clear_groups(self.dialog, keep_panel)
    }

    pub fn remove_selected_results(self) -> io::Result<()> {
        let Some(window) = search_window(self.dialog) else {
            return Ok(());
        };
        window
            .state
            .try_borrow_mut()
            .map_err(io::Error::other)?
            .remove_selected(self.dialog)
    }

    pub fn selected_match(&self) -> Option<MatchLocation> {
        let list = item(self.dialog, RESULTS);
        let selection = result_listbox::selection(list);
        let native = selection.primary_or_caret()?;
        let click = result_mark_ui::take_click(list).filter(|click| click.row == native);
        let mut state = search_window(self.dialog)?.state.try_borrow_mut().ok()?;
        let row = state.logical_match(native)?;
        let clicked = click.and_then(|click| {
            state
                .view
                .open_at(row, click.occurrence.unwrap_or_default())
        });
        let occurrence = clicked.or_else(|| state.view.open(row))?;
        state.results.get(occurrence).cloned()
    }

    pub fn step_match(&self, backward: bool) -> Option<MatchLocation> {
        let list = item(self.dialog, RESULTS);
        let anchor = result_listbox::navigation_anchor(list);
        let mut state = search_window(self.dialog)?.state.try_borrow_mut().ok()?;
        if let Some(click) = result_mark_ui::take_click(list)
            && matches!(anchor, Some(result_listbox::NavigationAnchor::Selected(row)) if row == click.row)
            && let Some(logical) = state.logical_match(click.row)
        {
            let _ = state
                .view
                .open_at(logical, click.occurrence.unwrap_or_default());
        }
        let state = &mut *state;
        let hit = file_render::navigate(state.files.as_ref(), &mut state.view, anchor, backward)?;
        let reveal = state
            .files
            .as_mut()
            .is_some_and(|files| files.reveal_match(hit.row));
        let selected = Selection::one(state.visible_match(hit.row));
        if reveal {
            display_result_rows(
                self.dialog,
                &state.results,
                &state.view,
                state.files.as_ref(),
                &selected,
            )
            .ok()?;
        } else {
            result_listbox::restore(list, &selected, state.visible_count());
        }
        state.results.get(hit.occurrence).cloned()
    }

    pub fn selected_result_text(&self, whole_rows: bool) -> String {
        let Some(window) = search_window(self.dialog) else {
            return String::new();
        };
        let Ok(state) = window.state.try_borrow() else {
            return String::new();
        };
        let list = item(self.dialog, RESULTS);
        let summary = !whole_rows && window.panel.body_folded();
        let selection = if summary {
            Selection::default()
        } else {
            result_listbox::selection(list)
        };
        if whole_rows && let Some(files) = &state.files {
            return file_render::copy_text(
                list,
                &selection,
                files,
                &state.view,
                &state.results,
                MatchLocation::file_render,
            );
        }
        let selection = if whole_rows {
            selection
        } else {
            selection.with_caret_fallback()
        };
        let selection = logical_selection(
            state.files.as_ref(),
            &selection,
            state.view.row_count(),
            true,
        );
        let rows = result_selection::copy_row_indices(&selection, state.view.row_count(), summary)
            .filter_map(|index| state.view.first_occurrence(index))
            .filter_map(|index| state.results.get(index));
        if whole_rows {
            result_selection::join_rows(rows.map(|row| row.label.as_str()))
        } else {
            result_selection::unique_lines(
                rows.map(|row| ((row.path.as_os_str(), row.line), row.copy_line.as_str())),
            )
        }
    }

    pub fn selected_result_paths(&self) -> Vec<PathBuf> {
        let Some(window) = search_window(self.dialog) else {
            return Vec::new();
        };
        let Ok(state) = window.state.try_borrow() else {
            return Vec::new();
        };
        logical_selection(
            state.files.as_ref(),
            &result_listbox::selection(item(self.dialog, RESULTS)).with_caret_fallback(),
            state.view.row_count(),
            false,
        )
        .rows()
        .iter()
        .filter_map(|&index| state.view.first_occurrence(index))
        .filter_map(|index| state.results.get(index))
        .map(|row| row.path.clone())
        .collect()
    }

    pub fn result_list(&self) -> Option<crate::results_navigation::List> {
        let panel = self.results_panel()?;
        crate::results_navigation::List::new(panel.hwnd(), RESULTS, panel.order())
    }

    pub fn refine_results(self) -> io::Result<()> {
        let Some(state) = (unsafe { dialog_state(self.dialog).as_ref() }) else {
            return Ok(());
        };
        state
            .try_borrow_mut()
            .map_err(io::Error::other)?
            .start_refinement(self.dialog)
    }

    pub fn previous_results(self) -> io::Result<()> {
        let Some(state) = (unsafe { dialog_state(self.dialog).as_ref() }) else {
            return Ok(());
        };
        state
            .try_borrow_mut()
            .map_err(io::Error::other)?
            .show_previous(self.dialog)
    }

    pub fn report_stale_result(self, refined: bool) {
        set_text(
            self.dialog,
            STATUS,
            if refined {
                "This refined result is stale. Search again to open an exact match."
            } else {
                "This result is stale. Search again to open an exact match."
            },
        );
    }

    pub fn pump(self, host: &mut impl ReplaceHost) {
        let state = dialog_state(self.dialog);
        if !state.is_null()
            && let Ok(mut state) = unsafe { &*state }.try_borrow_mut()
            && !state.recorded
        {
            if let Some(search) = state.pending.take() {
                if let Err(error) = state.start(self.dialog, search, host) {
                    set_text(self.dialog, STATUS, error.to_string());
                    set_searching(self.dialog, false, false);
                    state.update_refinement_actions(self.dialog);
                }
            } else {
                let _ = state.step(self.dialog, host, &mut |_| {});
            }
        }
    }
}

struct DialogState {
    editor: Editor,
    scan: Option<Scan>,
    stopping: Option<JoinHandle<()>>,
    results: Vec<MatchLocation>,
    view: Rows,
    files: Option<FileView>,
    want_file_groups: bool,
    history: file_search_history::History,
    projects: bool,
    pending: Option<MacroSearch>,
    recorded: bool,
    previous: Vec<PriorResults>,
    groups: Groups<FileGroup>,
    incoming: Option<IncomingGroup>,
}

struct SearchWindow {
    panel: Panel,
    state: RefCell<DialogState>,
}

struct PriorResults {
    rows: Vec<MatchLocation>,
    view: Rows,
    files: Option<FileView>,
    status: OsString,
    selected: Selection,
}

struct FileGroup {
    current: PriorResults,
    previous: Vec<PriorResults>,
}

impl FileGroup {
    fn snapshot(self) -> GroupSnapshot<Self> {
        let mut size = Size::default();
        for set in std::iter::once(&self.current).chain(&self.previous) {
            size.rows += set.rows.len();
            size.bytes +=
                set.status.capacity() + set.rows.capacity() * mem::size_of::<MatchLocation>();
            size.bytes += set.selected.storage_bytes();
            size.bytes +=
                set.view.storage_bytes() + set.files.as_ref().map_or(0, FileView::storage_bytes);
            size.bytes += set
                .rows
                .iter()
                .map(|row| row.label.capacity() + row.copy_line.capacity() + row.path.capacity())
                .sum::<usize>();
        }
        GroupSnapshot { value: self, size }
    }
}

struct IncomingGroup {
    search: Option<(&'static str, String)>,
    previous: Option<FileGroup>,
}

impl DialogState {
    fn visible_count(&self) -> usize {
        self.files
            .as_ref()
            .map_or(self.view.row_count(), FileView::row_count)
    }

    fn visible_match(&self, row: usize) -> usize {
        self.files
            .as_ref()
            .and_then(|files| files.visible_for(row))
            .unwrap_or(row)
    }

    fn logical_match(&self, native: usize) -> Option<usize> {
        let Some(files) = &self.files else {
            return Some(native);
        };
        match files.row(native) {
            Some(VisibleRow::Match(row)) => Some(row),
            _ => None,
        }
    }

    fn file_key(&self, row: usize) -> &Path {
        &self.results[self.view.first_occurrence(row).expect("logical result row")].path
    }

    fn file_view(&self, folded: &HashSet<PathBuf>) -> FileView {
        FileView::new(
            self.view.row_count(),
            |left, right| self.file_key(left) == self.file_key(right),
            |row| folded.contains(self.file_key(row)),
        )
    }

    fn busy(&self) -> bool {
        self.scan.is_some() || self.pending.is_some() || self.stopping.is_some() || self.recorded
    }

    fn start_refinement(&mut self, dialog: HWND) -> io::Result<()> {
        if self.busy() || self.results.is_empty() {
            return Ok(());
        }
        let Some(window) = search_window(dialog) else {
            return Ok(());
        };
        let Some(options) = crate::search::prompt_refinement(window.panel.hwnd())? else {
            return Ok(());
        };
        let sources = refinement::sources(
            self.results
                .iter()
                .map(|hit| (hit.path.as_path(), hit.snapshot, hit.line)),
            options.only_found_lines,
        );
        let search = MacroSearch {
            command: MacroCommand::FindInFiles,
            options: options.query,
            file: None,
        };
        let list = item(dialog, RESULTS);
        let selected = result_listbox::selection(list);
        let status = OsString::from_wide(&read_text(dialog, STATUS));
        self.start_scan(
            dialog,
            &search,
            SearchScope::Refinement(sources),
            true,
            None,
        )?;
        self.previous.push(PriorResults {
            rows: mem::take(&mut self.results),
            view: mem::take(&mut self.view),
            files: self.files.take(),
            status,
            selected,
        });
        while self.previous.len() > 1
            && (self.previous.len() > MAX_PREVIOUS_RESULTS
                || self
                    .previous
                    .iter()
                    .flat_map(|set| &set.rows)
                    .map(|hit| hit.label.len() + hit.copy_line.len())
                    .sum::<usize>()
                    > MAX_PREVIOUS_LABEL_BYTES)
        {
            self.previous.remove(0);
        }
        result_listbox::clear(list);
        Ok(())
    }

    fn show_previous(&mut self, dialog: HWND) -> io::Result<()> {
        if self.busy() {
            return Ok(());
        }
        let Some(previous) = self.previous.last() else {
            return Ok(());
        };
        display_result_rows(
            dialog,
            &previous.rows,
            &previous.view,
            previous.files.as_ref(),
            &previous.selected,
        )?;
        let previous = self.previous.pop().expect("previous file result set");
        self.results = previous.rows;
        self.view = previous.view;
        self.files = previous.files;
        set_text(dialog, STATUS, &previous.status);
        self.update_refinement_actions(dialog);
        if let Some(window) = search_window(dialog) {
            window.panel.promote(true);
        }
        Ok(())
    }

    fn take_group(&mut self, dialog: HWND) -> FileGroup {
        let selected = result_listbox::selection(item(dialog, RESULTS));
        let status = search_window(dialog).map_or_else(OsString::new, |window| {
            OsString::from_wide(&read_text(window.panel.hwnd(), STATUS))
        });
        FileGroup {
            current: PriorResults {
                rows: mem::take(&mut self.results),
                view: mem::take(&mut self.view),
                files: self.files.take(),
                status,
                selected,
            },
            previous: mem::take(&mut self.previous),
        }
    }

    fn select_group(&mut self, dialog: HWND, index: usize) -> io::Result<()> {
        if self.busy() {
            return Ok(());
        }
        let Some(group) = self.groups.get(index) else {
            return Ok(());
        };
        let selected = result_listbox::selection(item(dialog, RESULTS));
        display_result_rows(
            dialog,
            &group.current.rows,
            &group.current.view,
            group.current.files.as_ref(),
            &group.current.selected,
        )?;
        let mut current = self.take_group(dialog);
        current.current.selected = selected;
        let group = self
            .groups
            .select(index, current.snapshot())
            .expect("retained file group");
        self.results = group.current.rows;
        self.view = group.current.view;
        self.files = group.current.files;
        self.previous = group.previous;
        set_text(dialog, STATUS, group.current.status);
        self.update_refinement_actions(dialog);
        if let Some(window) = search_window(dialog) {
            window.panel.promote(true);
        }
        Ok(())
    }

    fn remove_group(&mut self, dialog: HWND) -> io::Result<()> {
        if self.busy() || self.groups.active().is_none() {
            return Ok(());
        }
        let Some(next) = self.groups.next_after_removal() else {
            return self.clear_groups(dialog, true);
        };
        let group = self.groups.get(next).expect("retained file group");
        display_result_rows(
            dialog,
            &group.current.rows,
            &group.current.view,
            group.current.files.as_ref(),
            &group.current.selected,
        )?;
        let group = self.groups.remove_active().expect("retained file group");
        self.results = group.current.rows;
        self.view = group.current.view;
        self.files = group.current.files;
        self.previous = group.previous;
        set_text(dialog, STATUS, group.current.status);
        self.update_refinement_actions(dialog);
        if let Some(window) = search_window(dialog) {
            window.panel.promote(true);
        }
        Ok(())
    }

    fn clear_groups(&mut self, dialog: HWND, keep_panel: bool) -> io::Result<()> {
        self.groups.clear();
        self.previous.clear();
        self.want_file_groups = false;
        if let Some(incoming) = &mut self.incoming {
            incoming.previous = None;
        }
        if !self.busy() {
            self.results.clear();
            self.view = Rows::default();
            self.files = None;
            result_listbox::clear(item(dialog, RESULTS));
            set_text(dialog, STATUS, "");
            if let Some(window) = search_window(dialog) {
                window.panel.reset(keep_panel);
            }
        }
        self.update_refinement_actions(dialog);
        Ok(())
    }

    fn toggle_file_groups(&mut self, dialog: HWND, selected_file: bool) -> io::Result<()> {
        if self.busy() {
            return Ok(());
        }
        let selection = result_listbox::selection(item(dialog, RESULTS));
        let anchors = if !selected_file && let Some(files) = &self.files {
            Anchors::capture_for_flat(files, &selection, self.view.cursor_row())
        } else {
            Anchors::capture(self.files.as_ref(), &selection)
        };
        if selected_file {
            let Some((files, selected)) = self.files.as_mut().zip(selection.primary_or_caret())
            else {
                return Ok(());
            };
            if !files.toggle_header(selected) {
                return Ok(());
            }
        } else if self.files.is_some() {
            self.files = None;
        } else if self.results.is_empty() {
            return Ok(());
        } else {
            self.files = Some(self.file_view(&HashSet::new()));
        }
        let selected = anchors.restore(self.files.as_ref(), self.view.row_count());
        display_result_rows(
            dialog,
            &self.results,
            &self.view,
            self.files.as_ref(),
            &selected,
        )?;
        if !selected_file {
            result_groups_ui::set_show_file_groups(self.files.is_some())?;
        }
        Ok(())
    }

    fn set_all_folds(&mut self, dialog: HWND, folded: bool) -> io::Result<()> {
        let Some(window) = search_window(dialog) else {
            return Ok(());
        };
        if !self.busy()
            && let Some(files) = &mut self.files
        {
            let anchors = Anchors::capture(
                Some(files),
                &result_listbox::selection(item(dialog, RESULTS)),
            );
            if files.set_all(folded) {
                let selected = anchors.restore(Some(files), self.view.row_count());
                display_result_rows(dialog, &self.results, &self.view, Some(files), &selected)?;
            }
        }
        window.panel.set_body_folded(folded);
        Ok(())
    }

    fn remove_selected(&mut self, dialog: HWND) -> io::Result<()> {
        if self.busy() {
            return Ok(());
        }
        let list = item(dialog, RESULTS);
        let selection = logical_selection(
            self.files.as_ref(),
            &result_listbox::selection(list).with_caret_fallback(),
            self.view.row_count(),
            true,
        );
        let Some(removal) = Removal::from_selection(&selection, self.view.row_count()) else {
            return Ok(());
        };
        let folded = self.files.as_ref().map(|files| {
            files
                .folded_sources()
                .map(|row| self.file_key(row).to_owned())
                .collect::<HashSet<_>>()
        });
        if !self.view.remove(&mut self.results, removal.indices()) {
            return Err(io::Error::other(
                "Could not remove inconsistent search results.",
            ));
        }
        let selected = removal.selection();
        if let Some(folded) = folded {
            self.files = Some(self.file_view(&folded));
            let selected = Anchors::capture(None, &selected)
                .restore(self.files.as_ref(), self.view.row_count());
            display_result_rows(
                dialog,
                &self.results,
                &self.view,
                self.files.as_ref(),
                &selected,
            )?;
        } else if !result_listbox::remove_rows(
            list,
            removal.indices(),
            self.view.row_count(),
            &selected,
        ) {
            display_result_rows(dialog, &self.results, &self.view, None, &selected)?;
        }
        self.update_refinement_actions(dialog);
        Ok(())
    }

    fn update_refinement_actions(&self, dialog: HWND) {
        let idle = !self.busy();
        unsafe {
            EnableWindow(
                item(dialog, REFINE_FILE_RESULTS),
                i32::from(idle && !self.results.is_empty()),
            );
            EnableWindow(
                item(dialog, BACK_FILE_RESULTS),
                i32::from(idle && !self.previous.is_empty()),
            );
            if let Some(window) = search_window(dialog) {
                EnableWindow(
                    GetDlgItem(window.panel.hwnd(), IDOK),
                    i32::from(idle && !self.results.is_empty()),
                );
                let _ = window.panel.sync_groups(&self.groups, !idle);
            }
        }
    }

    fn start(
        &mut self,
        dialog: HWND,
        search: MacroSearch,
        host: &impl ReplaceHost,
    ) -> io::Result<()> {
        let scope = request_scope(&search, host, false)?;
        if search.command.replaces_files()
            && !confirm_replace(dialog, &search, &scope, result_groups_ui::find_saved_only())
        {
            set_text(dialog, STATUS, "Replacement skipped");
            set_searching(dialog, false, false);
            return Ok(());
        }
        self.start_scan(dialog, &search, scope, true, Some(host))?;
        self.remember_folder(dialog, &search);
        crate::macros::record_search(search);
        Ok(())
    }

    fn remember_folder(&mut self, dialog: HWND, search: &MacroSearch) {
        let Some(file) = search.file.as_ref() else {
            return;
        };
        let folder = PathBuf::from(OsString::from_wide(&file.directory));
        let (recursive, hidden) = if self.projects {
            (self.history.recursive, self.history.hidden)
        } else {
            (
                search.options.has(MACRO_FILE_RECURSIVE),
                search.options.has(MACRO_FILE_HIDDEN),
            )
        };
        if matches!(
            self.history
                .remember(&folder, &file.filters, recursive, hidden),
            Ok(true)
        ) {
            let shown_folder = OsString::from_wide(&read_text(dialog, DIRECTORY));
            set_path_history(
                dialog,
                &self.history,
                &shown_folder,
                OsStr::new(&file.filters),
            );
        }
    }

    fn start_scan(
        &mut self,
        dialog: HWND,
        search: &MacroSearch,
        scope: SearchScope,
        timed: bool,
        host: Option<&dyn ReplaceHost>,
    ) -> io::Result<()> {
        if timed && unsafe { SetTimer(dialog, TIMER, 12, None) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let replace = search.command.replaces_files();
        let refinement = matches!(&scope, SearchScope::Refinement(_));
        let scope_name = match &scope {
            SearchScope::Folder(_) => "Files",
            SearchScope::Projects(_) => "Projects",
            SearchScope::Refinement(_) => "",
        };
        let saved_only = result_groups_ui::find_saved_only();
        let paths = if !replace && !refinement && !saved_only {
            host.map_or_else(Vec::new, ReplaceHost::open_search_paths)
        } else {
            Vec::new()
        };
        match Scan::new(&self.editor, search, replace, scope, saved_only, paths) {
            Ok(scan) => self.scan = Some(scan),
            Err(error) => {
                if timed {
                    unsafe { KillTimer(dialog, TIMER) };
                }
                return Err(error);
            }
        }
        self.want_file_groups = !replace
            && if refinement {
                self.files.is_some()
            } else {
                result_groups_ui::show_file_groups()
            };
        if let Some(window) = search_window(dialog) {
            window.panel.unfold_results();
            window.panel.promote(false);
        }
        if !refinement {
            let previous = self.take_group(dialog);
            self.incoming = Some(IncomingGroup {
                search: (!replace).then(|| (scope_name, search.options.find.clone())),
                previous: self.groups.active().map(|_| previous),
            });
        }
        set_searching(dialog, true, false);
        self.update_refinement_actions(dialog);
        set_text(
            dialog,
            STATUS,
            if replace {
                "Replacing…"
            } else {
                "Searching…"
            },
        );
        Ok(())
    }

    fn step(
        &mut self,
        dialog: HWND,
        host: &mut impl ReplaceHost,
        before_open_edit: &mut dyn FnMut(HWND),
    ) -> Option<io::Result<()>> {
        if self.stopping.is_some() {
            self.finish_stopping(dialog);
            return None;
        }
        let scan = self.scan.as_mut()?;
        match scan.step(
            dialog,
            &self.editor,
            &mut self.results,
            &mut self.view,
            host,
            before_open_edit,
        ) {
            Ok(Some(done)) => {
                self.finish_scan(dialog, done, true);
                Some(Ok(()))
            }
            Ok(None) => {
                scan.report(
                    dialog,
                    if scan.replacement.is_some() {
                        "Replacing"
                    } else {
                        "Searching"
                    },
                    self.results.len(),
                );
                None
            }
            Err(error) => {
                self.stop(dialog, &error.to_string());
                Some(Err(error))
            }
        }
    }

    fn stop(&mut self, dialog: HWND, reason: &str) {
        self.finish_scan(dialog, reason, false);
    }

    fn finish_scan(&mut self, dialog: HWND, reason: &str, completed: bool) {
        let Some(mut scan) = self.scan.take() else {
            return;
        };
        scan.report(dialog, reason, self.results.len());
        let want_file_groups = mem::take(&mut self.want_file_groups);
        if completed && want_file_groups && !self.results.is_empty() {
            let list = item(dialog, RESULTS);
            let selection = result_listbox::selection(list);
            let files = self.file_view(&HashSet::new());
            let selected =
                Anchors::capture(None, &selection).restore(Some(&files), self.view.row_count());
            match display_result_rows(dialog, &self.results, &self.view, Some(&files), &selected) {
                Ok(()) => self.files = Some(files),
                Err(error) => {
                    let _ =
                        display_result_rows(dialog, &self.results, &self.view, None, &selection);
                    set_text(dialog, STATUS, error.to_string());
                }
            }
        }
        if let Some(incoming) = self.incoming.take() {
            if let Some((scope, pattern)) = incoming.search.filter(|_| completed) {
                let purge = result_groups_ui::purge_enabled();
                if purge {
                    self.groups.clear();
                }
                self.groups.complete(
                    result_groups::title(scope, &pattern, self.results.len()),
                    incoming.previous.map(FileGroup::snapshot),
                );
                if purge && let Some(window) = search_window(dialog) {
                    window.panel.completed(result_groups_ui::FILES_COMPLETED);
                }
            } else if let Some(previous) = incoming.previous {
                if let Err(error) = display_result_rows(
                    dialog,
                    &previous.current.rows,
                    &previous.current.view,
                    previous.current.files.as_ref(),
                    &previous.current.selected,
                ) {
                    set_text(dialog, STATUS, error.to_string());
                }
                self.results = previous.current.rows;
                self.view = previous.current.view;
                self.files = previous.current.files;
                self.previous = previous.previous;
            }
        }
        if completed
            && scan.refinement
            && !self.results.is_empty()
            && search_window(dialog).is_some_and(|window| window.panel.contains_focus())
        {
            let list = item(dialog, RESULTS);
            if result_listbox::selection(list).primary().is_none() {
                let _ = self.view.open(0);
                result_listbox::restore(
                    list,
                    &Selection::one(self.visible_match(0)),
                    self.visible_count(),
                );
            }
        }
        self.stopping = scan.reader.worker.take();
        // Dropping the receiver releases a producer waiting on a full channel.
        drop(scan);
        self.editor.set_text("");
        set_searching(dialog, false, true);
        self.finish_stopping(dialog);
        if completed&&!self.results.is_empty()&&!crate::preferences::extra::with_current(|s|s.search_remains_open){
            if let Some(window)=search_window(dialog){window.panel.show(true);}
            unsafe{ShowWindow(dialog,SW_HIDE);}
        }
    }

    fn finish_stopping(&mut self, dialog: HWND) {
        if self
            .stopping
            .as_ref()
            .is_some_and(|worker| !worker.is_finished())
        {
            return;
        }
        if let Some(worker) = self.stopping.take() {
            let _ = worker.join();
        }
        unsafe { KillTimer(dialog, TIMER) };
        set_searching(dialog, false, false);
        self.update_refinement_actions(dialog);
        if !self.previous.is_empty()
            && let Some(window) = search_window(dialog)
            && window.panel.contains_focus()
        {
            window.panel.show(true);
        }
    }
}

fn pump_recorded_dialog(dialog: HWND) -> Option<i32> {
    for _ in 0..32 {
        let mut message = MSG::default();
        if unsafe { PeekMessageW(&mut message, dialog, 0, 0, PM_REMOVE) } == 0 {
            break;
        }
        if message.message == WM_QUIT {
            return Some(message.wParam as i32);
        }
        unsafe {
            if IsDialogMessageW(dialog, &message) == 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
    None
}

fn request_from_dialog(dialog: HWND, projects: bool, replace: bool) -> io::Result<MacroSearch> {
    let text = |control| String::from_utf16(&read_text(dialog, control)).map_err(io::Error::other);
    let mut flags = 0;
    for (control, flag) in [
        (WHOLE_WORD, MACRO_WHOLE_WORD),
        (MATCH_CASE, MACRO_MATCH_CASE),
        (DOT_MATCHES_NEWLINE, MACRO_DOT_NEWLINE),
    ] {
        if checked(dialog, control) {
            flags |= flag;
        }
    }
    if projects {
        for (index, bit) in MACRO_PROJECT_PANELS.into_iter().enumerate() {
            if checked(dialog, PROJECT_FIRST + index as u16) {
                flags |= bit;
            }
        }
    } else {
        if checked(dialog, RECURSIVE) {
            flags |= MACRO_FILE_RECURSIVE;
        }
        if checked(dialog, HIDDEN_DIRECTORIES) {
            flags |= MACRO_FILE_HIDDEN;
        }
    }
    Ok(MacroSearch {
        command: match (projects, replace) {
            (false, false) => MacroCommand::FindInFiles,
            (false, true) => MacroCommand::ReplaceInFiles,
            (true, false) => MacroCommand::FindInProjects,
            (true, true) => MacroCommand::ReplaceInProjects,
        },
        options: MacroOptions {
            find: text(TERM)?,
            replacement: if replace {
                text(REPLACEMENT)?
            } else {
                String::new()
            },
            mode: if checked(dialog, REGEX) {
                2
            } else {
                u8::from(checked(dialog, EXTENDED))
            },
            flags,
        },
        file: Some(MacroFileOptions {
            directory: if projects {
                Vec::new()
            } else {
                read_text(dialog, DIRECTORY)
            },
            filters: text(FILTERS)?,
        }),
    })
}

fn request_scope(
    search: &MacroSearch,
    host: &impl ReplaceHost,
    local_only: bool,
) -> io::Result<SearchScope> {
    match search.command.file_search_in_projects() {
        Some(true) => Ok(SearchScope::Projects(host.project_paths(
            MACRO_PROJECT_PANELS.map(|bit| search.options.has(bit)),
        )?)),
        Some(false) => {
            let directory = search
                .file
                .as_ref()
                .map(|file| OsString::from_wide(&file.directory))
                .unwrap_or_default();
            if directory.is_empty() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Enter a folder to search.",
                ));
            }
            let mut directory = PathBuf::from(directory);
            if local_only {
                let base = std::env::current_dir()?;
                directory = crate::session_xml::local_absolute(&directory, Some(&base))?;
            }
            Ok(SearchScope::Folder(FolderScope {
                directory,
                recursive: search.options.has(MACRO_FILE_RECURSIVE),
                hidden: search.options.has(MACRO_FILE_HIDDEN),
                local_only,
            }))
        }
        None => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Expected a file search macro",
        )),
    }
}

struct Scan {
    reader: FileReader,
    current: Option<ScanFile>,
    pattern: Vec<u8>,
    literal: Option<LiteralPattern>,
    replacement: Option<Vec<u8>>,
    flags: usize,
    files: usize,
    replaced: usize,
    changed_files: usize,
    failed_files: usize,
    local_only: bool,
    refinement: bool,
    saved_only: bool,
    grouped_lines: bool,
}

enum LiteralPattern {
    Exact(literal_search::Pattern),
    Folded(unicode_search::Pattern),
}

impl LiteralPattern {
    fn find(
        &self,
        text: &[u8],
        start: usize,
        whole: bool,
        preceding: Option<&[u8]>,
    ) -> Option<Range<usize>> {
        match (self, whole) {
            (Self::Exact(pattern), false) => pattern.find(text, start),
            (Self::Folded(pattern), false) => pattern.find(text, start),
            (Self::Exact(pattern), true) => {
                word_boundary::find_exact(pattern, text, start, preceding)
            }
            (Self::Folded(pattern), true) => {
                word_boundary::find_folded(pattern, text, start, preceding)
            }
        }
    }
}

struct ScanFile {
    path: PathBuf,
    relative: PathBuf,
    text: String,
    encoding: Encoding,
    stamp: Option<FileStamp>,
    approval: Option<document::SaveTarget>,
    open_id: Option<usize>,
    cursor: usize,
    replacements: usize,
    lines: Option<literal_search::Lines>,
    literal_output: Vec<u8>,
    snapshot: Option<Snapshot>,
    found_lines: Option<HashSet<usize>>,
}

impl ScanFile {
    fn new(
        path: PathBuf,
        relative: PathBuf,
        text: String,
        encoding: Encoding,
        stamp: Option<FileStamp>,
    ) -> Self {
        Self {
            path,
            relative,
            text,
            encoding,
            stamp,
            approval: None,
            open_id: None,
            cursor: 0,
            replacements: 0,
            lines: None,
            literal_output: Vec::new(),
            snapshot: None,
            found_lines: None,
        }
    }

    fn use_open(&mut self, open: OpenFile, verified: Option<Snapshot>) {
        self.snapshot =
            Some(verified.unwrap_or_else(|| Snapshot::capture_open(open.id, open.text.as_bytes())));
        self.text = open.text;
        self.encoding = open.encoding;
    }
}

impl Scan {
    fn new(
        editor: &Editor,
        search: &MacroSearch,
        replace: bool,
        scope: SearchScope,
        saved_only: bool,
        open_paths: Vec<(PathBuf, usize)>,
    ) -> io::Result<Self> {
        let options = &search.options;
        if options.find.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Enter text to find.",
            ));
        }
        let regex = options.mode == 2;
        let bytes = |text: &str| crate::search::query_bytes(text, options.mode == 1);
        let pattern = bytes(&options.find);
        let replacement = replace.then(|| bytes(&options.replacement));
        let filters = search
            .file
            .as_ref()
            .map_or("", |file| file.filters.as_str());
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
        if flags & SCFIND_REGEXP != 0 {
            editor.set_text("");
            find(editor.hwnd(), &pattern, flags, 0, 0)?;
        }
        let refinement = matches!(&scope, SearchScope::Refinement(_));
        let local_only = match &scope {
            SearchScope::Folder(folder) => folder.local_only,
            SearchScope::Projects(_) | SearchScope::Refinement(_) => true,
        };
        let reader = FileReader::start(
            scope,
            Filters::new(filters),
            replace,
            saved_only,
            open_paths,
        )?;
        let literal = if pattern.len() > 1 {
            let pattern = &pattern[..pattern.len() - 1];
            match flags & !SCFIND_WHOLEWORD {
                SCFIND_MATCHCASE if !pattern.ends_with(&[0]) => {
                    Some(LiteralPattern::Exact(literal_search::Pattern::new(pattern)))
                }
                0 => Some(LiteralPattern::Folded(unicode_search::Pattern::new(
                    pattern,
                ))),
                _ => None,
            }
        } else {
            None
        };
        Ok(Self {
            reader,
            current: None,
            pattern,
            literal,
            replacement,
            flags,
            files: 0,
            replaced: 0,
            changed_files: 0,
            failed_files: 0,
            local_only,
            refinement,
            saved_only,
            grouped_lines: result_groups_ui::one_result_per_line(),
        })
    }

    fn step(
        &mut self,
        dialog: HWND,
        editor: &Editor,
        results: &mut Vec<MatchLocation>,
        view: &mut Rows,
        host: &mut impl ReplaceHost,
        before_open_edit: &mut dyn FnMut(HWND),
    ) -> io::Result<Option<&'static str>> {
        let start = Instant::now();
        // Scintilla's Boost adapter shares its error string across controls.
        // Keep matching on the GUI thread and yield between batches.
        for _ in 0..64 {
            if let Some(mut file) = self.current.take() {
                if let Some(replacement) = &self.replacement {
                    match self.replace_next(editor, &mut file, replacement) {
                        Ok(true) => self.current = Some(file),
                        Ok(false) if file.replacements != 0 => {
                            let stamp = file.stamp.ok_or_else(|| {
                                io::Error::other("Replacement has no disk snapshot")
                            })?;
                            let approval = file.approval.as_ref().ok_or_else(|| {
                                io::Error::other("Replacement has no saved target snapshot")
                            })?;
                            let updated = if self.literal.is_some() {
                                file.literal_output
                                    .extend_from_slice(&file.text.as_bytes()[file.cursor..]);
                                String::from_utf8(std::mem::take(&mut file.literal_output))
                            } else {
                                editor.text()
                            };
                            let outcome = updated.map_err(io::Error::other).and_then(|updated| {
                                host.replace_commit(
                                    Replacement {
                                        path: &file.path,
                                        stamp,
                                        approval,
                                        open_id: file.open_id,
                                        original: &file.text,
                                        updated: &updated,
                                        encoding: file.encoding,
                                        local_only: self.local_only,
                                        saved_only: self.saved_only,
                                    },
                                    before_open_edit,
                                )
                            });
                            match outcome {
                                Ok(()) => {
                                    self.replaced += file.replacements;
                                    self.changed_files += 1;
                                }
                                Err(error) => self.failed_file(dialog, &file, &error),
                            }
                        }
                        Ok(false) => {}
                        Err(error) => self.failed_file(dialog, &file, &error),
                    }
                } else if self.search_next(dialog, editor.hwnd(), &mut file, results, view)? {
                    self.current = Some(file);
                }
            } else {
                match self.reader.events.try_recv() {
                    Ok(Ok(ReadEvent::Ready)) => {
                        results.clear();
                        *view = Rows::new(self.grouped_lines);
                        result_listbox::clear(item(dialog, RESULTS));
                    }
                    Ok(Ok(ReadEvent::File(file, preferred))) => {
                        let mut file = *file;
                        self.files += 1;
                        if self.replacement.is_some() && !self.saved_only {
                            let stamp = file.stamp.ok_or_else(|| {
                                io::Error::other("Replacement has no disk snapshot")
                            })?;
                            match host.replace_source(&file.path, stamp) {
                                Ok(Some(open)) => {
                                    file.text = open.text;
                                    file.encoding = open.encoding;
                                    file.open_id = Some(open.id);
                                }
                                Ok(None) => {}
                                Err(error) => {
                                    self.failed_file(dialog, &file, &error);
                                    continue;
                                }
                            }
                        } else if let Some(buffer) = preferred {
                            match host.open_search_source(buffer, MAX_FILE_BYTES as usize) {
                                Ok(Some(open)) => file.use_open(open, None),
                                Ok(None) => {}
                                Err(_) => {
                                    self.files -= 1;
                                    self.reader.progress.skipped.fetch_add(1, Ordering::Relaxed);
                                    continue;
                                }
                            }
                        }
                        self.prepare_file(editor, file);
                    }
                    Ok(Ok(ReadEvent::Open(candidate))) => {
                        let candidate = *candidate;
                        let expected = candidate.snapshot;
                        let open = host
                            .open_search_source(candidate.buffer, MAX_FILE_BYTES as usize)
                            .ok()
                            .flatten();
                        if let Some(open) = open.filter(|open| {
                            expected.is_none_or(|snapshot| {
                                snapshot.matches_open(open.id, open.text.as_bytes())
                            })
                        }) {
                            let mut file = ScanFile::new(
                                candidate.path,
                                candidate.relative,
                                String::new(),
                                open.encoding,
                                None,
                            );
                            file.use_open(open, expected);
                            file.found_lines = candidate.found_lines;
                            self.files += 1;
                            self.prepare_file(editor, file);
                        } else if expected.is_some() {
                            self.reader.progress.stale.fetch_add(1, Ordering::Relaxed);
                        } else {
                            self.reader.progress.skipped.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                    Ok(Err(error)) => return Err(error),
                    Err(TryRecvError::Empty) => return Ok(None),
                    Err(TryRecvError::Disconnected) => {
                        return Ok(Some(if self.replacement.is_some() {
                            "Replacement complete"
                        } else {
                            "Search complete"
                        }));
                    }
                }
            }
            if results.len() >= MAX_RESULTS {
                return Ok(Some("Result limit reached"));
            }
            if start.elapsed() >= Duration::from_millis(12) {
                break;
            }
        }
        Ok(None)
    }

    fn prepare_file(&mut self, editor: &Editor, mut file: ScanFile) {
        if self.literal.is_some() {
            if self.replacement.is_none() {
                file.lines = Some(literal_search::Lines::new(file.text.as_bytes()));
            }
        } else {
            editor.set_text(&file.text);
            if self.replacement.is_some() {
                send(editor.hwnd(), SCI_SETUNDOCOLLECTION, 0, 0);
            }
        }
        self.current = Some(file);
    }

    fn report(&self, dialog: HWND, reason: &str, matches: usize) {
        let skipped = self.reader.skipped();
        let mut text = tr(&if self.replacement.is_some() {
            format!(
                "{reason} · {} replaced in {} files · {} checked · {} skipped",
                self.replaced,
                self.changed_files,
                self.files,
                skipped + self.failed_files
            )
        } else {
            format!(
                "{reason} · {matches} matches · {} files searched · {skipped} skipped",
                self.files
            )
        })
        .into_owned();
        let stale = self.reader.progress.stale.load(Ordering::Relaxed);
        if stale != 0 {
            text.push_str(&tr(&format!(
                " · {stale} stale or unavailable source{}",
                if stale == 1 { "" } else { "s" }
            )));
        }
        set_text(dialog, STATUS, text);
    }

    fn failed_file(&mut self, dialog: HWND, file: &ScanFile, error: &io::Error) {
        self.failed_files += 1;
        if self.failed_files <= MAX_RESULTS {
            let row = format!("{}: {error}", file.relative.display());
            let _ = result_listbox::append(item(dialog, RESULTS), &row);
        }
    }

    fn replace_next(
        &self,
        editor: &Editor,
        file: &mut ScanFile,
        replacement: &[u8],
    ) -> io::Result<bool> {
        if let Some(pattern) = &self.literal {
            let text = file.text.as_bytes();
            let Some(found) = pattern.find(
                text,
                file.cursor,
                self.flags & SCFIND_WHOLEWORD != 0,
                Some(&file.literal_output),
            ) else {
                return Ok(false);
            };
            let replacement = &replacement[..replacement.len() - 1];
            let unmodified = found.start - file.cursor + text.len() - found.end;
            if file.literal_output.len() + unmodified + replacement.len() > MAX_REPLACED_BYTES {
                return Err(io::Error::other(
                    "Replacement would exceed the per-file size limit",
                ));
            }
            file.literal_output
                .extend_from_slice(&text[file.cursor..found.start]);
            file.literal_output.extend_from_slice(replacement);
            file.cursor = found.end;
            file.replacements += 1;
            return Ok(found.end < text.len());
        }
        let length = editor.len();
        if length > MAX_REPLACED_BYTES {
            return Err(io::Error::other(
                "Replacement would exceed the per-file size limit",
            ));
        }
        if length == 0 && file.replacements == 0 {
            return Ok(false);
        }
        let regex = self.flags & SCFIND_REGEXP != 0;
        let mut flags = self.flags;
        if regex {
            flags |= SCFIND_REGEXP_EMPTYMATCH_NOTAFTERMATCH;
            if file.replacements == 0 {
                flags |= SCFIND_REGEXP_EMPTYMATCH_ALLOWATSTART;
            }
        }
        let editor = editor.hwnd();
        let Some(found) = find(editor, &self.pattern, flags, file.cursor, length)? else {
            return Ok(false);
        };
        if found.end > length {
            return Err(io::Error::other(
                "Search match extends past the end of the file",
            ));
        }
        if file.replacements != 0 && found.is_empty() && found.start == file.cursor {
            let next = send(editor, SCI_POSITIONAFTER, file.cursor, 0) as usize;
            if next <= file.cursor {
                return Ok(false);
            }
            file.cursor = next;
            return Ok(true);
        }
        let message = if regex {
            SCI_REPLACETARGETRE
        } else {
            SCI_REPLACETARGET
        };
        let replaced = send(
            editor,
            message,
            replacement.len() - 1,
            replacement.as_ptr() as isize,
        );
        if replaced < 0 || send(editor, SCI_GETSTATUS, 0, 0) != 0 {
            return Err(io::Error::other("Could not replace the match"));
        }
        if length - found.len() + replaced as usize > MAX_REPLACED_BYTES {
            return Err(io::Error::other(
                "Replacement would exceed the per-file size limit",
            ));
        }
        file.replacements += 1;
        file.cursor = found.start + replaced as usize;
        Ok(found.end < length)
    }

    fn search_next(
        &self,
        dialog: HWND,
        editor: HWND,
        file: &mut ScanFile,
        results: &mut Vec<MatchLocation>,
        view: &mut Rows,
    ) -> io::Result<bool> {
        let found = if let Some(pattern) = &self.literal {
            pattern.find(
                file.text.as_bytes(),
                file.cursor,
                self.flags & SCFIND_WHOLEWORD != 0,
                None,
            )
        } else {
            find(
                editor,
                &self.pattern,
                self.flags
                    | if self.flags & SCFIND_REGEXP != 0 {
                        SCFIND_REGEXP_EMPTYMATCH_ALL | SCFIND_REGEXP_EMPTYMATCH_ALLOWATSTART
                    } else {
                        0
                    },
                file.cursor,
                file.text.len(),
            )?
        };
        let Some(found) = found else {
            return Ok(false);
        };
        if found.end > file.text.len() {
            return Ok(false);
        }
        let relative = file.relative.to_string_lossy();
        let (line, range) = if let Some(lines) = &mut file.lines {
            lines.at(file.text.as_bytes(), found.start)
        } else {
            let line = send(editor, SCI_LINEFROMPOSITION, found.start, 0) as usize;
            let line_start = send(editor, SCI_POSITIONFROMLINE, line, 0) as usize;
            let line_end = send(editor, SCI_GETLINEENDPOSITION, line, 0) as usize;
            (line, line_start..line_end)
        };
        let continues = if found.is_empty() {
            let next = send(editor, SCI_POSITIONAFTER, found.end, 0) as usize;
            file.cursor = next;
            next > found.end
        } else {
            file.cursor = found.end;
            true
        };
        if file
            .found_lines
            .as_ref()
            .is_some_and(|lines| !lines.contains(&line))
        {
            return Ok(continues);
        }
        let column = found.start.saturating_sub(range.start);
        let source_start = range.start;
        let source = file.text.get(range);
        let text = source.unwrap_or_default();
        let relative_hit = column..found.end.saturating_sub(source_start);
        let window = result_match_marks::window(text, &relative_hit, 160);
        let preview = &text[window.clone()];
        let leading = window.start != 0;
        let trailing = window.end < text.len();
        let copy_line = result_selection::source_excerpt(preview, leading, trailing);
        let rendered = preview.replace('\t', " ").replace('\0', "␀");
        let prefix = format!("{relative} ({}): ", line + 1);
        let line_number = result_listbox::LineNumber::new(&relative, line);
        let projection = source.and_then(|_| {
            Preview::new(
                source_start + window.start,
                preview,
                false,
                leading,
                prefix.encode_utf16().count(),
            )
        });
        let label = prefix + &result_selection::source_excerpt(&rendered, leading, trailing);
        let shared = view.row_count().checked_sub(1).and_then(|row| {
            let first = view.first_occurrence(row)?;
            let prior = &results[first];
            (view.is_grouped()
                && prior.path == file.path
                && prior.line == line
                && prior
                    .preview
                    .is_none_or(|preview| preview.can_share(projection, &found)))
            .then_some((row, first))
        });
        let snapshot = if let Some(snapshot) = file.snapshot {
            snapshot
        } else {
            let stamp = file
                .stamp
                .ok_or_else(|| io::Error::other("Search result has no source snapshot"))?;
            let snapshot = Snapshot::capture(stamp, file.text.as_bytes());
            file.snapshot = Some(snapshot);
            snapshot
        };
        let list = item(dialog, RESULTS);
        if let Some((row, first)) = shared {
            if let Some(mark) = results[first].preview.and_then(|preview| {
                preview.project(&results[first].copy_line, &found, results.len() - first)
            }) {
                result_mark_ui::append(list, row, mark);
                unsafe {
                    windows_sys::Win32::Graphics::Gdi::InvalidateRect(list, std::ptr::null(), 0)
                };
            }
        } else {
            result_listbox::append_marked(
                list,
                &label,
                line_number,
                projection,
                &copy_line,
                [&found],
            )?;
        }
        view.append(shared.is_some());
        results.push(MatchLocation {
            path: file.path.clone(),
            line,
            range: found,
            snapshot,
            refined: self.refinement,
            label,
            line_number,
            copy_line,
            preview: projection,
        });
        Ok(continues)
    }
}

fn display_result_rows(
    dialog: HWND,
    rows: &[MatchLocation],
    view: &Rows,
    files: Option<&FileView>,
    selected: &Selection,
) -> io::Result<()> {
    let list = item(dialog, RESULTS);
    send(list, WM_SETREDRAW, 0, 0);
    result_listbox::clear(list);
    let result = file_render::append(list, rows, view, files, MatchLocation::file_render);
    if result.is_ok() {
        result_listbox::restore(
            list,
            selected,
            files.map_or(view.row_count(), FileView::row_count),
        );
    } else {
        result_listbox::clear(list);
    }
    send(list, WM_SETREDRAW, 1, 0);
    unsafe { windows_sys::Win32::Graphics::Gdi::InvalidateRect(list, std::ptr::null(), 1) };
    result
}

fn find(
    editor: HWND,
    pattern: &[u8],
    flags: usize,
    start: usize,
    end: usize,
) -> io::Result<Option<Range<usize>>> {
    send(editor, SCI_SETSTATUS, 0, 0);
    send(editor, SCI_SETSEARCHFLAGS, flags, 0);
    send(editor, SCI_SETTARGETRANGE, start, end as isize);
    let found = send(
        editor,
        SCI_SEARCHINTARGET,
        pattern.len() - 1,
        pattern.as_ptr() as isize,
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

struct FileReader {
    events: Receiver<io::Result<ReadEvent>>,
    progress: Arc<ReadProgress>,
    worker: Option<JoinHandle<()>>,
}

struct FolderScope {
    directory: PathBuf,
    recursive: bool,
    hidden: bool,
    local_only: bool,
}

enum SearchScope {
    Folder(FolderScope),
    Projects(Vec<PathBuf>),
    Refinement(Vec<refinement::Source>),
}

enum ReadEvent {
    Ready,
    File(Box<ScanFile>, Option<usize>),
    Open(Box<OpenCandidate>),
}

struct OpenCandidate {
    path: PathBuf,
    relative: PathBuf,
    buffer: usize,
    snapshot: Option<Snapshot>,
    found_lines: Option<HashSet<usize>>,
}

#[derive(Default)]
struct ReadProgress {
    cancelled: AtomicBool,
    skipped: AtomicUsize,
    stale: AtomicUsize,
}

impl FileReader {
    fn start(
        scope: SearchScope,
        filters: Filters,
        replacing: bool,
        saved_only: bool,
        open_paths: Vec<(PathBuf, usize)>,
    ) -> io::Result<Self> {
        let (send, events) = mpsc::sync_channel(1);
        let progress = Arc::new(ReadProgress::default());
        let worker_progress = Arc::clone(&progress);
        let worker = thread::Builder::new()
            .name("notex-file-search".to_owned())
            .spawn(move || {
                let open_paths = if saved_only { Vec::new() } else { open_paths };
                let open = OpenPaths::new(open_paths, || {
                    worker_progress.cancelled.load(Ordering::Relaxed)
                });
                let result = match scope {
                    SearchScope::Folder(folder) => {
                        read_files(folder, &filters, replacing, &open, &worker_progress, &send)
                    }
                    SearchScope::Projects(paths) => read_project_files(
                        paths,
                        &filters,
                        replacing,
                        &open,
                        &worker_progress,
                        &send,
                    ),
                    SearchScope::Refinement(sources) => {
                        read_refinement_files(sources, saved_only, &worker_progress, &send)
                    }
                };
                if let Err(error) = result {
                    let _ = send.send(Err(error));
                }
            })?;
        Ok(Self {
            events,
            progress,
            worker: Some(worker),
        })
    }

    fn skipped(&self) -> usize {
        self.progress.skipped.load(Ordering::Relaxed)
    }
}

impl Drop for FileReader {
    fn drop(&mut self) {
        self.progress.cancelled.store(true, Ordering::Relaxed);
    }
}

fn read_files(
    folder: FolderScope,
    filters: &Filters,
    replacing: bool,
    open: &OpenPaths,
    progress: &ReadProgress,
    send: &SyncSender<io::Result<ReadEvent>>,
) -> io::Result<()> {
    if progress.cancelled.load(Ordering::Relaxed) {
        return Ok(());
    }
    let directory = if folder.local_only {
        let directory = folder.directory;
        if !crate::session_xml::local_metadata(&directory)?.is_some_and(|info| info.is_dir()) {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "The recorded folder does not exist",
            ));
        }
        crate::session_xml::local_absolute(&fs::canonicalize(directory)?, None)?
    } else {
        fs::canonicalize(&folder.directory)?
    };
    if progress.cancelled.load(Ordering::Relaxed) {
        return Ok(());
    }
    let mut pending = vec![fs::read_dir(&directory)?];
    let mut candidates = Vec::new();
    if send.send(Ok(ReadEvent::Ready)).is_err() {
        return Ok(());
    }
    while !pending.is_empty() {
        let level = pending.len();
        let current = pending.last_mut().expect("pending directory");
        if progress.cancelled.load(Ordering::Relaxed) {
            break;
        }
        let entry = match current.next() {
            Some(Ok(entry)) => entry,
            Some(Err(_)) => {
                progress.skipped.fetch_add(1, Ordering::Relaxed);
                continue;
            }
            None => {
                pending.pop();
                continue;
            }
        };
        let Ok(metadata) = entry.metadata() else {
            progress.skipped.fetch_add(1, Ordering::Relaxed);
            continue;
        };
        if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            continue;
        }
        if metadata.is_dir()
            && folder.recursive
            && (folder.hidden || metadata.file_attributes() & FILE_ATTRIBUTE_HIDDEN == 0)
            && !filters.excludes_directory(&entry.file_name(), level)
        {
            match fs::read_dir(entry.path()) {
                Ok(children) => pending.push(children),
                Err(_) => {
                    progress.skipped.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
        if !metadata.is_file() || !filters.matches(&entry.file_name()) {
            continue;
        }
        if metadata.len() > MAX_FILE_BYTES && open.buffer(&entry.path()).is_none() {
            progress.skipped.fetch_add(1, Ordering::Relaxed);
            continue;
        }
        if replacing {
            // Enumerate before any writes, so newly created backups cannot join this run.
            candidates.push(entry.path());
        } else if !emit_file(entry.path(), &directory, false, open, progress, send) {
            break;
        }
    }
    for path in candidates {
        if !emit_file(path, &directory, true, open, progress, send) {
            break;
        }
    }
    Ok(())
}

fn read_project_files(
    paths: Vec<PathBuf>,
    filters: &Filters,
    replacing: bool,
    open: &OpenPaths,
    progress: &ReadProgress,
    send: &SyncSender<io::Result<ReadEvent>>,
) -> io::Result<()> {
    if progress.cancelled.load(Ordering::Relaxed) || send.send(Ok(ReadEvent::Ready)).is_err() {
        return Ok(());
    }
    let mut visited = std::collections::HashSet::new();
    for path in paths {
        if progress.cancelled.load(Ordering::Relaxed) {
            break;
        }
        if !path.file_name().is_some_and(|name| filters.matches(name)) {
            continue;
        }
        let Some(path) = crate::session_xml::existing_local_file(&path) else {
            progress.skipped.fetch_add(1, Ordering::Relaxed);
            continue;
        };
        if visited.insert(path.clone())
            && !emit_file(path, Path::new(""), replacing, open, progress, send)
        {
            break;
        }
    }
    Ok(())
}

fn emit_file(
    path: PathBuf,
    directory: &Path,
    replacing: bool,
    open: &OpenPaths,
    progress: &ReadProgress,
    send: &SyncSender<io::Result<ReadEvent>>,
) -> bool {
    let preferred = open.buffer(&path);
    let relative = path.strip_prefix(directory).unwrap_or(&path).to_owned();
    let event = match read_file(&path, replacing, progress) {
        Ok(Some(disk)) => ReadEvent::File(Box::new(disk.into_scan(path, relative)), preferred),
        Ok(None) => return false,
        Err(_) if preferred.is_some() => ReadEvent::Open(Box::new(OpenCandidate {
            path,
            relative,
            buffer: preferred.expect("open candidate has buffer"),
            snapshot: None,
            found_lines: None,
        })),
        Err(_) => {
            progress.skipped.fetch_add(1, Ordering::Relaxed);
            return true;
        }
    };
    send.send(Ok(event)).is_ok()
}

fn read_refinement_files(
    sources: Vec<refinement::Source>,
    saved_only: bool,
    progress: &ReadProgress,
    send: &SyncSender<io::Result<ReadEvent>>,
) -> io::Result<()> {
    if send.send(Ok(ReadEvent::Ready)).is_err() {
        return Ok(());
    }
    for source in sources {
        if progress.cancelled.load(Ordering::Relaxed) {
            break;
        }
        if let Some(buffer) = source.snapshot.buffer()
            && !saved_only
        {
            let candidate = OpenCandidate {
                relative: source.path.clone(),
                path: source.path,
                buffer,
                snapshot: Some(source.snapshot),
                found_lines: source.lines,
            };
            if send.send(Ok(ReadEvent::Open(Box::new(candidate)))).is_err() {
                break;
            }
            continue;
        }
        let Some(path) = crate::session_xml::existing_local_file(&source.path) else {
            progress.stale.fetch_add(1, Ordering::Relaxed);
            continue;
        };
        match read_file(&path, false, progress) {
            Ok(Some(disk))
                if source.snapshot.matches(disk.stamp, disk.text.as_bytes())
                    || saved_only && source.snapshot.buffer().is_some() =>
            {
                let mut file = disk.into_scan(path.clone(), path);
                if source.snapshot.buffer().is_none() {
                    file.snapshot = Some(source.snapshot);
                }
                file.found_lines = source.lines;
                if send
                    .send(Ok(ReadEvent::File(Box::new(file), None)))
                    .is_err()
                {
                    break;
                }
            }
            Ok(None) => break,
            _ => {
                progress.stale.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
    Ok(())
}

struct DiskSource {
    text: String,
    encoding: Encoding,
    stamp: FileStamp,
    approval: Option<document::SaveTarget>,
}

impl DiskSource {
    fn into_scan(self, path: PathBuf, relative: PathBuf) -> ScanFile {
        let mut file = ScanFile::new(path, relative, self.text, self.encoding, Some(self.stamp));
        file.approval = self.approval;
        file
    }
}

fn read_file(
    path: &Path,
    replacing: bool,
    progress: &ReadProgress,
) -> io::Result<Option<DiskSource>> {
    if progress.cancelled.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let metadata = file.metadata()?;
    let stamp = FileStamp::from_metadata(&metadata);
    if !metadata.is_file()
        || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || metadata.len() > MAX_FILE_BYTES
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Not a searchable file.",
        ));
    }
    let approval = replacing
        .then(|| document::SaveTarget::capture_open(path, &file))
        .transpose()?;
    let mut file = file.take(MAX_FILE_BYTES + 1);
    let mut bytes = Vec::new();
    let mut buffer = [0; 64 * 1024];
    loop {
        if progress.cancelled.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        bytes.extend_from_slice(&buffer[..read]);
    }
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "File exceeds the search size limit.",
        ));
    }
    // Neither searched nor replaced: its text is only in a tab that has its password.
    if bytes.starts_with(crate::encrypted_file::MAGIC) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "File is password protected.",
        ));
    }
    if progress.cancelled.load(Ordering::Relaxed) {
        return Ok(None);
    }
    if !document::read_path_matches(path, file.get_ref(), stamp, true)? {
        return Err(io::Error::other("File changed while reading"));
    }
    if let Some(target) = &approval
        && !target.matches_open(file.get_ref())?
    {
        return Err(io::Error::other("File changed while reading"));
    }
    let (text, encoding) = document::decode_auto_for_path(bytes, path)?;
    if text.contains('\0') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "File contains binary data.",
        ));
    }
    Ok(Some(DiskSource {
        text,
        encoding,
        stamp,
        approval,
    }))
}

#[derive(Default)]
struct Filters {
    include: Vec<Vec<u16>>,
    exclude: Vec<Vec<u16>>,
    exclude_directories: Vec<(Vec<u16>, bool)>,
}

impl Filters {
    fn new(input: &str) -> Self {
        let mut filters = Self::default();
        let mut has_inclusion = false;
        for pattern in input
            .split(|character: char| character.is_ascii_whitespace() || character == '\x0b')
            .filter(|pattern| !pattern.is_empty())
        {
            if let Some(folder) = pattern
                .strip_prefix("!+\\")
                .filter(|pattern| !pattern.is_empty())
            {
                filters.exclude_directories.push((wide(folder), true));
            } else if let Some(folder) = pattern
                .strip_prefix("!\\")
                .filter(|pattern| !pattern.is_empty())
            {
                filters.exclude_directories.push((wide(folder), false));
            }
            if let Some(excluded) = pattern
                .strip_prefix('!')
                .filter(|pattern| !pattern.is_empty())
            {
                filters.exclude.push(wide(excluded));
            } else {
                has_inclusion |= pattern != "!";
                filters.include.push(wide(pattern));
            }
        }
        if !has_inclusion {
            filters.include.push(wide("*.*"));
        }
        filters
    }

    fn matches(&self, name: &OsStr) -> bool {
        let name = wide(name);
        // Both the filename and every wildcard are NUL-terminated UTF-16 strings.
        let matches =
            |pattern: &[u16]| unsafe { PathMatchSpecW(name.as_ptr(), pattern.as_ptr()) != 0 };
        self.include.iter().any(|pattern| matches(pattern))
            && !self.exclude.iter().any(|pattern| matches(pattern))
    }

    fn excludes_directory(&self, name: &OsStr, level: usize) -> bool {
        let name = wide(name);
        self.exclude_directories.iter().any(|(pattern, recursive)| {
            (*recursive || level == 1)
                && unsafe { PathMatchSpecW(name.as_ptr(), pattern.as_ptr()) != 0 }
        })
    }
}

fn create_dialog(owner: HWND) -> io::Result<HWND> {
    let instance = unsafe { GetWindowLongPtrW(owner, GWLP_HINSTANCE) } as HINSTANCE;
    const _: () = assert!(152 + TABS_HEIGHT as u16 == crate::search::grid::HEIGHT);
    let template = crate::dialog_layout::Template::modeless("Find in Files", [crate::search::grid::WIDTH, crate::search::grid::HEIGHT], false).finish();
    let dialog = unsafe {
        CreateDialogIndirectParamW(instance, template.as_ptr().cast(), owner, Some(dialog_proc), 0)
    };
    if dialog.is_null() {
        return Err(io::Error::last_os_error());
    }
    crate::search::disable_transitions(dialog);
    let create = || -> io::Result<_> {
        create_controls(dialog, instance)?;
        insert_tabs(dialog)?;
        for id in [FILTERS, DIRECTORY] {
            crate::search::attach_edit_word_erase(item(dialog, id))?;
        }
        let editor = Editor::create(dialog, instance)?;
        unsafe { ShowWindow(editor.hwnd(), SW_HIDE) };
        let panel = Panel::create(owner, ResultKind::Files)?;
        Ok(Box::new(SearchWindow {
            panel,
            state: RefCell::new(DialogState {
                editor,
                scan: None,
                stopping: None,
                results: Vec::new(),
                view: Rows::default(),
                files: None,
                want_file_groups: false,
                history: file_search_history::History::load().unwrap_or_default(),
                projects: false,
                pending: None,
                recorded: false,
                previous: Vec::new(),
                groups: Groups::default(),
                incoming: None,
            }),
        }))
    };
    let state = match create() {
        Ok(state) => state,
        Err(error) => {
            unsafe { DestroyWindow(dialog) };
            return Err(error);
        }
    };
    unsafe {
        SetWindowLongPtrW(dialog, GWLP_USERDATA, Box::into_raw(state) as _);
        SetWindowTextW(dialog, w!("Find in Files"));
        CheckDlgButton(dialog, RECURSIVE.into(), BST_CHECKED);
        CheckDlgButton(
            dialog,
            FIND_SAVED.into(),
            if result_groups_ui::find_saved_only() {
                BST_CHECKED
            } else {
                BST_UNCHECKED
            },
        );
        SendMessageW(dialog, DM_SETDEFID, IDOK as usize, 0);
    }
    set_text(dialog, FILTERS, "*.*");
    set_text(
        dialog,
        STATUS,
        "Separate filters with spaces. Prefix exclusions with !.",
    );
    set_searching(dialog, false, false);
    if let Some(window) = search_window(dialog) {
        window.state.borrow().update_refinement_actions(dialog);
    }
    update_scope(dialog, None, [false; 3]);
    active_directory_tooltip(dialog, instance);
    crate::dark_mode::style_dialog(dialog);
    Ok(dialog)
}

fn active_directory_tooltip(dialog: HWND, instance: HINSTANCE) {
    let tooltip = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            TOOLTIPS_CLASSW,
            std::ptr::null(),
            WS_POPUP,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            dialog,
            null_mut(),
            instance,
            null_mut(),
        )
    };
    if !tooltip.is_null() {
        let tool = TTTOOLINFOW {
            cbSize: mem::size_of::<TTTOOLINFOW>() as u32,
            uFlags: TTF_IDISHWND | TTF_SUBCLASS,
            hwnd: dialog,
            uId: item(dialog, USE_ACTIVE_DIRECTORY) as usize,
            lpszText: tr_w(w!("Fill directory field based on active document")).cast_mut(),
            ..Default::default()
        };
        if send(tooltip, TTM_ADDTOOLW, 0, (&raw const tool) as isize) == 0 {
            unsafe { DestroyWindow(tooltip) };
        }
    }
}

fn create_controls(dialog: HWND, instance: HINSTANCE) -> io::Result<()> {
    let label = w!("STATIC");
    let edit = w!("EDIT");
    let combo = w!("COMBOBOX");
    let history_input = WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWN as u32 | CBS_AUTOHSCROLL as u32;
    let button = w!("BUTTON");
    let input = WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32;
    let check = WS_TABSTOP | BS_AUTOCHECKBOX as u32;
    // The tabs on top, then the columns of the Find dialog (`search::grid`): fields on the
    // left, options under them and the action column on the right. The project panel
    // choices take the directory row when searching projects.
    use crate::search::grid::{ACTION, FIELD, LABEL, LEFT_WIDTH, OPTIONS, OPTION_WIDTH, WIDTH};
    let [action, action_width] = ACTION;
    let [field, field_width] = FIELD;
    let [first, second, third] = OPTIONS;
    let full = i32::from(WIDTH) - 16;
    let small = 22;
    let use_active = field + field_width - small;
    let browse = use_active - 4 - small;
    let mut controls = [
        (SEARCH_TABS, WC_TABCONTROLW, w!(""), WS_TABSTOP | WS_GROUP, [8, 6, full, 16]),
        (0, label, w!("Find what:"), 0, [LABEL[0], 10, LABEL[1], 10]),
        (TERM, edit, w!(""), input, [field, 8, field_width, 14]),
        (0, label, w!("Replace with:"), 0, [LABEL[0], 28, LABEL[1], 10]),
        (REPLACEMENT, edit, w!(""), input, [field, 26, field_width, 14]),
        (0, label, w!("Filters:"), 0, [LABEL[0], 46, LABEL[1], 10]),
        (FILTERS, combo, w!(""), history_input, [field, 44, field_width, 86]),
        (DIRECTORY_LABEL, label, w!("Directory:"), 0, [LABEL[0], 64, LABEL[1], 10]),
        (DIRECTORY, combo, w!(""), history_input, [field, 62, browse - 4 - field, 86]),
        (BROWSE, button, w!("..."), WS_TABSTOP, [browse, 62, small, 14]),
        (USE_ACTIVE_DIRECTORY, button, w!("<<"), WS_TABSTOP, [use_active, 62, small, 14]),
        (PROJECT_FIRST, button, w!("Project Panel 1"), check, [first, 63, OPTION_WIDTH, 12]),
        (PROJECT_FIRST + 1, button, w!("Project Panel 2"), check, [second, 63, OPTION_WIDTH, 12]),
        (PROJECT_FIRST + 2, button, w!("Project Panel 3"), check, [third, 63, OPTION_WIDTH, 12]),
        (RECURSIVE, button, w!("Include &subfolders"), check, [first, 82, OPTION_WIDTH, 12]),
        (MATCH_CASE, button, w!("Match &case"), check, [second, 82, OPTION_WIDTH, 12]),
        (REGEX, button, w!("Regular e&xpression"), check, [third, 82, OPTION_WIDTH, 12]),
        (WHOLE_WORD, button, w!("Whole word"), check, [first, 96, OPTION_WIDTH, 12]),
        (EXTENDED, button, w!("Extended"), check, [second, 96, OPTION_WIDTH, 12]),
        (DOT_MATCHES_NEWLINE, button, w!(". matches newline"), check, [third, 96, OPTION_WIDTH, 12]),
        (HIDDEN_DIRECTORIES, button, w!("Hidden folders"), check, [action, 96, action_width, 12]),
        (IDOK as u16, button, w!("&Find All"), WS_TABSTOP | BS_DEFPUSHBUTTON as u32, [action, 8, action_width, 14]),
        (REPLACE, button, w!("&Replace in Files"), WS_TABSTOP, [action, 26, action_width, 14]),
        (STOP, button, w!("&Stop"), WS_TABSTOP, [action, 44, action_width, 14]),
        (IDCANCEL as u16, button, w!("Close"), WS_TABSTOP, [action, 62, action_width, 14]),
        (FIND_SAVED, button, w!("Search and replace in sa&ved file contents only"), check, [first, 110, LEFT_WIDTH, 12]),
        (STATUS, label, w!(""), 0, [8, 126, full, 18]),
    ];
    for (_, _, _, _, rect) in &mut controls[1..] {
        rect[1] += TABS_HEIGHT;
    }
    crate::dialog_layout::add_controls(dialog, instance, &controls)
}

fn insert_tabs(dialog: HWND) -> io::Result<()> {
    let tabs = item(dialog, SEARCH_TABS);
    for (index, title) in [w!("Find"), w!("Replace"), w!("Find in Files"), w!("Mark")]
        .into_iter()
        .enumerate()
    {
        let item = TCITEMW { mask: TCIF_TEXT, pszText: tr_w(title).cast_mut(), ..Default::default() };
        if send(tabs, TCM_INSERTITEMW, index, &raw const item as isize) < 0 {
            return Err(io::Error::other("Could not create the search tabs."));
        }
    }
    send(tabs, TCM_SETCURSEL, FILES_TAB, 0);
    Ok(())
}

/// The command for the owner when a tab other than this dialog's is chosen. Not while a
/// search runs: the dialog stays, with its own tab chosen again.
fn chosen_tab(dialog: HWND, searching: bool) -> Option<u16> {
    let tabs = item(dialog, SEARCH_TABS);
    let command = match send(tabs, TCM_GETCURSEL, 0, 0) {
        0 => SWITCH_TO_FIND,
        1 => SWITCH_TO_REPLACE,
        3 => SWITCH_TO_MARK,
        _ => return None,
    };
    send(tabs, TCM_SETCURSEL, FILES_TAB, 0);
    if searching {
        set_text(dialog, STATUS, "Stop the search before switching tabs.");
        return None;
    }
    Some(command)
}

unsafe extern "system" fn dialog_proc(
    dialog: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    if message == WM_NCDESTROY {
        let state = unsafe { GetWindowLongPtrW(dialog, GWLP_USERDATA) } as *mut SearchWindow;
        unsafe {
            SetWindowLongPtrW(dialog, GWLP_USERDATA, 0);
            if !state.is_null() {
                DestroyWindow((*state).panel.hwnd());
                drop(Box::from_raw(state));
            }
        }
        return 0;
    }
    let state = dialog_state(dialog);
    if state.is_null() {
        return 0;
    }
    if message == WM_TIMER && wparam == TIMER {
        unsafe { SendMessageW(GetWindow(dialog, GW_OWNER), PUMP_MESSAGE, 0, 0) };
        return 1;
    }
    let Ok(mut state) = (unsafe { &*state }).try_borrow_mut() else {
        return 0;
    };
    if message == WM_NOTIFY
        && let Some(notification) = unsafe { (lparam as *const NMHDR).as_ref() }
        && notification.idFrom == usize::from(SEARCH_TABS)
        && notification.code == TCN_SELCHANGE
    {
        if let Some(command) = chosen_tab(dialog, state.busy() || state.recorded) {
            unsafe { PostMessageW(GetWindow(dialog, GW_OWNER), WM_COMMAND, command.into(), 0) };
        }
        return 1;
    }
    let command = wparam as u16;
    if message == WM_CLOSE || (message == WM_COMMAND && command == IDCANCEL as u16) {
        if state.pending.take().is_some() {
            set_searching(dialog, false, false);
        }
        state.stop(dialog, "Stopped");
        unsafe { ShowWindow(dialog, SW_HIDE) };
        return 1;
    }
    if message == WM_COMMAND {
        if state.recorded && command != STOP {
            return 1;
        }
        match command {
            FIND_SAVED => {
                if let Err(error) =
                    result_groups_ui::set_find_saved_only(checked(dialog, FIND_SAVED))
                {
                    unsafe {
                        CheckDlgButton(
                            dialog,
                            FIND_SAVED.into(),
                            if result_groups_ui::find_saved_only() {
                                BST_CHECKED
                            } else {
                                BST_UNCHECKED
                            },
                        );
                    }
                    set_text(dialog, STATUS, error.to_string());
                }
                return 1;
            }
            USE_ACTIVE_DIRECTORY => {
                if !state.busy() && !state.projects {
                    unsafe {
                        PostMessageW(
                            GetWindow(dialog, GW_OWNER),
                            WM_COMMAND,
                            usize::from(USE_ACTIVE_DIRECTORY),
                            0,
                        )
                    };
                }
                return 1;
            }
            BROWSE => {
                match crate::workspace::Workspace::pick_folder(dialog) {
                    Ok(Some(path)) => set_text(dialog, DIRECTORY, path.as_os_str()),
                    Ok(None) => {}
                    Err(error) => set_text(dialog, STATUS, error.to_string()),
                }
                return 1;
            }
            id if (PROJECT_FIRST..PROJECT_FIRST + 3).contains(&id) => {
                let panels = std::array::from_fn(|index| {
                    let panel = PROJECT_FIRST + index as u16;
                    if unsafe { IsWindowEnabled(item(dialog, panel)) } != 0 {
                        checked(dialog, panel)
                    } else {
                        state.history.projects[index]
                    }
                });
                if let Err(error) = state.history.remember_projects(panels) {
                    set_text(dialog, STATUS, error.to_string());
                }
                if !state.busy() {
                    set_searching(dialog, false, false);
                }
                return 1;
            }
            id if (id == IDOK as u16 || id == REPLACE)
                && state.scan.is_none()
                && state.pending.is_none()
                && state.stopping.is_none() =>
            {
                match request_from_dialog(dialog, state.projects, id == REPLACE) {
                    Ok(search) => state.pending = Some(search),
                    Err(error) => {
                        set_text(dialog, STATUS, error.to_string());
                        return 1;
                    }
                }
                if unsafe { PostMessageW(GetWindow(dialog, GW_OWNER), PUMP_MESSAGE, 0, 0) } == 0 {
                    state.pending = None;
                    set_text(dialog, STATUS, io::Error::last_os_error().to_string());
                } else {
                    set_searching(dialog, true, false);
                }
                return 1;
            }
            STOP => {
                if state.pending.take().is_some() {
                    set_searching(dialog, false, false);
                }
                state.stop(dialog, "Stopped");
                return 1;
            }
            _ => {}
        }
    }
    0
}

fn update_scope(dialog: HWND, available: Option<[bool; 3]>, selected: [bool; 3]) {
    let projects = available.is_some();
    unsafe {
        SetWindowTextW(
            dialog,
            tr_w(if projects {
                w!("Find in Projects")
            } else {
                w!("Find in Files")
            }),
        );
        SetDlgItemTextW(
            dialog,
            REPLACE.into(),
            tr_w(if projects {
                w!("&Replace in Projects")
            } else {
                w!("&Replace in Files")
            }),
        );
        let tab = TCITEMW {
            mask: TCIF_TEXT,
            pszText: tr_w(if projects { w!("Find in Projects") } else { w!("Find in Files") }).cast_mut(),
            ..Default::default()
        };
        SendMessageW(item(dialog, SEARCH_TABS), TCM_SETITEMW, FILES_TAB, &raw const tab as isize);
        for id in [
            DIRECTORY_LABEL,
            DIRECTORY,
            BROWSE,
            USE_ACTIVE_DIRECTORY,
            RECURSIVE,
            HIDDEN_DIRECTORIES,
        ] {
            ShowWindow(item(dialog, id), if projects { SW_HIDE } else { SW_SHOWNA });
        }
        for (index, enabled) in available.unwrap_or_default().into_iter().enumerate() {
            let id = PROJECT_FIRST + index as u16;
            ShowWindow(item(dialog, id), if projects { SW_SHOWNA } else { SW_HIDE });
            EnableWindow(item(dialog, id), i32::from(enabled));
            CheckDlgButton(
                dialog,
                id.into(),
                if enabled && selected[index] {
                    BST_CHECKED
                } else {
                    0
                },
            );
        }
    }
    set_searching(dialog, false, false);
}

fn confirm_replace(
    dialog: HWND,
    search: &MacroSearch,
    scope: &SearchScope,
    saved_only: bool,
) -> bool {
    let filters = search
        .file
        .as_ref()
        .map_or("", |file| file.filters.as_str());
    let (affected, title) = match scope {
        SearchScope::Folder(folder) => {
            let recursive = match (folder.recursive, folder.hidden) {
                (false, _) => "this folder only",
                (true, false) => "including visible subfolders",
                (true, true) => "including hidden subfolders",
            };
            (
                format!("{} ({})", folder.directory.display(), tr(recursive)),
                w!("Replace in Files"),
            )
        }
        SearchScope::Projects(paths) => {
            let panels = MACRO_PROJECT_PANELS
                .into_iter()
                .enumerate()
                .filter(|(_, bit)| search.options.has(*bit))
                .map(|(index, _)| tr(&format!("Project Panel {}", index + 1)).into_owned())
                .collect::<Vec<_>>()
                .join(", ");
            (
                tr(&format!(
                    "{panels} ({} workspace entries before filtering)",
                    paths.len()
                ))
                .into_owned(),
                w!("Replace in Projects"),
            )
        }
        SearchScope::Refinement(_) => return false,
    };
    let contents = if saved_only {
        "Use saved file contents."
    } else {
        "Include and save changes from open documents."
    };
    let message = wide(format!(
        "Replace matches in files and save the changes?\n\n{affected}\nFilters: {filters}\n{contents}"
    ));
    unsafe {
        crate::confirmation::message_box(
            dialog,
            message.as_ptr(),
            title,
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
        ) == IDYES
    }
}

fn dialog_state(dialog: HWND) -> *mut RefCell<DialogState> {
    search_window(dialog).map_or(null_mut(), |window| {
        std::ptr::from_ref(&window.state).cast_mut()
    })
}

fn search_window(dialog: HWND) -> Option<&'static SearchWindow> {
    let window = unsafe { GetWindowLongPtrW(dialog, GWLP_USERDATA) } as *const SearchWindow;
    // The native dialog owns this allocation and all callers use its GUI thread.
    unsafe { window.as_ref() }
}

fn set_searching(dialog: HWND, searching: bool, stopping: bool) {
    let can_search = !searching
        && !stopping
        && unsafe {
            GetWindowLongPtrW(item(dialog, PROJECT_FIRST), GWL_STYLE) as u32 & WS_VISIBLE == 0
                || (PROJECT_FIRST..PROJECT_FIRST + 3).any(|id| checked(dialog, id))
        };
    unsafe {
        EnableWindow(item(dialog, IDOK as u16), i32::from(can_search));
        EnableWindow(item(dialog, REPLACE), i32::from(can_search));
        EnableWindow(item(dialog, FIND_SAVED), i32::from(!searching && !stopping));
        EnableWindow(
            item(dialog, USE_ACTIVE_DIRECTORY),
            i32::from(!searching && !stopping),
        );
        EnableWindow(item(dialog, STOP), i32::from(searching));
    }
}

fn item(dialog: HWND, id: u16) -> HWND {
    if matches!(id, RESULTS | REFINE_FILE_RESULTS | BACK_FILE_RESULTS) {
        return search_window(dialog).map_or(null_mut(), |window| unsafe {
            GetDlgItem(window.panel.hwnd(), id.into())
        });
    }
    unsafe { GetDlgItem(dialog, id.into()) }
}

fn checked(dialog: HWND, id: u16) -> bool {
    unsafe { IsDlgButtonChecked(dialog, id.into()) == BST_CHECKED }
}

fn read_text(dialog: HWND, id: u16) -> Vec<u16> {
    let input = item(dialog, id);
    let length = unsafe { GetWindowTextLengthW(input) };
    let mut text = vec![0; length as usize + 1];
    let written = unsafe { GetWindowTextW(input, text.as_mut_ptr(), length + 1) };
    text.truncate(written as usize);
    text
}

fn set_path_history(
    dialog: HWND,
    history: &file_search_history::History,
    folder: &OsStr,
    filter: &OsStr,
) {
    for (id, selected) in [(DIRECTORY, folder), (FILTERS, filter)] {
        let field = item(dialog, id);
        send(field, CB_RESETCONTENT, 0, 0);
        let values: Vec<_> = if id == DIRECTORY {
            history.paths().collect()
        } else {
            history
                .filters
                .iter()
                .map(|filter| OsString::from(filter.as_str()))
                .collect()
        };
        for entry in values {
            let units = wide(&entry);
            send(field, CB_ADDSTRING, 0, units.as_ptr() as isize);
        }
        set_text(dialog, id, selected);
    }
}

fn set_text(dialog: HWND, id: u16, text: impl AsRef<OsStr>) {
    let text = match text.as_ref().to_str() {
        Some(status) if id == STATUS => wide(tr(status).as_ref()),
        _ => wide(text),
    };
    unsafe {
        SetDlgItemTextW(dialog, id.into(), text.as_ptr());
        if id == STATUS
            && let Some(window) = search_window(dialog)
        {
            SetDlgItemTextW(window.panel.hwnd(), id.into(), text.as_ptr());
        }
    }
}

fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}

fn send(window: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    // All pointer parameters are consumed synchronously on this GUI thread.
    unsafe { SendMessageW(window, message, wparam, lparam) }
}

