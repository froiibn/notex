use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::{io, mem, ops::Range, ptr};

use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::result_file_fold::{FileView, VisibleRow};
use super::result_file_fold_render as file_render;
use super::result_file_fold_selection::{Anchors, logical_selection};
use super::result_groups::{Groups, Size, Snapshot};
use super::result_groups_ui;
use super::result_line_rows::Rows;
use super::result_listbox;
use super::result_mark_ui;
use super::result_match_marks::Preview;
use super::result_removal::Removal;
use super::result_selection::{self, Selection};
use super::results_dock::Dock;
use super::results_panel::{Kind, Panel};
use super::saved_result_source::Snapshot as SavedMatchSnapshot;
use super::{BACK_DOCUMENT_RESULTS, REFINE_DOCUMENT_RESULTS, send, set_text};
use crate::dpi::Metrics;

pub(super) const STATUS: u16 = 601;
pub(super) const RESULTS: u16 = 602;
const MAX_PREVIOUS_RESULTS: usize = 8;
const MAX_PREVIOUS_LABEL_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone)]
pub struct DocumentMatch {
    pub buffer_id: usize,
    pub range: Range<usize>,
    pub(super) line: usize,
    pub(super) signature: u64,
    pub(super) source_path: Option<Rc<Path>>,
    pub(super) reopen: Option<Rc<SavedMatchSnapshot>>,
    pub(super) refined_source: Option<super::ContentFingerprint>,
}

impl DocumentMatch {
    pub(crate) fn is_refined(&self) -> bool {
        self.refined_source.is_some()
    }

    pub(crate) fn verify_refined(&self, editor: HWND) -> bool {
        let length = super::length(editor);
        self.refined_source
            .is_some_and(|source| source.matches(editor, length))
            && super::valid_document_match(editor, self, length)
    }

    pub(crate) fn reopen_snapshot(&self) -> Option<(&Path, &SavedMatchSnapshot)> {
        self.source_path.as_deref().zip(self.reopen.as_deref())
    }
}

pub(super) struct MatchRow {
    pub(super) location: DocumentMatch,
    pub(super) label: String,
    pub(super) source_label_len: usize,
    pub(super) line_number: result_listbox::LineNumber,
    pub(super) copy_line: String,
    pub(super) preview: Option<Preview>,
}

impl MatchRow {
    fn file_render(&self) -> file_render::Match<'_> {
        file_render::Match {
            source: self.location.source_path.as_deref().map_or_else(
                || OsStr::new(&self.label[..self.source_label_len]),
                Path::as_os_str,
            ),
            label: &self.label,
            line_number: self.line_number,
            copy_line: &self.copy_line,
            preview: self.preview,
            range: &self.location.range,
        }
    }
}

#[derive(Default)]
struct ResultSet {
    rows: Vec<MatchRow>,
    view: Rows,
    files: Option<FileView>,
    status: String,
    selected: Selection,
}

impl ResultSet {
    fn visible_count(&self) -> usize {
        self.files
            .as_ref()
            .map_or(self.view.row_count(), FileView::row_count)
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

    fn file_key(&self, row: usize) -> usize {
        self.rows[self.view.first_occurrence(row).expect("logical result row")]
            .location
            .buffer_id
    }

    fn file_view(&self, folded: &HashSet<usize>) -> FileView {
        FileView::new(
            self.view.row_count(),
            |left, right| self.file_key(left) == self.file_key(right),
            |row| folded.contains(&self.file_key(row)),
        )
    }
}

struct DocumentGroup {
    current: ResultSet,
    previous: Vec<ResultSet>,
}

impl DocumentGroup {
    fn snapshot(self) -> Snapshot<Self> {
        let mut size = Size::default();
        for set in std::iter::once(&self.current).chain(&self.previous) {
            size.rows += set.rows.len();
            size.bytes += set.status.capacity() + set.rows.capacity() * mem::size_of::<MatchRow>();
            size.bytes += set.selected.storage_bytes();
            size.bytes +=
                set.view.storage_bytes() + set.files.as_ref().map_or(0, FileView::storage_bytes);
            let mut paths = HashSet::new();
            let mut snapshots = HashSet::new();
            size.bytes += set
                .rows
                .iter()
                .map(|row| {
                    let path_bytes = row
                        .location
                        .source_path
                        .as_deref()
                        .filter(|path| paths.insert(*path))
                        .map_or(0, |path| {
                            path.as_os_str().len() + mem::size_of::<[usize; 2]>()
                        });
                    let snapshot_bytes = row
                        .location
                        .reopen
                        .as_ref()
                        .filter(|snapshot| snapshots.insert(Rc::as_ptr(snapshot)))
                        .map_or(0, |snapshot| snapshot.storage_bytes());
                    row.label.capacity() + row.copy_line.capacity() + path_bytes + snapshot_bytes
                })
                .sum::<usize>();
        }
        Snapshot { value: self, size }
    }
}

#[derive(Default)]
pub(super) struct SearchResults {
    panel: Option<Panel>,
    dock: Option<Dock>,
    current: ResultSet,
    previous: Vec<ResultSet>,
    groups: Groups<DocumentGroup>,
}

impl SearchResults {
    pub(super) fn ensure_dock(&mut self, owner: HWND) -> io::Result<()> {
        if self.dock.is_none() {
            self.dock = Some(Dock::create(owner)?);
        }
        Ok(())
    }

