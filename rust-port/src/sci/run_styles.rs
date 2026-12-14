// Rust port of Scintilla's RunStyles.h and RunStyles.cxx: data structure used to
// store sparse styles, using one element for each run rather than a filled buffer.
// Copyright 1998-2007 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file describes the conditions under which this software may be distributed.

use super::partitioning::{PartitionInt, Partitioning};
use super::split_vector::SplitVector;
use super::RuntimeError;

/// Reports whether `fill_range` changed anything and the range that was changed.
/// This may be trimmed from the requested range when some of it already had the
/// requested value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FillResult<D> {
    pub changed: bool,
    pub position: D,
    pub fill_length: D,
}

/// Styling buffer using one element for each run. `D` is the distance type
/// (`i32` or `isize`) and `S` the style value (`i32`, `i8` for `char`, ...).
#[derive(Debug)]
pub struct RunStyles<D, S> {
    starts: Partitioning<D>,
    styles: SplitVector<S>,
}

impl<D: PartitionInt, S: Copy + Default + PartialEq> Default for RunStyles<D, S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<D: PartitionInt, S: Copy + Default + PartialEq> RunStyles<D, S> {
    pub fn new() -> Self {
        let mut styles = SplitVector::new();
        styles.insert_value(0, 2, S::default());
        Self { starts: Partitioning::default(), styles }
    }

    /// Find the first run at a position.
    fn run_from_position(&self, position: D) -> D {
        let mut run = self.starts.partition_from_position(position);
        // Go to first element with this position
        while run > D::ZERO && position == self.starts.position_from_partition(run - D::ONE) {
            run = run - D::ONE;
        }
        run
    }

    /// If there is no run boundary at position, insert one continuing style.
    fn split_run(&mut self, pos: D) -> D {
        let mut run = self.run_from_position(pos);
        let pos_run = self.starts.position_from_partition(run);
        if pos_run < pos {
            let run_style = self.value_at(pos);
            run += D::ONE;
            self.starts.insert_partition(run, pos);
            self.styles.insert_value(run.to_isize(), 1, run_style);
        }
        run
    }

    fn remove_run(&mut self, run: D) {
        self.starts.remove_partition(run);
        self.styles.delete_range(run.to_isize(), 1);
    }

    fn remove_run_if_empty(&mut self, run: D) {
        if run < self.starts.partitions()
            && self.starts.partitions() > D::ONE
            && self.starts.position_from_partition(run) == self.starts.position_from_partition(run + D::ONE)
        {
            self.remove_run(run);
        }
    }

    fn remove_run_if_same_as_previous(&mut self, run: D) {
        if run > D::ZERO && run < self.starts.partitions() {
            let run_before = run - D::ONE;
            if self.styles.value_at(run_before.to_isize()) == self.styles.value_at(run.to_isize()) {
                self.remove_run(run);
            }
        }
    }

    pub fn length(&self) -> D {
        self.starts.position_from_partition(self.starts.partitions())
    }

    pub fn value_at(&self, position: D) -> S {
        *self.styles.value_at(self.starts.partition_from_position(position).to_isize())
    }

    pub fn find_next_change(&self, position: D, end: D) -> D {
        let run = self.starts.partition_from_position(position);
        if run < self.starts.partitions() {
            let run_change = self.starts.position_from_partition(run);
            if run_change > position {
                return run_change;
            }
            let next_change = self.starts.position_from_partition(run + D::ONE);
            if next_change > position {
                return next_change;
            }
            if position < end {
                return end;
            }
        }
        end + D::ONE
    }

    pub fn start_run(&self, position: D) -> D {
        self.starts.position_from_partition(self.starts.partition_from_position(position))
    }

    pub fn end_run(&self, position: D) -> D {
        self.starts.position_from_partition(self.starts.partition_from_position(position) + D::ONE)
    }

