// Rust port of Scintilla's ContractionState.h/.cxx: visibility of lines for folding and
// wrapping.
// Copyright 1998-2007 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// The original instantiates the class for 32-bit and 64-bit lines; this port always uses
// `isize`. While every document line is one display line ("one to one") nothing is
// stored per line; the first fold, hide, height or fold text materializes the data.

#![allow(dead_code, reason = "stage 3 document layer is not wired into the product yet")]

use super::partitioning::Partitioning;
use super::run_styles::RunStyles;
use super::sparse_vector::SparseVector;

/// Per-line data that exists once lines stop mapping one to one onto display lines.
/// Each structure has one element per document line.
#[derive(Debug)]
struct LineData {
    visible: RunStyles<isize, i8>,
    expanded: RunStyles<isize, i8>,
    heights: RunStyles<isize, i32>,
    fold_display_texts: SparseVector<Option<Box<[u8]>>>,
    /// Display line where each document line starts.
    display_lines: Partitioning<isize>,
}

impl LineData {
    fn new() -> Self {
        Self {
            visible: RunStyles::new(),
            expanded: RunStyles::new(),
            heights: RunStyles::new(),
            fold_display_texts: SparseVector::new(),
            display_lines: Partitioning::new(4),
        }
    }

    fn lines_in_doc(&self) -> isize {
        self.display_lines.partitions() - 1
    }

    fn lines_displayed(&self) -> isize {
        self.display_lines.position_from_partition(self.lines_in_doc())
    }

    fn display_from_doc(&self, line_doc: isize) -> isize {
        self.display_lines.position_from_partition(line_doc.min(self.display_lines.partitions()))
    }

    fn visible(&self, line_doc: isize) -> bool {
        line_doc >= self.visible.length() || self.visible.value_at(line_doc) == 1
    }

    fn insert_line(&mut self, line_doc: isize) {
        self.visible.insert_space(line_doc, 1);
        self.visible.set_value_at(line_doc, 1);
        self.expanded.insert_space(line_doc, 1);
        self.expanded.set_value_at(line_doc, 1);
        self.heights.insert_space(line_doc, 1);
        self.heights.set_value_at(line_doc, 1);
        self.fold_display_texts.insert_space(line_doc, 1);
        self.fold_display_texts.set_value_at(line_doc, None);
        let line_display = self.display_from_doc(line_doc);
        self.display_lines.insert_partition(line_doc, line_display);
        self.display_lines.insert_text(line_doc, 1);
    }

    fn delete_line(&mut self, line_doc: isize) {
        if self.visible(line_doc) {
            let height = self.heights.value_at(line_doc) as isize;
            self.display_lines.insert_text(line_doc, -height);
        }
        self.display_lines.remove_partition(line_doc);
        self.visible.delete_range(line_doc, 1);
        self.expanded.delete_range(line_doc, 1);
        self.heights.delete_range(line_doc, 1);
        // Cannot fail: it fails only for the end partition, which no position inside
        // the range maps to.
        let deleted = self.fold_display_texts.delete_position(line_doc);
        debug_assert!(deleted.is_ok());
    }
}

fn until_nul(text: &[u8]) -> &[u8] {
    text.iter().position(|&byte| byte == 0).map_or(text, |end| &text[..end])
}

/// Mapping between document lines and display lines.
#[derive(Debug)]
pub(crate) struct ContractionState {
    data: Option<Box<LineData>>,
    /// Document line count while there is no per-line data.
    lines_in_document: isize,
}

impl Default for ContractionState {
    fn default() -> Self {
        Self::new()
    }
}

impl ContractionState {
    pub(crate) fn new() -> Self {
        Self { data: None, lines_in_document: 1 }
    }

    fn ensure_data(&mut self) -> &mut LineData {
        if self.data.is_none() {
            let mut data = Box::new(LineData::new());
            for line in 0..self.lines_in_document {
                data.insert_line(line);
            }
            self.data = Some(data);
        }
        self.data.as_deref_mut().expect("contraction data was just created")
    }

    pub(crate) fn clear(&mut self) {
        self.data = None;
        self.lines_in_document = 1;
    }

    pub(crate) fn lines_in_doc(&self) -> isize {
        self.data.as_ref().map_or(self.lines_in_document, |data| data.lines_in_doc())
    }

    pub(crate) fn lines_displayed(&self) -> isize {
        self.data.as_ref().map_or(self.lines_in_document, |data| data.lines_displayed())
    }

    pub(crate) fn display_from_doc(&self, line_doc: isize) -> isize {
        match &self.data {
            None => line_doc.min(self.lines_in_document),
            Some(data) => data.display_from_doc(line_doc),
        }
    }

    pub(crate) fn display_from_doc_sub(&self, line_doc: isize, line_sub: isize) -> isize {
        self.display_from_doc(line_doc) + line_sub.min(self.height(line_doc) as isize - 1)
    }

    pub(crate) fn display_last_from_doc(&self, line_doc: isize) -> isize {
        self.display_from_doc(line_doc) + self.height(line_doc) as isize - 1
    }

