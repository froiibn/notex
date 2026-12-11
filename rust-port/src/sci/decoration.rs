// Rust port of Scintilla's Decoration.h/.cxx: visual elements (indicators) added over text.
// Copyright 1998-2007 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// The original instantiates both classes for 32-bit and 64-bit positions; this port always
// uses `isize`, which holds every value either form can.

#![allow(dead_code, reason = "stage 3 document layer is not wired into the product yet")]

use super::interim_vectors::{FillResult, RunStyles};

/// First indicator owned by the container rather than the lexer (`IndicatorNumbers::Container`).
pub(crate) const INDICATOR_CONTAINER: i32 = 8;
/// First indicator reserved for input methods (`IndicatorNumbers::Ime`).
pub(crate) const INDICATOR_IME: i32 = 32;

/// The values of one indicator over the whole document.
#[derive(Debug, Clone)]
pub(crate) struct Decoration {
    indicator: i32,
    rs: RunStyles<i32>,
}

impl Decoration {
    pub(crate) fn new(indicator: i32) -> Self {
        Self { indicator, rs: RunStyles::new() }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.rs.runs() == 1 && self.rs.all_same_as(0)
    }

    pub(crate) fn indicator(&self) -> i32 {
        self.indicator
    }

    pub(crate) fn length(&self) -> isize {
        self.rs.length()
    }

    pub(crate) fn value_at(&self, position: isize) -> i32 {
        self.rs.value_at(position)
    }

    pub(crate) fn start_run(&self, position: isize) -> isize {
        self.rs.start_run(position)
    }

    pub(crate) fn end_run(&self, position: isize) -> isize {
        self.rs.end_run(position)
    }

    pub(crate) fn set_value_at(&mut self, position: isize, value: i32) {
        self.rs.set_value_at(position, value);
    }

    pub(crate) fn insert_space(&mut self, position: isize, insert_length: isize) {
        self.rs.insert_space(position, insert_length);
    }

    pub(crate) fn runs(&self) -> isize {
        self.rs.runs()
    }
}

/// Every non-empty indicator of a document, ordered by indicator number.
#[derive(Debug, Clone)]
pub(crate) struct DecorationList {
    current_indicator: i32,
    current_value: i32,
    length_document: isize,
    decorations: Vec<Decoration>,
    click_notified: bool,
}

impl Default for DecorationList {
    fn default() -> Self {
        Self::new()
    }
}

impl DecorationList {
    pub(crate) fn new() -> Self {
        Self { current_indicator: 0, current_value: 1, length_document: 0, decorations: Vec::new(), click_notified: false }
    }

    /// The decorations in indicator order.
    pub(crate) fn view(&self) -> &[Decoration] {
        &self.decorations
    }

    fn index_of(&self, indicator: i32) -> Option<usize> {
        self.decorations.iter().position(|deco| deco.indicator == indicator)
    }

    fn decoration(&self, indicator: i32) -> Option<&Decoration> {
        self.index_of(indicator).map(|index| &self.decorations[index])
    }

    fn create(&mut self, indicator: i32, length: isize) -> usize {
        self.current_indicator = indicator;
        let mut deco = Decoration::new(indicator);
        deco.rs.insert_space(0, length);
        let index = self.decorations.partition_point(|existing| existing.indicator < indicator);
        self.decorations.insert(index, deco);
        index
    }

    fn delete(&mut self, indicator: i32) {
        self.decorations.retain(|deco| deco.indicator != indicator);
    }

    fn delete_any_empty(&mut self) {
        if self.length_document == 0 {
            self.decorations.clear();
        } else {
            self.decorations.retain(|deco| !deco.is_empty());
        }
    }

    pub(crate) fn set_current_indicator(&mut self, indicator: i32) {
        self.current_indicator = indicator;
        self.current_value = 1;
    }

    pub(crate) fn current_indicator(&self) -> i32 {
        self.current_indicator
    }

    pub(crate) fn set_current_value(&mut self, value: i32) {
        self.current_value = if value != 0 { value } else { 1 };
    }

    pub(crate) fn current_value(&self) -> i32 {
        self.current_value
    }

    /// Fills a range of the current indicator; `changed` is true if some values may
    /// have changed. An indicator left without values is removed.
    pub(crate) fn fill_range(&mut self, position: isize, value: i32, fill_length: isize) -> FillResult {
        let index = match self.index_of(self.current_indicator) {
            Some(index) => index,
            None => self.create(self.current_indicator, self.length_document),
        };
        let result = self.decorations[index].rs.fill_range(position, value, fill_length);
        if self.decorations[index].is_empty() {
            self.delete(self.current_indicator);
        }
        result
    }

    pub(crate) fn insert_space(&mut self, position: isize, insert_length: isize) {
        let at_end = position == self.length_document;
        self.length_document += insert_length;
        for deco in &mut self.decorations {
            deco.rs.insert_space(position, insert_length);
            if at_end {
                deco.rs.fill_range(position, 0, insert_length);
            }
        }
    }

    pub(crate) fn delete_range(&mut self, position: isize, delete_length: isize) {
        self.length_document -= delete_length;
        for deco in &mut self.decorations {
            deco.rs.delete_range(position, delete_length);
        }
        self.delete_any_empty();
    }

    /// Removes the indicators below `INDICATOR_CONTAINER`, which belong to the lexer.
    pub(crate) fn delete_lexer_decorations(&mut self) {
        self.decorations.retain(|deco| deco.indicator >= INDICATOR_CONTAINER);
    }

    /// Bit set of the indicators below `INDICATOR_IME` that are on at `position`.
    pub(crate) fn all_on_for(&self, position: isize) -> i32 {
        self.decorations
            .iter()
            .filter(|deco| deco.rs.value_at(position) != 0 && deco.indicator < INDICATOR_IME)
            .fold(0u32, |mask, deco| mask | 1u32.wrapping_shl(deco.indicator as u32)) as i32
    }

    pub(crate) fn value_at(&self, indicator: i32, position: isize) -> i32 {
        self.decoration(indicator).map_or(0, |deco| deco.rs.value_at(position))
    }

    pub(crate) fn start(&self, indicator: i32, position: isize) -> isize {
        self.decoration(indicator).map_or(0, |deco| deco.rs.start_run(position))
    }

    pub(crate) fn end(&self, indicator: i32, position: isize) -> isize {
        self.decoration(indicator).map_or(0, |deco| deco.rs.end_run(position))
    }

    pub(crate) fn click_notified(&self) -> bool {
        self.click_notified
    }

    pub(crate) fn set_click_notified(&mut self, notified: bool) {
        self.click_notified = notified;
    }
}
