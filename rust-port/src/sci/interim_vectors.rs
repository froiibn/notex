// Interim Rust forms of Scintilla's SplitVector, Partitioning, RunStyles and SparseVector.
// Copyright 1998-2016 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// These containers are ported in parallel into their own `sci` modules (split_vector,
// partitioning, run_styles, sparse_vector). This file holds private stand-ins with the
// same observable behaviour and method names so that per_line, decoration and
// contraction_state can be written and verified now; it is replaced by those modules
// when the two halves are merged. Only the operations the document layer uses are here.

#![allow(dead_code, reason = "stage 3 document layer is not wired into the product yet")]

use std::ops::{Index, IndexMut};

const GROWTH_PORTION: usize = 6;
const INITIAL_GROW_SIZE: usize = 8;

/// Gap buffer. Out-of-range reads through `value_at` return the empty value and
/// out-of-range writes or insertions are ignored, as in the original.
#[derive(Debug, Clone)]
pub(crate) struct SplitVector<T> {
    body: Vec<T>,
    empty: T,
    length_body: usize,
    part1_length: usize,
    gap_length: usize,
    grow_size: usize,
}

impl<T: Default> Default for SplitVector<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Default> SplitVector<T> {
    pub(crate) fn new() -> Self {
        Self {
            body: Vec::new(),
            empty: T::default(),
            length_body: 0,
            part1_length: 0,
            gap_length: 0,
            grow_size: INITIAL_GROW_SIZE,
        }
    }

    fn gap_to(&mut self, position: usize) {
        if position == self.part1_length {
            return;
        }
        if self.gap_length > 0 {
            if position < self.part1_length {
                self.body[position..self.part1_length + self.gap_length].rotate_right(self.gap_length);
            } else {
                self.body[self.part1_length..position + self.gap_length].rotate_left(self.gap_length);
            }
        }
        self.part1_length = position;
    }

    fn room_for(&mut self, insertion_length: usize) {
        if self.gap_length < insertion_length {
            while self.grow_size < self.body.len() / GROWTH_PORTION {
                self.grow_size *= 2;
            }
            self.reallocate(self.body.len() + insertion_length + self.grow_size);
        }
    }

    fn reallocate(&mut self, new_size: usize) {
        if new_size > self.body.len() {
            self.gap_to(self.length_body);
            self.gap_length += new_size - self.body.len();
            self.body.resize_with(new_size, T::default);
        }
    }

    fn physical(&self, position: usize) -> usize {
        if position < self.part1_length { position } else { position + self.gap_length }
    }

    fn in_range(&self, position: isize) -> Option<usize> {
        usize::try_from(position).ok().filter(|&position| position < self.length_body)
    }

    pub(crate) fn length(&self) -> isize {
        self.length_body as isize
    }

    pub(crate) fn value_at(&self, position: isize) -> &T {
        match self.in_range(position) {
            Some(position) => &self.body[self.physical(position)],
            None => &self.empty,
        }
    }

    pub(crate) fn get_mut(&mut self, position: isize) -> Option<&mut T> {
        let position = self.in_range(position)?;
        let physical = self.physical(position);
        Some(&mut self.body[physical])
    }

    pub(crate) fn set_value_at(&mut self, position: isize, value: T) {
        if let Some(slot) = self.get_mut(position) {
            *slot = value;
        }
    }

    fn insertion_point(&self, position: isize) -> Option<usize> {
        usize::try_from(position).ok().filter(|&position| position <= self.length_body)
    }

    pub(crate) fn insert(&mut self, position: isize, value: T) {
        let Some(position) = self.insertion_point(position) else { return };
        self.room_for(1);
        self.gap_to(position);
        self.body[self.part1_length] = value;
        self.length_body += 1;
        self.part1_length += 1;
        self.gap_length -= 1;
    }