    pub(super) fn layout(
        &self,
        content: RECT,
        status: i32,
        metrics: &Metrics,
        available: bool,
        files: Option<&Panel>,
    ) -> RECT {
        let Some(dock) = &self.dock else {
            return content;
        };
        let document = self.panel.as_ref();
        let active = [document, files]
            .into_iter()
            .flatten()
            .filter(|panel| panel.order() > 0)
            .max_by_key(|panel| panel.order());
        let visible = available && active.is_some_and(Panel::visible);
        let layout = dock.layout(content, status, metrics.dpi(), visible);
        for (panel, other) in [(document, files), (files, document)] {
            if let Some(panel) = panel {
                panel.set_alternate_available(other.is_some_and(|other| other.order() != 0));
                let bounds = layout
                    .filter(|_| active.is_some_and(|active| ptr::eq(active, panel)))
                    .map(|layout| layout.panel);
                panel.layout(bounds, metrics);
            }
        }
        layout.map_or(content, |layout| layout.content)
    }

    pub(super) fn toggle_focus(&self, editor: HWND) {
        if let Some(panel) = &self.panel {
            panel.toggle_focus(editor);
        }
    }

    pub(super) fn activate(&self) {
        if let Some(panel) = &self.panel
            && panel.order() != 0
        {
            panel.promote(true);
        }
    }

    pub(super) fn hide(&self, origin: HWND, editor: HWND, files: Option<&Panel>) -> bool {
        if let Some(panel) = [self.panel.as_ref(), files]
            .into_iter()
            .flatten()
            .find(|panel| panel.hwnd() == origin)
        {
            panel.hide(editor);
            return true;
        }
        false
    }

    pub(super) fn resize(&self, divider_top: i32) -> bool {
        self.dock
            .as_ref()
            .is_some_and(|dock| dock.resize(divider_top))
    }

    pub(super) fn save_size(&self) -> io::Result<()> {
        self.dock.as_ref().map_or(Ok(()), Dock::save)
    }

    pub(super) fn preview_size(&self, divider_top: i32) -> bool {
        self.dock
            .as_ref()
            .is_some_and(|dock| dock.preview(divider_top))
    }

    pub(super) fn cancel_resize(&self) -> bool {
        self.dock.as_ref().is_some_and(Dock::cancel_resize)
    }

    pub(super) fn dialog(&self) -> HWND {
        self.panel.as_ref().map_or(ptr::null_mut(), Panel::dialog)
    }

    pub(super) fn owns_panel(&self, window: HWND) -> bool {
        self.panel
            .as_ref()
            .is_some_and(|panel| panel.hwnd() == window)
    }

    pub(super) fn report_stale_match(&self, refined: bool) {
        if let Some(panel) = &self.panel {
            let message = if refined {
                "The source for this refined result is unavailable or has changed."
            } else {
                "The saved source for this result is unavailable or has changed."
            };
            set_text(panel.hwnd(), STATUS, message);
        }
    }

    pub(super) fn selected(&mut self) -> Option<DocumentMatch> {
        let native = self.selection().primary_or_caret()?;
        let row = self.current.logical_match(native)?;
        let click = result_mark_ui::take_click(self.list()).filter(|click| click.row == native);
        let occurrence = click
            .and_then(|click| {
                self.current
                    .view
                    .open_at(row, click.occurrence.unwrap_or_default())
            })
            .or_else(|| self.current.view.open(row))?;
        self.current
            .rows
            .get(occurrence)
            .map(|row| row.location.clone())
    }

