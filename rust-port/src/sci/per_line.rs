// Rust port of Scintilla's PerLine.h/.cxx: data associated with each line of the document.
// Copyright 1998-2009 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// Lines are `isize` (Sci::Line). Where the original indexes outside its storage (undefined
// behaviour that the document never triggers, for example removing line 0), this port
// leaves the data unchanged instead.

#![allow(dead_code, reason = "stage 3 document layer is not wired into the product yet")]

use super::cell_buffer::PerLine;
use super::split_vector::SplitVector;

/// Fold level values from Scintilla's `FoldLevel` enumeration.
pub(crate) const FOLD_LEVEL_BASE: i32 = 0x400;
pub(crate) const FOLD_LEVEL_WHITE_FLAG: i32 = 0x1000;
pub(crate) const FOLD_LEVEL_HEADER_FLAG: i32 = 0x2000;
pub(crate) const FOLD_LEVEL_NUMBER_MASK: i32 = 0x0FFF;

/// Annotation style value meaning that the annotation has one style per byte.
pub(crate) const ANNOTATION_INDIVIDUAL_STYLES: i32 = 0x100;

/// The element at `line`, or `None` outside the vector, where the original would
/// index outside its storage.
fn slot_mut<T: Default>(vector: &mut SplitVector<T>, line: isize) -> Option<&mut T> {
    if line < 0 || line >= vector.length() {
        return None;
    }
    Some(vector.get_mut(line))
}

/// A marker handle and the marker number it displays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MarkerHandleNumber {
    pub(crate) handle: i32,
    pub(crate) number: i32,
}

/// The markers on one line, most recently added first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct MarkerHandleSet {
    list: Vec<MarkerHandleNumber>,
}

impl MarkerHandleSet {
    pub(crate) fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Bit set of the marker numbers on the line.
    pub(crate) fn mark_value(&self) -> i32 {
        self.list.iter().fold(0u32, |mask, mhn| mask | 1u32.wrapping_shl(mhn.number as u32)) as i32
    }

    pub(crate) fn contains(&self, handle: i32) -> bool {
        self.list.iter().any(|mhn| mhn.handle == handle)
    }

    pub(crate) fn insert_handle(&mut self, handle: i32, marker_num: i32) -> bool {
        self.list.insert(0, MarkerHandleNumber { handle, number: marker_num });
        true
    }

    pub(crate) fn remove_handle(&mut self, handle: i32) {
        self.list.retain(|mhn| mhn.handle != handle);
    }

    /// Removes the first marker with this number, or every one when `all`.
    pub(crate) fn remove_number(&mut self, marker_num: i32, all: bool) -> bool {
        let mut performed_deletion = false;
        self.list.retain(|mhn| {
            if (all || !performed_deletion) && mhn.number == marker_num {
                performed_deletion = true;
                false
            } else {
                true
            }
        });
        performed_deletion
    }

    /// Moves every marker of `other` in front of this set's markers.
    pub(crate) fn combine_with(&mut self, other: &mut MarkerHandleSet) {
        let mut combined = std::mem::take(&mut other.list);
        combined.append(&mut self.list);
        self.list = combined;
    }

    pub(crate) fn marker_handle_number(&self, which: i32) -> Option<&MarkerHandleNumber> {
        usize::try_from(which).ok().and_then(|which| self.list.get(which))
    }
}

/// Markers of every line. Storage is allocated by the first `add_mark`.
#[derive(Debug, Default)]
pub(crate) struct LineMarkers {
    markers: SplitVector<Option<Box<MarkerHandleSet>>>,
    /// Handles are allocated sequentially and never reused.
    handle_current: i32,
}

impl PerLine for LineMarkers {
    fn init(&mut self) {
        self.markers.delete_all();
    }

    fn insert_line(&mut self, line: isize) {
        if self.markers.length() > 0 {
            self.markers.insert(line, None);
        }
    }

    fn insert_lines(&mut self, line: isize, lines: isize) {
        if self.markers.length() > 0 {
            self.markers.insert_empty(line, lines);
        }
    }