    /// Inserts `insert_length` values made by `make` at `position`.
    pub(crate) fn insert_with(&mut self, position: isize, insert_length: isize, mut make: impl FnMut() -> T) {
        if insert_length <= 0 {
            return;
        }
        let Some(position) = self.insertion_point(position) else { return };
        let count = insert_length as usize;
        self.room_for(count);
        self.gap_to(position);
        for slot in &mut self.body[self.part1_length..self.part1_length + count] {
            *slot = make();
        }
        self.length_body += count;
        self.part1_length += count;
        self.gap_length -= count;
    }

    pub(crate) fn insert_empty(&mut self, position: isize, insert_length: isize) {
        self.insert_with(position, insert_length, T::default);
    }

    pub(crate) fn ensure_length(&mut self, wanted_length: isize) {
        if self.length() < wanted_length {
            self.insert_empty(self.length(), wanted_length - self.length());
        }
    }

    pub(crate) fn delete(&mut self, position: isize) {
        self.delete_range(position, 1);
    }

    pub(crate) fn delete_range(&mut self, position: isize, delete_length: isize) {
        if position < 0 || position + delete_length > self.length() {
            return;
        }
        if position == 0 && delete_length == self.length() {
            // Full deletion returns the storage, as the original's Init.
            *self = Self::new();
        } else if delete_length > 0 {
            let position = position as usize;
            let count = delete_length as usize;
            self.gap_to(position);
            // Release what the deleted elements own instead of keeping it in the gap.
            let start = self.part1_length + self.gap_length;
            for slot in &mut self.body[start..start + count] {
                *slot = T::default();
            }
            self.length_body -= count;
            self.gap_length += count;
        }
    }

    pub(crate) fn delete_all(&mut self) {
        self.delete_range(0, self.length());
    }
}

impl<T: Default + Clone> SplitVector<T> {
    pub(crate) fn insert_value(&mut self, position: isize, insert_length: isize, value: T) {
        self.insert_with(position, insert_length, || value.clone());
    }
}

impl<T: Default> Index<isize> for SplitVector<T> {
    type Output = T;
    fn index(&self, position: isize) -> &T {
        let position = self.in_range(position).expect("SplitVector index out of range");
        &self.body[self.physical(position)]
    }
}

impl<T: Default> IndexMut<isize> for SplitVector<T> {
    fn index_mut(&mut self, position: isize) -> &mut T {
        self.get_mut(position).expect("SplitVector index out of range")
    }
}

/// Partition boundaries with Scintilla's deferred "step" for runs of insertions.
#[derive(Debug, Clone)]
pub(crate) struct Partitioning {
    step_partition: isize,
    step_length: isize,
    body: SplitVector<isize>,
}

impl Default for Partitioning {
    fn default() -> Self {
        Self::new()
    }
}

impl Partitioning {
    pub(crate) fn new() -> Self {
        let mut body = SplitVector::new();
        body.insert(0, 0);
        body.insert(1, 0);
        Self { step_partition: 0, step_length: 0, body }
    }

    fn range_add_delta(&mut self, start: isize, end: isize, delta: isize) {
        for position in start..end {
            if let Some(value) = self.body.get_mut(position) {
                *value += delta;
            }
        }
    }

    fn apply_step(&mut self, partition_up_to: isize) {
        if self.step_length != 0 {
            self.range_add_delta(self.step_partition + 1, partition_up_to + 1, self.step_length);
        }
        self.step_partition = partition_up_to;
        if self.step_partition >= self.partitions() {
            self.step_partition = self.partitions();
            self.step_length = 0;
        }
    }

    fn back_step(&mut self, partition_down_to: isize) {
        if self.step_length != 0 {
            self.range_add_delta(partition_down_to + 1, self.step_partition + 1, -self.step_length);
        }
        self.step_partition = partition_down_to;
    }

    pub(crate) fn partitions(&self) -> isize {
        self.body.length() - 1
    }

    pub(crate) fn length(&self) -> isize {
        self.position_from_partition(self.partitions())
    }

    pub(crate) fn insert_partition(&mut self, partition: isize, position: isize) {
        if self.step_partition < partition {
            self.apply_step(partition);
        }
        self.body.insert(partition, position);
        self.step_partition += 1;
    }