    pub(super) fn step_match(&mut self, backward: bool) -> Option<DocumentMatch> {
        let list = self.list();
        let anchor = result_listbox::navigation_anchor(list);
        if let Some(click) = result_mark_ui::take_click(list)
            && matches!(anchor, Some(result_listbox::NavigationAnchor::Selected(row)) if row == click.row)
            && let Some(logical) = self.current.logical_match(click.row)
        {
            let _ = self
                .current
                .view
                .open_at(logical, click.occurrence.unwrap_or_default());
        }
        let hit = file_render::navigate(
            self.current.files.as_ref(),
            &mut self.current.view,
            anchor,
            backward,
        )?;
        let reveal = self
            .current
            .files
            .as_mut()
            .is_some_and(|files| files.reveal_match(hit.row));
        let selected = self
            .current
            .files
            .as_ref()
            .and_then(|files| files.visible_for(hit.row))
            .unwrap_or(hit.row);
        if reveal && let Some(panel) = &self.panel {
            self.current.selected = Selection::one(selected);
            display(panel.hwnd(), &self.current, !self.previous.is_empty()).ok()?;
        } else {
            result_listbox::restore(
                list,
                &Selection::one(selected),
                self.current.visible_count(),
            );
        }
        self.current
            .rows
            .get(hit.occurrence)
            .map(|row| row.location.clone())
    }

    fn selection(&self) -> Selection {
        result_listbox::selection(self.list())
    }

    fn list(&self) -> HWND {
        self.panel.as_ref().map_or(ptr::null_mut(), |panel| unsafe {
            GetDlgItem(panel.hwnd(), i32::from(RESULTS))
        })
    }

    pub(super) fn selected_text(&self, whole_rows: bool) -> String {
        let summary = !whole_rows && self.panel.as_ref().is_some_and(Panel::body_folded);
        let selection = if summary {
            Selection::default()
        } else {
            self.selection()
        };
        if whole_rows && let Some(files) = &self.current.files {
            return file_render::copy_text(
                self.list(),
                &selection,
                files,
                &self.current.view,
                &self.current.rows,
                MatchRow::file_render,
            );
        }
        let selection = if whole_rows {
            selection
        } else {
            selection.with_caret_fallback()
        };
        let selection = logical_selection(
            self.current.files.as_ref(),
            &selection,
            self.current.view.row_count(),
            true,
        );
        let rows =
            result_selection::copy_row_indices(&selection, self.current.view.row_count(), summary)
                .filter_map(|index| self.current.view.first_occurrence(index))
                .filter_map(|index| self.current.rows.get(index));
        if whole_rows {
            result_selection::join_rows(rows.map(|row| row.label.as_str()))
        } else {
            result_selection::unique_lines(rows.map(|row| {
                (
                    (row.location.buffer_id, row.location.line),
                    row.copy_line.as_str(),
                )
            }))
        }
    }

    pub(super) fn selected_paths(&self) -> Vec<PathBuf> {
        logical_selection(
            self.current.files.as_ref(),
            &self.selection().with_caret_fallback(),
            self.current.view.row_count(),
            false,
        )
        .rows()
        .iter()
        .filter_map(|&index| self.current.view.first_occurrence(index))
        .filter_map(|index| {
            self.current
                .rows
                .get(index)?
                .location
                .source_path
                .as_deref()
        })
        .map(Path::to_path_buf)
        .collect()
    }

    pub(super) fn rows(&self) -> &[MatchRow] {
        &self.current.rows
    }

    pub(super) fn result_list(&self) -> Option<crate::results_navigation::List> {
        let panel = self.panel.as_ref()?;
        crate::results_navigation::List::new(panel.hwnd(), RESULTS, panel.order())
    }

    pub(super) fn show(
        &mut self,
        owner: HWND,
        rows: Vec<MatchRow>,
        status: &str,
        title: String,
    ) -> io::Result<()> {
        self.show_set(owner, rows, status, Some(title))
    }

    pub(super) fn show_refinement(
        &mut self,
        owner: HWND,
        rows: Vec<MatchRow>,
        status: &str,
    ) -> io::Result<()> {
        self.show_set(owner, rows, status, None)
    }