    /// Returns `changed == true` if some values may have changed.
    pub fn fill_range(&mut self, mut position: D, value: S, mut fill_length: D) -> FillResult<D> {
        let result_no_change = FillResult { changed: false, position, fill_length };
        if fill_length <= D::ZERO {
            return result_no_change;
        }
        let mut end = position + fill_length;
        if end > self.length() {
            return result_no_change;
        }
        let mut run_end = self.run_from_position(end);
        let value_current = *self.styles.value_at(run_end.to_isize());
        if value_current == value {
            // End already has value so trim range.
            end = self.starts.position_from_partition(run_end);
            if position >= end {
                // Whole range is already same as value so no action
                return result_no_change;
            }
            fill_length = end - position;
        } else {
            let start_run = self.starts.position_from_partition(run_end);
            if position > start_run {
                let run_next = run_end + D::ONE;
                let end_run = self.starts.position_from_partition(run_next);
                if end < end_run {
                    // New piece is completely inside a run with a different value so its a
                    // simple insertion of two points [ (position, value), (end, valueCurrent) ]
                    self.starts.insert_partitions(run_end + D::ONE, &[position.to_isize(), end.to_isize()]);
                    let run_end_index = run_end.to_isize();
                    self.styles.insert(run_end_index + 1, value);
                    self.styles.insert(run_end_index + 2, value_current);
                    return FillResult { changed: true, position, fill_length };
                }
            }
            run_end = self.split_run(end);
        }
        let mut run_start = self.run_from_position(position);
        if *self.styles.value_at(run_start.to_isize()) == value {
            // Start is in expected value so trim range.
            run_start += D::ONE;
            position = self.starts.position_from_partition(run_start);
            fill_length = end - position;
        } else if self.starts.position_from_partition(run_start) < position {
            run_start = self.split_run(position);
            run_end += D::ONE;
        }
        if run_start < run_end {
            let result = FillResult { changed: true, position, fill_length };
            self.styles.set_value_at(run_start.to_isize(), value);
            // Remove each old run over the range
            let mut run = run_start + D::ONE;
            while run < run_end {
                self.remove_run(run_start + D::ONE);
                run += D::ONE;
            }
            run_end = self.run_from_position(end);
            self.remove_run_if_same_as_previous(run_end);
            self.remove_run_if_same_as_previous(run_start);
            run_end = self.run_from_position(end);
            self.remove_run_if_empty(run_end);
            return result;
        }
        result_no_change
    }

    pub fn set_value_at(&mut self, position: D, value: S) {
        self.fill_range(position, value, D::ONE);
    }

    pub fn insert_space(&mut self, position: D, insert_length: D) {
        let run_start = self.run_from_position(position);
        if self.starts.position_from_partition(run_start) == position {
            let run_style = self.value_at(position);
            // Inserting at start of run so make previous longer
            if run_start == D::ZERO {
                // Inserting at start of document so ensure 0
                if run_style != S::default() {
                    self.styles.set_value_at(0, S::default());
                    self.starts.insert_partition(D::ONE, D::ZERO);
                    self.styles.insert_value(1, 1, run_style);
                    self.starts.insert_text(D::ZERO, insert_length);
                } else {
                    self.starts.insert_text(run_start, insert_length);
                }
            } else if run_style != S::default() {
                self.starts.insert_text(run_start - D::ONE, insert_length);
            } else {
                // Insert at end of run so do not extend style
                self.starts.insert_text(run_start, insert_length);
            }
        } else {
            self.starts.insert_text(run_start, insert_length);
        }
    }

    pub fn delete_all(&mut self) {
        *self = Self::new();
    }

    pub fn delete_range(&mut self, position: D, delete_length: D) {
        let end = position + delete_length;
        let mut run_start = self.run_from_position(position);
        let mut run_end = self.run_from_position(end);
        if run_start == run_end {
            // Deleting from inside one run
            self.starts.insert_text(run_start, -delete_length);
            self.remove_run_if_empty(run_start);
        } else {
            run_start = self.split_run(position);
            run_end = self.split_run(end);
            self.starts.insert_text(run_start, -delete_length);
            // Remove each old run over the range
            let mut run = run_start;
            while run < run_end {
                self.remove_run(run_start);
                run += D::ONE;
            }
            self.remove_run_if_empty(run_start);
            self.remove_run_if_same_as_previous(run_start);
        }
    }

    pub fn runs(&self) -> D {
        self.starts.partitions()
    }

    pub fn all_same(&self) -> bool {
        let mut run = D::ONE;
        while run < self.starts.partitions() {
            let run_before = run - D::ONE;
            if self.styles.value_at(run.to_isize()) != self.styles.value_at(run_before.to_isize()) {
                return false;
            }
            run += D::ONE;
        }
        true
    }

    pub fn all_same_as(&self, value: S) -> bool {
        self.all_same() && *self.styles.value_at(0) == value
    }

    pub fn find(&self, value: S, start: D) -> D {
        if start < self.length() {
            let mut run = if start != D::ZERO { self.run_from_position(start) } else { D::ZERO };
            if *self.styles.value_at(run.to_isize()) == value {
                return start;
            }
            run += D::ONE;
            while run < self.starts.partitions() {
                if *self.styles.value_at(run.to_isize()) == value {
                    return self.starts.position_from_partition(run);
                }
                run += D::ONE;
            }
        }
        -D::ONE
    }