    pub(crate) fn insert_partitions(&mut self, partition: isize, positions: &[isize]) {
        if self.step_partition < partition {
            self.apply_step(partition);
        }
        let mut values = positions.iter().copied();
        self.body.insert_with(partition, positions.len() as isize, || values.next().unwrap_or_default());
        self.step_partition += positions.len() as isize;
    }

    pub(crate) fn insert_text(&mut self, partition_insert: isize, delta: isize) {
        const CLOSE_PORTION: isize = 10;
        if self.step_length != 0 {
            if partition_insert >= self.step_partition {
                self.apply_step(partition_insert);
                self.step_length += delta;
            } else if partition_insert >= self.step_partition - self.body.length() / CLOSE_PORTION {
                self.back_step(partition_insert);
                self.step_length += delta;
            } else {
                self.apply_step(self.partitions());
                self.step_partition = partition_insert;
                self.step_length = delta;
            }
        } else {
            self.step_partition = partition_insert;
            self.step_length = delta;
        }
    }

    pub(crate) fn remove_partition(&mut self, partition: isize) {
        if partition > self.step_partition {
            self.apply_step(partition);
        }
        self.step_partition -= 1;
        self.body.delete(partition);
    }

    pub(crate) fn position_from_partition(&self, partition: isize) -> isize {
        if partition < 0 || partition >= self.body.length() {
            return 0;
        }
        let mut position = *self.body.value_at(partition);
        if partition > self.step_partition {
            position += self.step_length;
        }
        position
    }

    pub(crate) fn partition_from_position(&self, position: isize) -> isize {
        if self.body.length() <= 1 {
            return 0;
        }
        if position >= self.position_from_partition(self.partitions()) {
            return self.partitions() - 1;
        }
        let mut lower = 0;
        let mut upper = self.partitions();
        loop {
            let middle = (upper + lower + 1) / 2;
            let mut position_middle = *self.body.value_at(middle);
            if middle > self.step_partition {
                position_middle += self.step_length;
            }
            if position < position_middle {
                upper = middle - 1;
            } else {
                lower = middle;
            }
            if lower >= upper {
                return lower;
            }
        }
    }
}

/// Result of `RunStyles::fill_range`: whether anything changed and the range that did,
/// which may be trimmed from the requested range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FillResult {
    pub(crate) changed: bool,
    pub(crate) position: isize,
    pub(crate) fill_length: isize,
}

/// Values stored as runs: one value per partition plus a trailing unused value.
#[derive(Debug, Clone)]
pub(crate) struct RunStyles<T> {
    starts: Partitioning,
    styles: SplitVector<T>,
}

impl<T: Copy + Default + PartialEq> Default for RunStyles<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Copy + Default + PartialEq> RunStyles<T> {
    pub(crate) fn new() -> Self {
        let mut styles = SplitVector::new();
        styles.insert_value(0, 2, T::default());
        Self { starts: Partitioning::new(), styles }
    }

    fn run_from_position(&self, position: isize) -> isize {
        let mut run = self.starts.partition_from_position(position);
        while run > 0 && position == self.starts.position_from_partition(run - 1) {
            run -= 1;
        }
        run
    }

    fn split_run(&mut self, position: isize) -> isize {
        let mut run = self.run_from_position(position);
        let position_run = self.starts.position_from_partition(run);
        if position_run < position {
            let run_style = self.value_at(position);
            run += 1;
            self.starts.insert_partition(run, position);
            self.styles.insert_value(run, 1, run_style);
        }
        run
    }

    fn remove_run(&mut self, run: isize) {
        self.starts.remove_partition(run);
        self.styles.delete_range(run, 1);
    }

    fn remove_run_if_empty(&mut self, run: isize) {
        if run < self.starts.partitions()
            && self.starts.partitions() > 1
            && self.starts.position_from_partition(run) == self.starts.position_from_partition(run + 1)
        {
            self.remove_run(run);
        }
    }

