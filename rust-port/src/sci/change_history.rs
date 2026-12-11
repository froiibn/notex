// Rust port of Scintilla's ChangeHistory.h and ChangeHistory.cxx: manages a
// history of changes in a document.
// Copyright 2022 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file describes the conditions under which this software may be distributed.

use super::run_styles::RunStyles;
use super::sparse_vector::SparseVector;
use super::Position;

pub const CHANGE_ORIGINAL: i32 = 0;
pub const CHANGE_REVERTED_ORIGINAL: i32 = 1;
pub const CHANGE_SAVED: i32 = 2;
pub const CHANGE_MODIFIED: i32 = 3;
pub const CHANGE_REVERTED_TO_CHANGE: i32 = 4;

// As bit flags
pub const BIT_REVERTED_TO_ORIGINAL: u32 = 1;
pub const BIT_SAVED: u32 = 2;
pub const BIT_MODIFIED: u32 = 4;
pub const BIT_REVERTED_TO_MODIFIED: u32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Insertion,
    Deletion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChangeSpan {
    pub start: Position,
    pub length: Position,
    pub edition: i32,
    pub count: i32,
    pub direction: Direction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EditionCount {
    pub edition: i32,
    pub count: i32,
}

/// Ordered from oldest to newest; it is not really a set.
pub type EditionSet = Vec<EditionCount>;
pub type EditionSetOwned = Option<Box<EditionSet>>;

#[derive(Debug, Default)]
pub struct ChangeStack {
    steps: Vec<i32>,
    changes: Vec<ChangeSpan>,
}

impl ChangeStack {
    pub fn clear(&mut self) {
        self.steps.clear();
        self.changes.clear();
    }

    pub fn add_step(&mut self) {
        self.steps.push(0);
    }

    pub fn push_deletion(&mut self, position_deletion: Position, ec: EditionCount) {
        if let Some(step) = self.steps.last_mut() {
            *step += ec.count;
        }
        match self.changes.last_mut() {
            // Equal except for count
            Some(last)
                if last.direction == Direction::Deletion
                    && last.start == position_deletion
                    && last.length == 0
                    && last.edition == ec.edition =>
            {
                last.count += ec.count;
            }
            _ => self.changes.push(ChangeSpan {
                start: position_deletion,
                length: 0,
                edition: ec.edition,
                count: ec.count,
                direction: Direction::Deletion,
            }),
        }
    }

    pub fn push_insertion(&mut self, position_insertion: Position, length: Position, edition: i32) {
        if let Some(step) = self.steps.last_mut() {
            *step += 1;
        }
        self.changes.push(ChangeSpan { start: position_insertion, length, edition, count: 1, direction: Direction::Insertion });
    }

    pub fn pop_step(&mut self) -> i32 {
        self.steps.pop().unwrap_or(0)
    }

    pub fn pop_span(&mut self, max_steps: i32) -> Option<ChangeSpan> {
        let last = self.changes.last_mut()?;
        let mut span = *last;
        let remove = max_steps.min(span.count);
        if span.count == remove {
            self.changes.pop();
        } else {
            last.count -= remove;
            span.count = remove;
        }
        Some(span)
    }

    pub fn set_save_point(&mut self) {
        // Switch changeUnsaved to changeSaved
        for x in &mut self.changes {
            if x.edition == CHANGE_MODIFIED {
                x.edition = CHANGE_SAVED;
            }
        }
    }

    /// Ensure count in steps same as insertions (the original checks in debug builds).
    pub fn check(&self) {
        debug_assert_eq!(self.steps.iter().sum::<i32>(), self.changes.iter().map(|c| c.count).sum::<i32>());
    }
}

// EditionSets have repeat counts on items so push and pop may just manipulate the
// count field or may push/pop items.

fn edition_set_push(set: &mut EditionSet, ec: EditionCount) {
    match set.last_mut() {
        Some(last) if last.edition == ec.edition => last.count += ec.count,
        _ => set.push(ec),
    }
}

fn edition_set_pop(set: &mut EditionSet) {
    if let Some(last) = set.last_mut() {
        if last.count == 1 {
            set.pop();
        } else {
            last.count -= 1;
        }
    }
}

fn edition_set_count(set: &EditionSet) -> i32 {
    set.iter().map(|ec| ec.count).sum()
}

#[derive(Debug, Default)]
pub struct ChangeLog {
    pub change_stack: ChangeStack,
    pub insert_edition: RunStyles<Position, i32>,
    pub delete_edition: SparseVector<EditionSetOwned>,
}

impl ChangeLog {
    fn deletions_mut(&mut self, position: Position) -> Option<&mut EditionSet> {
        self.delete_edition.value_at_mut(position).and_then(|editions| editions.as_deref_mut())
    }

    pub fn clear(&mut self, length: Position) {
        self.change_stack.clear();
        self.insert_edition.delete_all();
        self.delete_edition.delete_all();
        self.insert_space(0, length);
    }

    pub fn insert_space(&mut self, position: Position, insert_length: Position) {
        debug_assert_eq!(self.insert_edition.length(), self.delete_edition.length());
        self.insert_edition.insert_space(position, insert_length);
        self.delete_edition.insert_space(position, insert_length);
    }

    pub fn delete_range(&mut self, position: Position, delete_length: Position) {
        self.insert_edition.delete_range(position, delete_length);
        let saved_editions = self.delete_edition.value_at(position).clone();
        if saved_editions.is_some() {
            self.delete_edition.delete_range(position, delete_length);
            self.delete_edition.set_value_at(position, saved_editions);
        } else {
            self.delete_edition.delete_range(position, delete_length);
        }
        debug_assert_eq!(self.insert_edition.length(), self.delete_edition.length());
    }

    pub fn insert(&mut self, start: Position, length: Position, edition: i32) {
        self.insert_edition.fill_range(start, edition, length);
    }

    pub fn collapse_range(&mut self, position: Position, delete_length: Position) {
        let position_max = position + delete_length;
        let mut position_deletion = position + 1;
        while position_deletion <= position_max {
            if self.delete_edition.value_at(position_deletion).is_some() {
                // Taken out first; the element itself is removed just below.
                let editions = self.delete_edition.value_at_mut(position_deletion).and_then(Option::take);
                for &ec in editions.iter().flat_map(|set| set.iter()) {
                    self.push_deletion_at(position, ec);
                }
                self.delete_edition.set_value_at(position_deletion, None);
            }
            position_deletion = self.delete_edition.position_next(position_deletion);
        }
    }

    pub fn push_deletion_at(&mut self, position: Position, ec: EditionCount) {
        if self.delete_edition.value_at(position).is_none() {
            self.delete_edition.set_value_at(position, Some(Box::default()));
        }
        if let Some(editions) = self.deletions_mut(position) {
            edition_set_push(editions, ec);
        }
    }

    pub fn insert_front_deletion_at(&mut self, position: Position, ec: EditionCount) {
        if self.delete_edition.value_at(position).is_none() {
            self.delete_edition.set_value_at(position, Some(Box::default()));
        }
        if let Some(editions) = self.deletions_mut(position) {
            editions.insert(0, ec);
        }
    }

    /// Save the insert edition range into the undo stack.
    pub fn save_range(&mut self, position: Position, length: Position) {
        self.change_stack.add_step();
        let mut position_insertion = position;
        let edition_start = self.insert_edition.value_at(position_insertion);
        if edition_start == 0 {
            position_insertion = self.insert_edition.end_run(position_insertion);
        }
        let position_max = position + length;
        while position_insertion < position_max {
            let position_end_insertion = self.insert_edition.end_run(position_insertion);
            self.change_stack.push_insertion(
                position_insertion,
                position_end_insertion.min(position_max) - position_insertion,
                self.insert_edition.value_at(position_insertion),
            );
            position_insertion = self.insert_edition.end_run(position_end_insertion);
        }
        let mut position_deletion = position + 1;
        while position_deletion <= position_max {
            if let Some(editions) = self.delete_edition.value_at(position_deletion) {
                for &ec in editions.iter() {
                    self.change_stack.push_deletion(position_deletion, ec);
                }
            }
            position_deletion = self.delete_edition.position_next(position_deletion);
        }
    }

    /// Undo a deletion: `insert_space(position, delete_length)` has just been
    /// performed so the deletions recorded at `position` moved forward by
    /// `delete_length`.
    pub fn pop_deletion(&mut self, position: Position, delete_length: Position) {
        let eso = self.delete_edition.extract(position + delete_length);
        self.delete_edition.set_value_at(position, eso);
        // The original holds a reference to this slot across the loop below; the
        // slot is looked up again instead, which is the same element.
        if let Some(editions) = self.deletions_mut(position) {
            edition_set_pop(editions);
        }
        let inserts = self.change_stack.pop_step();
        let mut i = 0;
        while i < inserts {
            let Some(span) = self.change_stack.pop_span(inserts - i) else {
                break;
            };
            if span.direction == Direction::Insertion {
                debug_assert_eq!(span.count, 1); // Insertions are never compressed
                self.insert_edition.fill_range(span.start, span.edition, span.length);
                i += 1;
            } else {
                if let Some(editions) = self.deletions_mut(position) {
                    debug_assert_eq!(editions.last().map(|ec| ec.edition), Some(span.edition));
                    for _ in 0..span.count {
                        edition_set_pop(editions);
                    }
                }
                // Iterating backwards (pop) through changeStack, reverse order of
                // insertion and original deletion list. Therefore need to insert at
                // front to recreate original order.
                self.insert_front_deletion_at(span.start, EditionCount { edition: span.edition, count: span.count });
                i += span.count;
            }
        }
        if self.delete_edition.value_at(position).as_ref().is_some_and(|editions| editions.is_empty()) {
            self.delete_edition.set_value_at(position, None);
        }
    }

    pub fn save_history_for_delete(&mut self, position: Position, delete_length: Position) {
        debug_assert!(position >= 0);
        debug_assert!(delete_length >= 0);
        debug_assert!(position + delete_length <= self.length());
        self.save_range(position, delete_length);
        self.collapse_range(position, delete_length);
    }

    pub fn delete_range_saving_history(&mut self, position: Position, delete_length: Position) {
        self.save_history_for_delete(position, delete_length);
        self.delete_range(position, delete_length);
    }

    pub fn set_save_point(&mut self) {
        // Switch changeUnsaved to changeSaved
        self.change_stack.set_save_point();

        let length = self.insert_edition.length();

        let mut start_run = 0;
        while start_run < length {
            let end_run = self.insert_edition.end_run(start_run);
            if self.insert_edition.value_at(start_run) == CHANGE_MODIFIED {
                self.insert_edition.fill_range(start_run, CHANGE_SAVED, end_run - start_run);
            }
            start_run = end_run;
        }

        let mut position_deletion = 0;
        while position_deletion <= length {
            if let Some(editions) = self.deletions_mut(position_deletion) {
                for ec in editions.iter_mut() {
                    if ec.edition == CHANGE_MODIFIED {
                        ec.edition = CHANGE_SAVED;
                    }
                }
            }
            position_deletion = self.delete_edition.position_next(position_deletion);
        }
    }

    pub fn length(&self) -> Position {
        self.insert_edition.length()
    }

    pub fn deletion_count(&self, mut start: Position, length: Position) -> usize {
        let end = start + length;
        let mut count = 0;
        while start <= end {
            if let Some(editions) = self.delete_edition.value_at(start) {
                count += edition_set_count(editions) as usize;
            }
            start = self.delete_edition.position_next(start);
        }
        count
    }

    pub fn check(&self) {
        debug_assert_eq!(self.insert_edition.length(), self.delete_edition.length());
        self.change_stack.check();
    }
}

#[derive(Debug)]
pub struct ChangeHistory {
    change_log: ChangeLog,
    change_log_reversions: Option<Box<ChangeLog>>,
    historic_epoch: i32,
}

impl Default for ChangeHistory {
    fn default() -> Self {
        Self::new(0)
    }
}

impl ChangeHistory {
    pub fn new(length: Position) -> Self {
        let mut change_log = ChangeLog::default();
        change_log.clear(length);
        Self { change_log, change_log_reversions: None, historic_epoch: -1 }
    }

    pub fn insert(&mut self, position: Position, insert_length: Position, collecting_undo: bool, before_save: bool) {
        self.check();
        self.change_log.insert_space(position, insert_length);
        let edition = if collecting_undo {
            if before_save { CHANGE_SAVED } else { CHANGE_MODIFIED }
        } else {
            CHANGE_ORIGINAL
        };
        self.change_log.insert(position, insert_length, edition);
        if let Some(reversions) = &mut self.change_log_reversions {
            reversions.insert_space(position, insert_length);
            if before_save {
                reversions.pop_deletion(position, insert_length);
            }
        }
        self.check();
    }

    pub fn delete_range(&mut self, position: Position, delete_length: Position, reverting: bool) {
        self.check();
        debug_assert_eq!(self.deletion_count(position, delete_length - 1), 0);
        self.change_log.delete_range(position, delete_length);
        if let Some(reversions) = &mut self.change_log_reversions {
            reversions.delete_range_saving_history(position, delete_length);
            if reverting {
                reversions.push_deletion_at(position, EditionCount { edition: CHANGE_REVERTED_ORIGINAL, count: 1 });
            }
        }
        self.check();
    }

    pub fn delete_range_saving_history(&mut self, position: Position, delete_length: Position, before_save: bool, is_detached: bool) {
        self.change_log.delete_range_saving_history(position, delete_length);
        self.change_log.push_deletion_at(
            position,
            EditionCount { edition: if before_save { CHANGE_SAVED } else { CHANGE_MODIFIED }, count: 1 },
        );
        if let Some(reversions) = &mut self.change_log_reversions {
            if is_detached {
                reversions.save_history_for_delete(position, delete_length);
            }
            reversions.delete_range(position, delete_length);
        }
        self.check();
    }

    pub fn start_reversion(&mut self) {
        if self.change_log_reversions.is_none() {
            let mut reversions = Box::<ChangeLog>::default();
            reversions.clear(self.change_log.length());
            self.change_log_reversions = Some(reversions);
        }
        self.check();
    }

    pub fn end_reversion(&mut self) {
        self.change_log_reversions = None;
        self.check();
    }

    pub fn set_save_point(&mut self) {
        self.change_log.set_save_point();
        self.end_reversion();
    }

    pub fn undo_delete_step(&mut self, position: Position, delete_length: Position, is_detached: bool) {
        self.check();
        self.change_log.insert_space(position, delete_length);
        self.change_log.pop_deletion(position, delete_length);
        if let Some(reversions) = &mut self.change_log_reversions {
            reversions.insert_space(position, delete_length);
            if !is_detached {
                reversions.insert(position, delete_length, 1);
            }
        }
        self.check();
    }

    pub fn length(&self) -> Position {
        self.change_log.length()
    }

    // Setting up history before this session

    pub fn set_epoch(&mut self, epoch: i32) {
        self.historic_epoch = epoch;
    }

    pub fn edition_create_history(&mut self, start: Position, length: Position) {
        if start <= self.change_log.length() {
            if length != 0 {
                self.change_log.insert_edition.fill_range(start, self.historic_epoch, length);
            } else {
                self.change_log.push_deletion_at(start, EditionCount { edition: self.historic_epoch, count: 1 });
            }
        }
    }

    // Queries for drawing. Editions:
    // <0 History
    // 0 Original unchanged
    // 1 Reverted to origin
    // 2 Saved
    // 3 Unsaved
    // 4 Reverted to change

    pub fn edition_at(&self, pos: Position) -> i32 {
        let edition = self.change_log.insert_edition.value_at(pos);
        if let Some(reversions) = &self.change_log_reversions {
            let edition_reversion = reversions.insert_edition.value_at(pos);
            if edition_reversion != 0 {
                if edition < 0 {
                    // Historical revision
                    return CHANGE_REVERTED_ORIGINAL;
                }
                return if edition != 0 { CHANGE_REVERTED_TO_CHANGE } else { CHANGE_REVERTED_ORIGINAL };
            }
        }
        edition
    }

    pub fn edition_end_run(&self, pos: Position) -> Position {
        if let Some(reversions) = &self.change_log_reversions {
            debug_assert_eq!(reversions.length(), self.change_log.length());
            let next_reversion = reversions.insert_edition.end_run(pos);
            let next = self.change_log.insert_edition.end_run(pos);
            return next.min(next_reversion);
        }
        self.change_log.insert_edition.end_run(pos)
    }

    /// Produce a 4-bit value from the deletions at a position.
    pub fn edition_deletes_at(&self, pos: Position) -> u32 {
        let mut edition_set = 0u32;
        if let Some(deletions) = self.change_log.delete_edition.value_at(pos) {
            for ec in deletions.iter() {
                // The shift count wraps like the x86 instruction the original compiles to.
                edition_set |= 1u32.wrapping_shl(ec.edition.wrapping_sub(1) as u32);
            }
        }
        if let Some(reversions) = &self.change_log_reversions {
            if reversions.delete_edition.value_at(pos).is_some() {
                // If there is no saved or modified -> revertedToOrigin
                if edition_set & (BIT_SAVED | BIT_MODIFIED) == 0 {
                    edition_set |= BIT_REVERTED_TO_ORIGINAL;
                } else {
                    edition_set |= BIT_REVERTED_TO_MODIFIED;
                }
            }
        }
        edition_set
    }

    pub fn edition_next_delete(&self, pos: Position) -> Position {
        let next = self.change_log.delete_edition.position_next(pos);
        if let Some(reversions) = &self.change_log_reversions {
            let next_reversion = reversions.delete_edition.position_next(pos);
            return next.min(next_reversion);
        }
        next
    }

    // Testing - not used by Scintilla

    pub fn deletion_count(&self, start: Position, length: Position) -> usize {
        self.change_log.deletion_count(start, length)
    }

    pub fn deletions_at(&self, pos: Position) -> EditionSet {
        self.change_log.delete_edition.value_at(pos).as_deref().cloned().unwrap_or_default()
    }

    pub fn check(&self) {
        self.change_log.check();
        if let Some(reversions) = &self.change_log_reversions {
            reversions.check();
            debug_assert_eq!(reversions.length(), self.change_log.length());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editions(ch: &ChangeHistory) -> Vec<i32> {
        (0..ch.length()).map(|p| ch.edition_at(p)).collect()
    }

    #[test]
    fn insert_save_delete_and_undo() {
        let mut ch = ChangeHistory::new(4);
        ch.insert(2, 3, true, false);
        assert_eq!(editions(&ch), [0, 0, 3, 3, 3, 0, 0]);
        ch.set_save_point();
        assert_eq!(editions(&ch), [0, 0, 2, 2, 2, 0, 0]);
        ch.insert(0, 1, true, false);
        ch.delete_range_saving_history(3, 2, false, false);
        assert_eq!(editions(&ch), [3, 0, 0, 2, 0, 0]);
        assert_eq!(ch.deletions_at(3), [EditionCount { edition: CHANGE_MODIFIED, count: 1 }]);
        assert_eq!(ch.edition_deletes_at(3), BIT_MODIFIED);
        assert_eq!(ch.edition_next_delete(0), 3);
        assert_eq!(ch.deletion_count(0, 6), 1);
        // Undo the deletion: the saved insertion comes back.
        ch.undo_delete_step(3, 2, false);
        assert_eq!(editions(&ch), [3, 0, 0, 2, 2, 2, 0, 0]);
        assert_eq!(ch.deletion_count(0, 8), 0);
        // Undo the first insertion while reverting past the save point.
        ch.start_reversion();
        ch.delete_range(0, 1, true);
        assert_eq!(ch.edition_deletes_at(0), BIT_REVERTED_TO_ORIGINAL);
        ch.end_reversion();
        assert_eq!(editions(&ch), [0, 0, 2, 2, 2, 0, 0]);
    }

    #[test]
    fn historic_editions() {
        let mut ch = ChangeHistory::new(5);
        ch.set_epoch(-2);
        ch.edition_create_history(1, 2);
        ch.edition_create_history(4, 0);
        assert_eq!(editions(&ch), [0, -2, -2, 0, 0]);
        assert_eq!(ch.deletions_at(4), [EditionCount { edition: -2, count: 1 }]);
        // 1 << -3 wraps to 1 << 29 as on x86.
        assert_eq!(ch.edition_deletes_at(4), 1 << 29);
    }
}
