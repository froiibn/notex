// Rust port of Scintilla's Partitioning.h: data structure used to partition an
// interval. Used for holding line start/end positions.
// Copyright 1998-2007 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file describes the conditions under which this software may be distributed.

use std::fmt::Debug;
use std::ops::{Add, AddAssign, Neg, Sub};

use super::split_vector::SplitVector;
use super::RuntimeError;

/// Integer types a `Partitioning` can hold: `i32` for standard documents and
/// `isize` (`Sci::Position`) for large ones. Conversions behave like the
/// original's `static_cast`.
pub trait PartitionInt:
    Copy + Default + Ord + Debug + Add<Output = Self> + Sub<Output = Self> + Neg<Output = Self> + AddAssign
{
    const ZERO: Self;
    const ONE: Self;
    /// `static_cast<T>(value)`: truncates on narrowing.
    fn from_isize(value: isize) -> Self;
    fn to_isize(self) -> isize;
}

impl PartitionInt for i32 {
    const ZERO: Self = 0;
    const ONE: Self = 1;
    fn from_isize(value: isize) -> Self {
        value as i32
    }
    fn to_isize(self) -> isize {
        self as isize
    }
}

impl PartitionInt for isize {
    const ZERO: Self = 0;
    const ONE: Self = 1;
    fn from_isize(value: isize) -> Self {
        value
    }
    fn to_isize(self) -> isize {
        self
    }
}

const INITIAL_GROW_SIZE: usize = 8;

/// Divide an interval into multiple partitions. Useful for breaking a document
/// down into sections such as lines. A 0 length interval has a single 0 length
/// partition, numbered 0. If the interval is not 0 length then each partition is
/// non-zero length. When needed, positions after the interval are considered part
/// of the last partition but the end of the last partition can be found with
/// `position_from_partition(last + 1)`.
#[derive(Debug)]
pub struct Partitioning<T> {
    // To avoid calculating all the partition positions whenever any text is
    // inserted there may be a step somewhere in the list.
    step_partition: T,
    step_length: T,
    body: SplitVector<T>,
}

impl<T: PartitionInt> Default for Partitioning<T> {
    fn default() -> Self {
        Self::new(INITIAL_GROW_SIZE)
    }
}

impl<T: PartitionInt> Partitioning<T> {
    pub fn new(grow_size: usize) -> Self {
        let mut body = SplitVector::with_grow_size(grow_size);
        body.insert(0, T::ZERO); // This value stays 0 for ever
        body.insert(1, T::ZERO); // This is the end of the first partition and will be the start of the second
        Self { step_partition: T::ZERO, step_length: T::ZERO, body }
    }

    fn range_add_delta(&mut self, start: T, end: T, delta: T) {
        // end is 1 past end, so end-start is number of elements to change.
        // Elements outside the body are left alone (the original would write
        // past its storage there).
        self.body.for_each_mut_in(start.to_isize(), end.to_isize(), |value| *value += delta);
    }

    /// Move step forward.
    fn apply_step(&mut self, partition_up_to: T) {
        if self.step_length != T::ZERO {
            self.range_add_delta(self.step_partition + T::ONE, partition_up_to + T::ONE, self.step_length);
        }
        self.step_partition = partition_up_to;
        if self.step_partition >= self.partitions() {
            self.step_partition = self.partitions();
            self.step_length = T::ZERO;
        }
    }

    /// Move step backward.
    fn back_step(&mut self, partition_down_to: T) {
        if self.step_length != T::ZERO {
            self.range_add_delta(partition_down_to + T::ONE, self.step_partition + T::ONE, -self.step_length);
        }
        self.step_partition = partition_down_to;
    }

    pub fn partitions(&self) -> T {
        T::from_isize(self.body.length()) - T::ONE
    }

    pub fn re_allocate(&mut self, new_size: isize) {
        // + 1 accounts for initial element that is always 0.
        self.body.re_allocate((new_size + 1).max(0) as usize);
    }

    pub fn length(&self) -> T {
        self.position_from_partition(self.partitions())
    }

    pub fn insert_partition(&mut self, partition: T, pos: T) {
        if self.step_partition < partition {
            self.apply_step(partition);
        }
        self.body.insert(partition.to_isize(), pos);
        self.step_partition += T::ONE;
    }

    /// Insert several partition starts given as positions (`InsertPartitions` and
    /// `InsertPartitionsWithCast`).
    pub fn insert_partitions(&mut self, partition: T, positions: &[isize]) {
        if self.step_partition < partition {
            self.apply_step(partition);
        }
        let inserted = self.body.insert_empty(partition.to_isize(), positions.len() as isize);
        for (slot, &position) in inserted.iter_mut().zip(positions) {
            *slot = T::from_isize(position);
        }
        self.step_partition += T::from_isize(positions.len() as isize);
    }

    pub fn set_partition_start_position(&mut self, partition: T, pos: T) {
        self.apply_step(partition + T::ONE);
        if partition < T::ZERO || partition.to_isize() >= self.body.length() {
            return;
        }
        self.body.set_value_at(partition.to_isize(), pos);
    }