    fn remove_run_if_same_as_previous(&mut self, run: isize) {
        if run > 0 && run < self.starts.partitions() && self.styles.value_at(run - 1) == self.styles.value_at(run) {
            self.remove_run(run);
        }
    }

    pub(crate) fn length(&self) -> isize {
        self.starts.position_from_partition(self.starts.partitions())
    }

    pub(crate) fn value_at(&self, position: isize) -> T {
        *self.styles.value_at(self.starts.partition_from_position(position))
    }

    pub(crate) fn start_run(&self, position: isize) -> isize {
        self.starts.position_from_partition(self.starts.partition_from_position(position))
    }

    pub(crate) fn end_run(&self, position: isize) -> isize {
        self.starts.position_from_partition(self.starts.partition_from_position(position) + 1)
    }

    pub(crate) fn fill_range(&mut self, mut position: isize, value: T, mut fill_length: isize) -> FillResult {
        let no_change = FillResult { changed: false, position, fill_length };
        if fill_length <= 0 {
            return no_change;
        }
        let mut end = position + fill_length;
        if end > self.length() {
            return no_change;
        }
        let mut run_end = self.run_from_position(end);
        let value_current = *self.styles.value_at(run_end);
        if value_current == value {
            end = self.starts.position_from_partition(run_end);
            if position >= end {
                return no_change;
            }
            fill_length = end - position;
        } else {
            let start_run = self.starts.position_from_partition(run_end);
            if position > start_run {
                let end_run = self.starts.position_from_partition(run_end + 1);
                if end < end_run {
                    // Strictly inside a run with another value: insert two boundaries.
                    self.starts.insert_partitions(run_end + 1, &[position, end]);
                    self.styles.insert(run_end + 1, value);
                    self.styles.insert(run_end + 2, value_current);
                    return FillResult { changed: true, position, fill_length };
                }
            }
            run_end = self.split_run(end);
        }
        let mut run_start = self.run_from_position(position);
        if *self.styles.value_at(run_start) == value {
            run_start += 1;
            position = self.starts.position_from_partition(run_start);
            fill_length = end - position;
        } else if self.starts.position_from_partition(run_start) < position {
            run_start = self.split_run(position);
            run_end += 1;
        }
        if run_start < run_end {
            let result = FillResult { changed: true, position, fill_length };
            self.styles.set_value_at(run_start, value);
            for _ in run_start + 1..run_end {
                self.remove_run(run_start + 1);
            }
            run_end = self.run_from_position(end);
            self.remove_run_if_same_as_previous(run_end);
            self.remove_run_if_same_as_previous(run_start);
            run_end = self.run_from_position(end);
            self.remove_run_if_empty(run_end);
            return result;
        }
        no_change
    }

    pub(crate) fn set_value_at(&mut self, position: isize, value: T) {
        self.fill_range(position, value, 1);
    }

    pub(crate) fn insert_space(&mut self, position: isize, insert_length: isize) {
        let run_start = self.run_from_position(position);
        if self.starts.position_from_partition(run_start) == position {
            let run_style = self.value_at(position);
            if run_start == 0 {
                if run_style != T::default() {
                    self.styles.set_value_at(0, T::default());
                    self.starts.insert_partition(1, 0);
                    self.styles.insert_value(1, 1, run_style);
                    self.starts.insert_text(0, insert_length);
                } else {
                    self.starts.insert_text(run_start, insert_length);
                }
            } else if run_style != T::default() {
                self.starts.insert_text(run_start - 1, insert_length);
            } else {
                self.starts.insert_text(run_start, insert_length);
            }
        } else {
            self.starts.insert_text(run_start, insert_length);
        }
    }

    pub(crate) fn delete_range(&mut self, position: isize, delete_length: isize) {
        let end = position + delete_length;
        let mut run_start = self.run_from_position(position);
        let run_end = self.run_from_position(end);
        if run_start == run_end {
            self.starts.insert_text(run_start, -delete_length);
            self.remove_run_if_empty(run_start);
        } else {
            run_start = self.split_run(position);
            let run_end = self.split_run(end);
            self.starts.insert_text(run_start, -delete_length);
            for _ in run_start..run_end {
                self.remove_run(run_start);
            }
            self.remove_run_if_empty(run_start);
            self.remove_run_if_same_as_previous(run_start);
        }
    }