    fn remove_line(&mut self, line: isize) {
        // Retain the markers from the deleted line by merging them into the previous line.
        if self.markers.length() > 0 {
            if line > 0 {
                self.merge_markers(line - 1);
            }
            self.markers.delete(line);
        }
    }
}

impl LineMarkers {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    fn set(&self, line: isize) -> Option<&MarkerHandleSet> {
        self.markers.value_at(line).as_deref()
    }

    pub(crate) fn mark_value(&self, line: isize) -> i32 {
        self.set(line).map_or(0, MarkerHandleSet::mark_value)
    }

    pub(crate) fn marker_next(&self, line_start: isize, mask: i32) -> isize {
        (line_start.max(0)..self.markers.length())
            .find(|&line| self.set(line).is_some_and(|set| set.mark_value() & mask != 0))
            .unwrap_or(-1)
    }

    pub(crate) fn add_mark(&mut self, line: isize, marker_num: i32, lines: isize) -> i32 {
        self.handle_current = self.handle_current.wrapping_add(1);
        if self.markers.length() == 0 {
            // No existing markers so allocate one element per line.
            self.markers.insert_empty(0, lines);
        }
        let Some(slot) = slot_mut(&mut self.markers, line) else { return -1 };
        slot.get_or_insert_with(Box::default).insert_handle(self.handle_current, marker_num);
        self.handle_current
    }

    /// Moves the markers of `line + 1` onto `line`.
    pub(crate) fn merge_markers(&mut self, line: isize) {
        if line < 0 || line + 1 >= self.markers.length() {
            return;
        }
        if let Some(mut next) = slot_mut(&mut self.markers, line + 1).and_then(Option::take)
            && let Some(slot) = slot_mut(&mut self.markers, line)
        {
            slot.get_or_insert_with(Box::default).combine_with(&mut next);
        }
    }

    pub(crate) fn delete_mark(&mut self, line: isize, marker_num: i32, all: bool) -> bool {
        let Some(slot) = slot_mut(&mut self.markers, line) else { return false };
        let Some(set) = slot.as_mut() else { return false };
        if marker_num == -1 {
            *slot = None;
            return true;
        }
        let some_changes = set.remove_number(marker_num, all);
        if set.is_empty() {
            *slot = None;
        }
        some_changes
    }

    pub(crate) fn delete_mark_from_handle(&mut self, marker_handle: i32) {
        let line = self.line_from_handle(marker_handle);
        if let Some(slot) = slot_mut(&mut self.markers, line)
            && let Some(set) = slot.as_mut()
        {
            set.remove_handle(marker_handle);
            if set.is_empty() {
                *slot = None;
            }
        }
    }

    pub(crate) fn line_from_handle(&self, marker_handle: i32) -> isize {
        (0..self.markers.length())
            .find(|&line| self.set(line).is_some_and(|set| set.contains(marker_handle)))
            .unwrap_or(-1)
    }

    pub(crate) fn handle_from_line(&self, line: isize, which: i32) -> i32 {
        self.set(line).and_then(|set| set.marker_handle_number(which)).map_or(-1, |mhn| mhn.handle)
    }

    pub(crate) fn number_from_line(&self, line: isize, which: i32) -> i32 {
        self.set(line).and_then(|set| set.marker_handle_number(which)).map_or(-1, |mhn| mhn.number)
    }
}

pub(crate) const fn level_number_part(level: i32) -> i32 {
    level & FOLD_LEVEL_NUMBER_MASK
}

pub(crate) const fn level_is_header(level: i32) -> bool {
    level & FOLD_LEVEL_HEADER_FLAG != 0
}

pub(crate) const fn level_is_whitespace(level: i32) -> bool {
    level & FOLD_LEVEL_WHITE_FLAG != 0
}

/// Fold levels. Storage is allocated by the first `set_level` with one extra line.
#[derive(Debug, Default)]
pub(crate) struct LineLevels {
    levels: SplitVector<i32>,
}

impl PerLine for LineLevels {
    fn init(&mut self) {
        self.levels.delete_all();
    }