    pub fn insert_text(&mut self, partition_insert: T, delta: T) {
        const CLOSE_PORTION: isize = 10;
        // Point all the partitions after the insertion point further along in the buffer
        if self.step_length != T::ZERO {
            if partition_insert >= self.step_partition {
                // Fill in up to the new insertion point
                self.apply_step(partition_insert);
                self.step_length += delta;
            } else if partition_insert.to_isize() >= self.step_partition.to_isize() - self.body.length() / CLOSE_PORTION {
                // Close to step but before so move step back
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

    pub fn remove_partition(&mut self, partition: T) {
        if partition > self.step_partition {
            self.apply_step(partition);
        }
        self.step_partition = self.step_partition - T::ONE;
        self.body.delete(partition.to_isize());
    }

    pub fn position_from_partition(&self, partition: T) -> T {
        if partition < T::ZERO || partition.to_isize() >= self.body.length() {
            return T::ZERO;
        }
        let mut pos = *self.body.value_at(partition.to_isize());
        if partition > self.step_partition {
            pos += self.step_length;
        }
        pos
    }

    /// Return value in range `0 ..= partitions() - 1` even for arguments outside
    /// the interval.
    pub fn partition_from_position(&self, pos: T) -> T {
        if self.body.length() <= 1 {
            return T::ZERO;
        }
        if pos >= self.position_from_partition(self.partitions()) {
            return self.partitions() - T::ONE;
        }
        let mut lower = T::ZERO;
        let mut upper = self.partitions();
        loop {
            // Round high
            let middle = T::from_isize((upper.to_isize() + lower.to_isize() + 1) / 2);
            let mut pos_middle = *self.body.get(middle.to_isize());
            if middle > self.step_partition {
                pos_middle += self.step_length;
            }
            if pos < pos_middle {
                upper = middle - T::ONE;
            } else {
                lower = middle;
            }
            if lower >= upper {
                break;
            }
        }
        lower
    }

    pub fn delete_all(&mut self) {
        self.body.delete_all();
        self.step_partition = T::ZERO;
        self.step_length = T::ZERO;
        self.body.insert(0, T::ZERO); // This value stays 0 for ever
        self.body.insert(1, T::ZERO); // This is the end of the first partition and will be the start of the second
    }

    /// The consistency check the original compiles with `CHECK_CORRECTNESS`.
    pub fn check(&self) -> Result<(), RuntimeError> {
        if self.length() < T::ZERO {
            return Err(RuntimeError("Partitioning: Length can not be negative."));
        }
        if self.partitions() < T::ONE {
            return Err(RuntimeError("Partitioning: Must always have 1 or more partitions."));
        }
        if self.length() == T::ZERO {
            if self.position_from_partition(T::ZERO) != T::ZERO || self.position_from_partition(T::ONE) != T::ZERO {
                return Err(RuntimeError("Partitioning: Invalid empty partitioning."));
            }
        } else {
            // Positions should be a strictly ascending sequence
            let mut i = T::ZERO;
            while i < self.partitions() {
                let pos = self.position_from_partition(i);
                let pos_next = self.position_from_partition(i + T::ONE);
                if pos > pos_next {
                    return Err(RuntimeError("Partitioning: Negative partition."));
                } else if pos == pos_next {
                    return Err(RuntimeError("Partitioning: Empty partition."));
                }
                i += T::ONE;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Partitioning;

    fn starts<T: super::PartitionInt>(p: &Partitioning<T>) -> Vec<isize> {
        let mut i = T::ZERO;
        let mut result = Vec::new();
        while i <= p.partitions() {
            result.push(p.position_from_partition(i).to_isize());
            i += T::ONE;
        }
        result
    }

    #[test]
    fn lines_follow_insertions_with_a_step() {
        let mut p = Partitioning::<i32>::new(8);
        p.insert_text(0, 10);
        p.insert_partition(1, 4);
        p.insert_partition(2, 7);
        assert_eq!(starts(&p), [0, 4, 7, 10]);
        p.insert_text(1, 3);
        assert_eq!(starts(&p), [0, 4, 10, 13]);
        assert_eq!(p.partition_from_position(9), 1);
        assert_eq!(p.partition_from_position(10), 2);
        assert_eq!(p.partition_from_position(100), 2);
        assert_eq!(p.partition_from_position(-5), 0);
        p.remove_partition(1);
        assert_eq!(starts(&p), [0, 10, 13]);
        p.check().unwrap();
        p.set_partition_start_position(1, 6);
        assert_eq!(starts(&p), [0, 6, 13]);
        p.delete_all();
        assert_eq!(starts(&p), [0, 0]);
    }

    #[test]
    fn large_partitions_hold_positions_beyond_four_gibibytes() {
        const GIB: isize = 1 << 30;
        let mut p = Partitioning::<isize>::new(8);
        p.insert_text(0, 8 * GIB);
        p.insert_partition(1, 5 * GIB);
        p.insert_partitions(2, &[6 * GIB, 7 * GIB + 3]);
        assert_eq!(starts(&p), [0, 5 * GIB, 6 * GIB, 7 * GIB + 3, 8 * GIB]);
        p.insert_text(1, GIB);
        assert_eq!(p.length(), 9 * GIB);
        assert_eq!(p.partition_from_position(7 * GIB), 2);
        assert_eq!(p.partition_from_position(8 * GIB + 3), 3);
        p.check().unwrap();
    }

    #[test]
    fn narrow_partitions_truncate_like_static_cast() {
        let mut p = Partitioning::<i32>::new(8);
        p.insert_partitions(1, &[(1isize << 32) + 5]);
        assert_eq!(p.position_from_partition(1), 5);
    }
}