    pub(crate) fn runs(&self) -> isize {
        self.starts.partitions()
    }

    pub(crate) fn all_same(&self) -> bool {
        (1..self.starts.partitions()).all(|run| self.styles.value_at(run) == self.styles.value_at(run - 1))
    }

    pub(crate) fn all_same_as(&self, value: T) -> bool {
        self.all_same() && *self.styles.value_at(0) == value
    }
}

/// Values attached to single positions of a range, empty everywhere else.
#[derive(Debug, Clone)]
pub(crate) struct SparseVector<T> {
    starts: Partitioning,
    values: SplitVector<T>,
    empty: T,
}

impl<T: Default + PartialEq> Default for SparseVector<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Default + PartialEq> SparseVector<T> {
    pub(crate) fn new() -> Self {
        let mut values = SplitVector::new();
        values.insert_empty(0, 2);
        Self { starts: Partitioning::new(), values, empty: T::default() }
    }

    fn clear_value(&mut self, partition: isize) {
        self.values.set_value_at(partition, T::default());
    }

    pub(crate) fn length(&self) -> isize {
        self.starts.length()
    }

    pub(crate) fn elements(&self) -> isize {
        self.starts.partitions()
    }

    pub(crate) fn element_from_position(&self, position: isize) -> isize {
        if position < self.length() {
            return self.starts.partition_from_position(position);
        }
        self.starts.partitions()
    }

    pub(crate) fn value_at(&self, position: isize) -> &T {
        let partition = self.element_from_position(position);
        if self.starts.position_from_partition(partition) == position {
            return self.values.value_at(partition);
        }
        &self.empty
    }

    pub(crate) fn set_value_at(&mut self, position: isize, value: T) {
        let partition = self.element_from_position(position);
        let start_partition = self.starts.position_from_partition(partition);
        if value == T::default() {
            if position == 0 || position == self.length() {
                self.clear_value(partition);
            } else if position == start_partition {
                self.clear_value(partition);
                self.starts.remove_partition(partition);
                self.values.delete(partition);
            }
        } else if position == start_partition {
            self.values.set_value_at(partition, value);
        } else {
            self.starts.insert_partition(partition + 1, position);
            self.values.insert(partition + 1, value);
        }
    }

    pub(crate) fn insert_space(&mut self, position: isize, insert_length: isize) {
        let partition = self.starts.partition_from_position(position);
        let start_partition = self.starts.position_from_partition(partition);
        if start_partition == position {
            let occupied = *self.values.value_at(partition) != T::default();
            if partition == 0 {
                if occupied {
                    self.starts.insert_partition(1, 0);
                    self.values.insert_empty(0, 1);
                }
                self.starts.insert_text(partition, insert_length);
            } else if occupied {
                self.starts.insert_text(partition - 1, insert_length);
            } else {
                self.starts.insert_text(partition, insert_length);
            }
        } else {
            self.starts.insert_text(partition, insert_length);
        }
    }

    pub(crate) fn delete_position(&mut self, position: isize) {
        let mut partition = self.starts.partition_from_position(position);
        let start_partition = self.starts.position_from_partition(partition);
        if start_partition == position {
            if partition == 0 {
                self.clear_value(0);
                if self.starts.position_from_partition(1) == 1 && self.elements() > 1 {
                    self.starts.remove_partition(partition + 1);
                    self.values.delete(partition);
                }
            } else if partition == self.starts.partitions() {
                // The original throws here; it cannot happen for a position inside the range.
                self.clear_value(partition);
            } else {
                self.clear_value(partition);
                self.starts.remove_partition(partition);
                self.values.delete(partition);
                partition -= 1;
            }
        }
        self.starts.insert_text(partition, -1);
    }
}