    fn show_set(
        &mut self,
        owner: HWND,
        rows: Vec<MatchRow>,
        status: &str,
        title: Option<String>,
    ) -> io::Result<()> {
        self.ensure_dock(owner)?;
        if self.panel.is_none() {
            self.panel = Some(Panel::create(owner, Kind::Document)?);
        }
        let panel = self.panel.as_ref().expect("document result panel");
        let mut view = Rows::from_hits(
            &rows,
            result_groups_ui::one_result_per_line(),
            |left, right| {
                left.location.buffer_id == right.location.buffer_id
                    && left.location.line == right.location.line
                    && left
                        .preview
                        .is_none_or(|first| first.can_share(right.preview, &right.location.range))
            },
        );
        let selected = if rows.is_empty() {
            Selection::default()
        } else {
            let _ = view.open(0);
            Selection::one(0)
        };
        let mut set = ResultSet {
            rows,
            view,
            files: None,
            status: status.to_owned(),
            selected,
        };
        let refinement = title.is_none();
        let show_file_groups = if refinement {
            self.current.files.is_some()
        } else {
            result_groups_ui::show_file_groups()
        };
        if show_file_groups && !set.rows.is_empty() {
            let files = set.file_view(&HashSet::new());
            set.selected =
                Anchors::capture(None, &set.selected).restore(Some(&files), set.view.row_count());
            set.files = Some(files);
        }
        let selected = self.selection();
        display(panel.hwnd(), &set, refinement)?;
        panel.unfold_results();
        let mut previous = mem::replace(&mut self.current, set);
        previous.selected = selected;
        if refinement {
            self.previous.push(previous);
            while self.previous.len() > 1
                && (self.previous.len() > MAX_PREVIOUS_RESULTS
                    || self
                        .previous
                        .iter()
                        .flat_map(|set| &set.rows)
                        .map(|row| row.label.len() + row.copy_line.len())
                        .sum::<usize>()
                        > MAX_PREVIOUS_LABEL_BYTES)
            {
                self.previous.remove(0);
            }
        } else if let Some(title) = title {
            let prior = DocumentGroup {
                current: previous,
                previous: mem::take(&mut self.previous),
            };
            let purge = result_groups_ui::purge_enabled();
            if purge {
                self.groups.clear();
            }
            self.groups.complete(title, Some(prior.snapshot()));
            if purge {
                panel.completed(result_groups_ui::DOCUMENT_COMPLETED);
            }
        }
        panel.promote(true);
        panel.sync_groups(&self.groups, false)
    }

    pub(super) fn select_group(&mut self, index: usize) -> io::Result<()> {
        let (Some(panel), Some(group)) = (&self.panel, self.groups.get(index)) else {
            return Ok(());
        };
        let selected = self.selection();
        display(panel.hwnd(), &group.current, !group.previous.is_empty())?;
        self.current.selected = selected;
        let current = DocumentGroup {
            current: mem::take(&mut self.current),
            previous: mem::take(&mut self.previous),
        };
        let group = self
            .groups
            .select(index, current.snapshot())
            .expect("retained document group");
        self.current = group.current;
        self.previous = group.previous;
        panel.promote(true);
        panel.sync_groups(&self.groups, false)
    }

    pub(super) fn remove_group(&mut self) -> io::Result<()> {
        let Some(panel) = &self.panel else {
            return Ok(());
        };
        if self.groups.active().is_none() {
            return Ok(());
        }
        let Some(next) = self.groups.next_after_removal() else {
            return self.clear_groups(true);
        };
        let group = self.groups.get(next).expect("retained document group");
        display(panel.hwnd(), &group.current, !group.previous.is_empty())?;
        let group = self
            .groups
            .remove_active()
            .expect("retained document group");
        self.current = group.current;
        self.previous = group.previous;
        panel.promote(true);
        panel.sync_groups(&self.groups, false)
    }

    pub(super) fn clear_groups(&mut self, keep_panel: bool) -> io::Result<()> {
        self.groups.clear();
        self.current = ResultSet::default();
        self.previous.clear();
        if let Some(panel) = &self.panel {
            panel.reset(keep_panel);
            display(panel.hwnd(), &self.current, false)?;
            panel.sync_groups(&self.groups, false)?;
        }
        Ok(())
    }

    pub(super) fn toggle_file_groups(&mut self, selected_file: bool) -> io::Result<()> {
        let Some(panel) = &self.panel else {
            return Ok(());
        };
        let selection = self.selection();
        let anchors = if !selected_file && let Some(files) = &self.current.files {
            Anchors::capture_for_flat(files, &selection, self.current.view.cursor_row())
        } else {
            Anchors::capture(self.current.files.as_ref(), &selection)
        };
        if selected_file {
            let Some((files, selected)) = self
                .current
                .files
                .as_mut()
                .zip(selection.primary_or_caret())
            else {
                return Ok(());
            };
            if !files.toggle_header(selected) {
                return Ok(());
            }
        } else if self.current.files.is_some() {
            self.current.files = None;
        } else if self.current.rows.is_empty() {
            return Ok(());
        } else {
            self.current.files = Some(self.current.file_view(&HashSet::new()));
        }
        self.current.selected =
            anchors.restore(self.current.files.as_ref(), self.current.view.row_count());
        display(panel.hwnd(), &self.current, !self.previous.is_empty())?;
        if !selected_file {
            result_groups_ui::set_show_file_groups(self.current.files.is_some())?;
        }
        Ok(())
    }