    fn insert_line(&mut self, line: isize) {
        if self.levels.length() > 0 {
            let level = self.inherited_level(line);
            self.levels.insert(line, level);
        }
    }

    fn insert_lines(&mut self, line: isize, lines: isize) {
        if self.levels.length() > 0 {
            let level = self.inherited_level(line);
            self.levels.insert_value(line, lines, level);
        }
    }

    fn remove_line(&mut self, line: isize) {
        if self.levels.length() > 0 {
            // Move up following lines but merge the header flag from this line into the
            // line before to avoid a temporary disappearance causing expansion.
            let first_header = *self.levels.value_at(line) & FOLD_LEVEL_HEADER_FLAG;
            self.levels.delete(line);
            let last_line = line == self.levels.length() - 1;
            if (last_line || line > 0)
                && let Some(previous) = slot_mut(&mut self.levels, line - 1)
            {
                if last_line {
                    // The last line loses the header flag.
                    *previous &= !FOLD_LEVEL_HEADER_FLAG;
                } else {
                    *previous |= first_header;
                }
            }
        }
    }
}

impl LineLevels {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    fn inherited_level(&self, line: isize) -> i32 {
        if line < self.levels.length() { *self.levels.value_at(line) } else { FOLD_LEVEL_BASE }
    }

    /// Appends base levels up to `size_new` lines.
    pub(crate) fn expand_levels(&mut self, size_new: isize) {
        let length = self.levels.length();
        self.levels.insert_value(length, size_new - length, FOLD_LEVEL_BASE);
    }

    pub(crate) fn clear_levels(&mut self) {
        self.levels.delete_all();
    }

    /// Sets the level of `line` in a document of `lines` lines and returns the previous
    /// level, or `level` when the line is outside the document.
    pub(crate) fn set_level(&mut self, line: isize, level: i32, lines: isize) -> i32 {
        let mut previous = level;
        if line >= 0 && line < lines {
            if self.levels.length() == 0 {
                self.expand_levels(lines + 1);
            }
            if let Some(slot) = slot_mut(&mut self.levels, line) {
                previous = std::mem::replace(slot, level);
            }
        }
        previous
    }

    pub(crate) fn level(&self, line: isize) -> i32 {
        if line >= 0 && line < self.levels.length() { *self.levels.value_at(line) } else { FOLD_LEVEL_BASE }
    }

    pub(crate) fn fold_level(&self, line: isize) -> i32 {
        self.level(line)
    }

    pub(crate) fn fold_parent(&self, line: isize) -> isize {
        let level = level_number_part(self.fold_level(line));
        (0..line)
            .rev()
            .find(|&look| {
                let level_try = self.fold_level(look);
                level_is_header(level_try) && level_number_part(level_try) < level
            })
            .unwrap_or(-1)
    }
}

/// Lexer line states. Reading a line state extends the storage, as in the original.
#[derive(Debug, Default)]
pub(crate) struct LineState {
    line_states: SplitVector<i32>,
}

impl PerLine for LineState {
    fn init(&mut self) {
        self.line_states.delete_all();
    }

    fn insert_line(&mut self, line: isize) {
        if self.line_states.length() > 0 {
            self.line_states.ensure_length(line);
            let value = self.inherited_state(line);
            self.line_states.insert(line, value);
        }
    }

    fn insert_lines(&mut self, line: isize, lines: isize) {
        if self.line_states.length() > 0 {
            self.line_states.ensure_length(line);
            let value = self.inherited_state(line);
            self.line_states.insert_value(line, lines, value);
        }
    }

    fn remove_line(&mut self, line: isize) {
        if self.line_states.length() > line {
            self.line_states.delete(line);
        }
    }
}

impl LineState {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    fn inherited_state(&self, line: isize) -> i32 {
        if line < self.line_states.length() { *self.line_states.value_at(line) } else { 0 }
    }

    pub(crate) fn set_line_state(&mut self, line: isize, state: i32, lines: isize) -> i32 {
        let mut state_old = state;
        if line >= 0 && line < lines {
            self.line_states.ensure_length(lines + 1);
            if let Some(slot) = slot_mut(&mut self.line_states, line) {
                state_old = std::mem::replace(slot, state);
            }
        }
        state_old
    }