    pub(crate) fn doc_from_display(&self, line_display: isize) -> isize {
        let Some(data) = &self.data else { return line_display };
        if line_display < 0 {
            return 0;
        }
        let lines_displayed = data.lines_displayed();
        data.display_lines.partition_from_position(line_display.min(lines_displayed))
    }

    pub(crate) fn insert_lines(&mut self, line_doc: isize, line_count: isize) {
        match &mut self.data {
            None => self.lines_in_document += line_count,
            Some(data) => {
                for line in 0..line_count {
                    data.insert_line(line_doc + line);
                }
            }
        }
    }

    pub(crate) fn delete_lines(&mut self, line_doc: isize, line_count: isize) {
        match &mut self.data {
            None => self.lines_in_document -= line_count,
            Some(data) => {
                for _ in 0..line_count {
                    data.delete_line(line_doc);
                }
            }
        }
    }

    pub(crate) fn visible(&self, line_doc: isize) -> bool {
        self.data.as_ref().is_none_or(|data| data.visible(line_doc))
    }

    /// Shows or hides an inclusive range of lines; returns whether any line changed.
    pub(crate) fn set_visible(&mut self, line_doc_start: isize, line_doc_end: isize, is_visible: bool) -> bool {
        if self.data.is_none() && is_visible {
            return false;
        }
        let data = self.ensure_data();
        if line_doc_start > line_doc_end || line_doc_start < 0 || line_doc_end >= data.lines_in_doc() {
            return false;
        }
        let mut changed = false;
        for line in line_doc_start..=line_doc_end {
            if data.visible(line) != is_visible {
                changed = true;
                let height = data.heights.value_at(line) as isize;
                data.display_lines.insert_text(line, if is_visible { height } else { -height });
            }
        }
        if changed {
            data.visible.fill_range(line_doc_start, i8::from(is_visible), line_doc_end - line_doc_start + 1);
        }
        changed
    }

    pub(crate) fn hidden_lines(&self) -> bool {
        self.data.as_ref().is_some_and(|data| !data.visible.all_same_as(1))
    }

    /// Text shown after a folded line. Always `None` before the per-line data exists;
    /// the original dereferences a null pointer in that state.
    pub(crate) fn fold_display_text(&self, line_doc: isize) -> Option<&[u8]> {
        self.data.as_ref().and_then(|data| data.fold_display_texts.value_at(line_doc).as_deref())
    }

    /// Sets the fold text of a line; the text ends at the first NUL byte and an empty
    /// text clears it. Returns whether anything may have changed.
    pub(crate) fn set_fold_display_text(&mut self, line_doc: isize, text: Option<&[u8]>) -> bool {
        let data = self.ensure_data();
        let text = text.map(until_nul);
        let current = data.fold_display_texts.value_at(line_doc).as_deref();
        if current.is_none() || text.is_none() || text != current {
            let value = text.filter(|text| !text.is_empty()).map(Box::from);
            data.fold_display_texts.set_value_at(line_doc, value);
            return true;
        }
        false
    }

    pub(crate) fn expanded(&self, line_doc: isize) -> bool {
        self.data.as_ref().is_none_or(|data| data.expanded.value_at(line_doc) == 1)
    }

    pub(crate) fn set_expanded(&mut self, line_doc: isize, is_expanded: bool) -> bool {
        if self.data.is_none() && is_expanded {
            return false;
        }
        let data = self.ensure_data();
        if is_expanded != (data.expanded.value_at(line_doc) == 1) {
            data.expanded.set_value_at(line_doc, i8::from(is_expanded));
            return true;
        }
        false
    }

    pub(crate) fn expand_all(&mut self) -> bool {
        let Some(data) = &mut self.data else { return false };
        let lines = data.expanded.length();
        data.expanded.fill_range(0, 1, lines).changed
    }

    /// First contracted line at or after `line_doc_start`, or -1.
    pub(crate) fn contracted_next(&self, line_doc_start: isize) -> isize {
        let Some(data) = &self.data else { return -1 };
        if data.expanded.value_at(line_doc_start) == 0 {
            return line_doc_start;
        }
        let next_change = data.expanded.end_run(line_doc_start);
        if next_change < data.lines_in_doc() { next_change } else { -1 }
    }

    pub(crate) fn height(&self, line_doc: isize) -> i32 {
        self.data.as_ref().map_or(1, |data| data.heights.value_at(line_doc))
    }

    /// Sets the number of display lines needed for a line; returns whether it changed.
    pub(crate) fn set_height(&mut self, line_doc: isize, height: i32) -> bool {
        if self.data.is_none() && height == 1 {
            return false;
        }
        if line_doc >= self.lines_in_doc() {
            return false;
        }
        let data = self.ensure_data();
        let current = data.heights.value_at(line_doc);
        if current == height {
            return false;
        }
        if data.visible(line_doc) {
            data.display_lines.insert_text(line_doc, (height - current) as isize);
        }
        data.heights.set_value_at(line_doc, height);
        true
    }

    pub(crate) fn show_all(&mut self) {
        let lines = self.lines_in_doc();
        self.clear();
        self.lines_in_document = lines;
    }
}