    pub(super) fn set_all_folds(&mut self, folded: bool) -> io::Result<()> {
        let Some(panel) = &self.panel else {
            return Ok(());
        };
        if let Some(files) = &mut self.current.files {
            let list = unsafe { GetDlgItem(panel.hwnd(), i32::from(RESULTS)) };
            let anchors = Anchors::capture(Some(files), &result_listbox::selection(list));
            if files.set_all(folded) {
                self.current.selected = anchors.restore(Some(files), self.current.view.row_count());
                display(panel.hwnd(), &self.current, !self.previous.is_empty())?;
            }
        }
        panel.set_body_folded(folded);
        Ok(())
    }

    pub(super) fn remove_selected(&mut self) -> io::Result<()> {
        let Some(panel) = &self.panel else {
            return Ok(());
        };
        let selection = logical_selection(
            self.current.files.as_ref(),
            &self.selection().with_caret_fallback(),
            self.current.view.row_count(),
            true,
        );
        let Some(removal) = Removal::from_selection(&selection, self.current.view.row_count())
        else {
            return Ok(());
        };
        let folded = self.current.files.as_ref().map(|files| {
            files
                .folded_sources()
                .map(|row| self.current.file_key(row))
                .collect::<HashSet<_>>()
        });
        if !self
            .current
            .view
            .remove(&mut self.current.rows, removal.indices())
        {
            return Err(io::Error::other(
                "Could not remove inconsistent search results.",
            ));
        }
        self.current.selected = removal.selection();
        let dialog = panel.hwnd();
        if let Some(folded) = folded {
            self.current.files = Some(self.current.file_view(&folded));
            self.current.selected = Anchors::capture(None, &self.current.selected)
                .restore(self.current.files.as_ref(), self.current.view.row_count());
            return display(dialog, &self.current, !self.previous.is_empty());
        }
        let list = unsafe { GetDlgItem(dialog, i32::from(RESULTS)) };
        let count = self.current.view.row_count();
        if result_listbox::remove_rows(list, removal.indices(), count, &self.current.selected) {
            result_actions(dialog, count != 0, !self.previous.is_empty());
        } else {
            display(dialog, &self.current, !self.previous.is_empty())?;
        }
        Ok(())
    }

    pub(super) fn back(&mut self) -> io::Result<()> {
        if let (Some(set), Some(panel)) = (self.previous.last(), &self.panel) {
            display(panel.hwnd(), set, self.previous.len() > 1)?;
            self.current = self.previous.pop().expect("previous result set");
            panel.promote(true);
        }
        Ok(())
    }
}

fn display(dialog: HWND, set: &ResultSet, can_go_back: bool) -> io::Result<()> {
    let list = unsafe { GetDlgItem(dialog, i32::from(RESULTS)) };
    send(list, WM_SETREDRAW, 0, 0);
    result_listbox::clear(list);
    let result = (|| {
        if let Err(error) = file_render::append(
            list,
            &set.rows,
            &set.view,
            set.files.as_ref(),
            MatchRow::file_render,
        ) {
            result_listbox::clear(list);
            return Err(error);
        }
        result_listbox::restore(list, &set.selected, set.visible_count());
        Ok(())
    })();
    send(list, WM_SETREDRAW, 1, 0);
    unsafe { InvalidateRect(list, std::ptr::null(), 1) };
    result?;
    set_text(dialog, STATUS, &set.status);
    result_actions(dialog, !set.rows.is_empty(), can_go_back);
    Ok(())
}

fn result_actions(dialog: HWND, have_results: bool, can_go_back: bool) {
    unsafe {
        for (id, enabled) in [
            (IDOK, have_results),
            (i32::from(REFINE_DOCUMENT_RESULTS), have_results),
            (i32::from(BACK_DOCUMENT_RESULTS), can_go_back),
        ] {
            EnableWindow(GetDlgItem(dialog, id), i32::from(enabled));
        }
    }
}