    pub(crate) fn line_state(&mut self, line: isize) -> i32 {
        if line < 0 {
            return 0;
        }
        self.line_states.ensure_length(line + 1);
        *self.line_states.value_at(line)
    }

    pub(crate) fn max_line_state(&self) -> isize {
        self.line_states.length()
    }
}

/// One line's annotation: the original allocates a header (style, lines, length), the
/// text and, when allocated for individual styles, one style byte per text byte.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Annotation {
    /// Stored as a 16-bit value like the original header, so larger styles wrap.
    style: i16,
    /// Number of text lines, also 16-bit.
    lines: i16,
    text: Box<[u8]>,
    /// Present when the allocation includes a style per byte. It survives a later change
    /// to a single style, as the original's allocation does.
    styles: Option<Box<[u8]>>,
}

impl Annotation {
    fn new(text: &[u8], style: i32) -> Self {
        Self {
            style: style as i16,
            lines: 0,
            text: text.into(),
            styles: (style == ANNOTATION_INDIVIDUAL_STYLES).then(|| vec![0; text.len()].into()),
        }
    }

    fn multiple_styles(&self) -> bool {
        i32::from(self.style) == ANNOTATION_INDIVIDUAL_STYLES
    }
}

fn until_nul(text: &[u8]) -> &[u8] {
    text.iter().position(|&byte| byte == 0).map_or(text, |end| &text[..end])
}

fn number_lines(text: &[u8]) -> usize {
    text.iter().filter(|&&byte| byte == b'\n').count() + 1
}

/// Annotations shown below lines, with one style or a style per byte.
#[derive(Debug, Default)]
pub(crate) struct LineAnnotation {
    annotations: SplitVector<Option<Box<Annotation>>>,
}

impl PerLine for LineAnnotation {
    fn init(&mut self) {
        self.clear_all();
    }

    fn insert_line(&mut self, line: isize) {
        if self.annotations.length() > 0 {
            self.annotations.ensure_length(line);
            self.annotations.insert(line, None);
        }
    }

    fn insert_lines(&mut self, line: isize, lines: isize) {
        if self.annotations.length() > 0 {
            self.annotations.ensure_length(line);
            self.annotations.insert_empty(line, lines);
        }
    }

    /// Removing a line drops the annotation of the line before it, as in the original.
    fn remove_line(&mut self, line: isize) {
        if self.annotations.length() > 0 && line > 0 && line <= self.annotations.length() {
            self.annotations.delete(line - 1);
        }
    }
}

impl LineAnnotation {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    fn annotation(&self, line: isize) -> Option<&Annotation> {
        self.annotations.value_at(line).as_deref()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.annotations.length() == 0
    }

    pub(crate) fn multiple_styles(&self, line: isize) -> bool {
        self.annotation(line).is_some_and(Annotation::multiple_styles)
    }

    pub(crate) fn style(&self, line: isize) -> i32 {
        self.annotation(line).map_or(0, |annotation| i32::from(annotation.style))
    }

    /// The annotation text, present (possibly empty) once a text or style was set.
    pub(crate) fn text(&self, line: isize) -> Option<&[u8]> {
        self.annotation(line).map(|annotation| &*annotation.text)
    }

    /// One style per text byte, present when the annotation uses individual styles.
    pub(crate) fn styles(&self, line: isize) -> Option<&[u8]> {
        self.annotation(line).filter(|annotation| annotation.multiple_styles()).and_then(|annotation| annotation.styles.as_deref())
    }

    /// Sets the text of `line`, which ends at the first NUL byte like the original's C
    /// string. The style is kept and individual styles are reset to 0. `None` removes
    /// the annotation.
    pub(crate) fn set_text(&mut self, line: isize, text: Option<&[u8]>) {
        match text {
            Some(text) if line >= 0 => {
                let text = until_nul(text);
                self.annotations.ensure_length(line + 1);
                let style = self.style(line);
                let mut annotation = Annotation::new(text, style);
                annotation.lines = number_lines(text) as i16;
                self.annotations.set_value_at(line, Some(Box::new(annotation)));
            }
            _ => {
                if let Some(slot) = slot_mut(&mut self.annotations, line) {
                    *slot = None;
                }
            }
        }
    }