    pub fn check(&self) -> Result<(), RuntimeError> {
        if self.length() < D::ZERO {
            return Err(RuntimeError("RunStyles: Length can not be negative."));
        }
        if self.starts.partitions() < D::ONE {
            return Err(RuntimeError("RunStyles: Must always have 1 or more partitions."));
        }
        if self.starts.partitions().to_isize() != self.styles.length() - 1 {
            return Err(RuntimeError("RunStyles: Partitions and styles different lengths."));
        }
        let mut start = D::ZERO;
        while start < self.length() {
            let end = self.end_run(start);
            if start >= end {
                return Err(RuntimeError("RunStyles: Partition is 0 length."));
            }
            start = end;
        }
        if *self.styles.value_at(self.styles.length() - 1) != S::default() {
            return Err(RuntimeError("RunStyles: Unused style at end changed."));
        }
        for j in 1..self.styles.length() - 1 {
            if self.styles.value_at(j) == self.styles.value_at(j - 1) {
                return Err(RuntimeError("RunStyles: Style of a partition same as previous."));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{FillResult, RunStyles};

    fn values(rs: &RunStyles<isize, i32>) -> Vec<i32> {
        (0..rs.length()).map(|p| rs.value_at(p)).collect()
    }

    #[test]
    fn fill_and_delete_merge_runs() {
        let mut rs = RunStyles::<isize, i32>::new();
        rs.insert_space(0, 10);
        assert_eq!(rs.fill_range(2, 5, 3), FillResult { changed: true, position: 2, fill_length: 3 });
        assert_eq!(values(&rs), [0, 0, 5, 5, 5, 0, 0, 0, 0, 0]);
        assert_eq!(rs.runs(), 3);
        // Already the value: trimmed to nothing.
        assert!(!rs.fill_range(3, 5, 2).changed);
        // Overlapping fill is trimmed at the start.
        assert_eq!(rs.fill_range(3, 5, 4), FillResult { changed: true, position: 5, fill_length: 2 });
        assert_eq!(values(&rs), [0, 0, 5, 5, 5, 5, 5, 0, 0, 0]);
        assert_eq!(rs.find_next_change(0, 10), 2);
        assert_eq!(rs.find_next_change(2, 10), 7);
        assert_eq!(rs.find_next_change(9, 10), 10);
        assert_eq!(rs.find(5, 0), 2);
        assert_eq!(rs.find(7, 0), -1);
        rs.delete_range(1, 7);
        assert_eq!(values(&rs), [0, 0, 0]);
        assert!(rs.all_same_as(0));
        rs.check().unwrap();
    }

    #[test]
    fn insert_space_extends_previous_styled_run() {
        let mut rs = RunStyles::<i32, i8>::new();
        rs.insert_space(0, 4);
        rs.fill_range(0, 3, 2);
        rs.insert_space(0, 2);
        assert_eq!((0..rs.length()).map(|p| rs.value_at(p)).collect::<Vec<_>>(), [0, 0, 3, 3, 0, 0]);
        // At the start of a styled run the unstyled run before it grows.
        rs.insert_space(2, 1);
        assert_eq!((0..rs.length()).map(|p| rs.value_at(p)).collect::<Vec<_>>(), [0, 0, 0, 3, 3, 0, 0]);
        // At the start of an unstyled run the styled run is not extended.
        rs.insert_space(5, 1);
        assert_eq!((0..rs.length()).map(|p| rs.value_at(p)).collect::<Vec<_>>(), [0, 0, 0, 3, 3, 0, 0, 0]);
        rs.check().unwrap();
    }

    #[test]
    fn runs_cover_eight_gibibytes_without_allocation() {
        const GIB: isize = 1 << 30;
        let mut rs = RunStyles::<isize, i32>::new();
        rs.insert_space(0, 8 * GIB);
        rs.fill_range(5 * GIB, 2, GIB);
        assert_eq!(rs.value_at(6 * GIB - 1), 2);
        assert_eq!(rs.value_at(6 * GIB), 0);
        assert_eq!(rs.end_run(5 * GIB), 6 * GIB);
        rs.delete_range(GIB, 4 * GIB + 1);
        assert_eq!(rs.start_run(GIB), GIB);
        assert_eq!(rs.end_run(GIB), 2 * GIB - 1);
        assert_eq!(rs.length(), 4 * GIB - 1);
        rs.check().unwrap();
    }
}