    pub(crate) fn clear_all(&mut self) {
        self.annotations.delete_all();
    }

    pub(crate) fn set_style(&mut self, line: isize, style: i32) {
        self.annotations.ensure_length(line + 1);
        let Some(slot) = slot_mut(&mut self.annotations, line) else { return };
        let annotation = slot.get_or_insert_with(|| Box::new(Annotation::new(&[], style)));
        annotation.style = style as i16;
        if annotation.multiple_styles() && annotation.styles.is_none() {
            // The original reads and writes past its allocation here; give the text
            // a zeroed style array instead.
            annotation.styles = Some(vec![0; annotation.text.len()].into());
        }
    }

    /// Gives `line` one style per text byte, copied from the start of `styles`.
    pub(crate) fn set_styles(&mut self, line: isize, styles: &[u8]) {
        if line < 0 {
            return;
        }
        self.annotations.ensure_length(line + 1);
        let Some(slot) = slot_mut(&mut self.annotations, line) else { return };
        let annotation = slot.get_or_insert_with(|| Box::new(Annotation::new(&[], ANNOTATION_INDIVIDUAL_STYLES)));
        if !annotation.multiple_styles() || annotation.styles.is_none() {
            // Reallocated with room for styles: the previous styles do not carry over.
            annotation.styles = Some(vec![0; annotation.text.len()].into());
        }
        annotation.style = ANNOTATION_INDIVIDUAL_STYLES as i16;
        if let Some(target) = annotation.styles.as_deref_mut() {
            let count = target.len().min(styles.len());
            target[..count].copy_from_slice(&styles[..count]);
        }
    }

    pub(crate) fn length(&self, line: isize) -> i32 {
        self.annotation(line).map_or(0, |annotation| annotation.text.len() as i32)
    }

    pub(crate) fn lines(&self, line: isize) -> i32 {
        self.annotation(line).map_or(0, |annotation| i32::from(annotation.lines))
    }
}

/// Explicit tab stops of each line, kept sorted without duplicates.
#[derive(Debug, Default)]
pub(crate) struct LineTabstops {
    tabstops: SplitVector<Option<Vec<i32>>>,
}

impl PerLine for LineTabstops {
    fn init(&mut self) {
        self.tabstops.delete_all();
    }

    fn insert_line(&mut self, line: isize) {
        if self.tabstops.length() > 0 {
            self.tabstops.ensure_length(line);
            self.tabstops.insert(line, None);
        }
    }

    fn insert_lines(&mut self, line: isize, lines: isize) {
        if self.tabstops.length() > 0 {
            self.tabstops.ensure_length(line);
            self.tabstops.insert_empty(line, lines);
        }
    }

    fn remove_line(&mut self, line: isize) {
        if self.tabstops.length() > line {
            self.tabstops.delete(line);
        }
    }
}

impl LineTabstops {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Empties the line's list; returns whether the line had one (even an empty one).
    pub(crate) fn clear_tabstops(&mut self, line: isize) -> bool {
        match slot_mut(&mut self.tabstops, line).and_then(Option::as_mut) {
            Some(list) => {
                list.clear();
                true
            }
            None => false,
        }
    }

    pub(crate) fn add_tabstop(&mut self, line: isize, x: i32) -> bool {
        self.tabstops.ensure_length(line + 1);
        let Some(slot) = slot_mut(&mut self.tabstops, line) else { return false };
        let list = slot.get_or_insert_with(Vec::new);
        match list.binary_search(&x) {
            Ok(_) => false,
            Err(index) => {
                list.insert(index, x);
                true
            }
        }
    }

    pub(crate) fn next_tabstop(&self, line: isize, x: i32) -> i32 {
        self.tabstops.value_at(line).as_ref().and_then(|list| list.iter().copied().find(|&stop| stop > x)).unwrap_or(0)
    }
}
