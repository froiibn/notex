// Rust port of Scintilla's SparseVector.h: hold data sparsely associated with
// elements in a range.
// Copyright 2016 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file describes the conditions under which this software may be distributed.

use super::partitioning::Partitioning;
use super::split_vector::SplitVector;
use super::{Position, RuntimeError};

/// Similar to `RunStyles` but more efficient for cases where values occur for one
/// position instead of over a range of positions. There are always elements at
/// the start and end, so the element type should have a reasonable empty value
/// (`T::default()`) that causes no problems. A value equal to the empty value
/// is treated as no element, as the original compares against `T()`.
#[derive(Debug)]
pub struct SparseVector<T> {
    starts: Partitioning<Position>,
    values: SplitVector<T>,
    /// Returned from `value_at` when no element is at a position.
    empty: T,
}

impl<T: Default + PartialEq> Default for SparseVector<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Default + PartialEq> SparseVector<T> {
    pub fn new() -> Self {
        let mut values = SplitVector::new();
        values.insert_empty(0, 2);
        Self { starts: Partitioning::default(), values, empty: T::default() }
    }

    fn clear_value(&mut self, partition: Position) {
        self.values.set_value_at(partition, T::default());
    }

    pub fn length(&self) -> Position {
        self.starts.length()
    }

    pub fn elements(&self) -> Position {
        self.starts.partitions()
    }

    pub fn position_of_element(&self, element: Position) -> Position {
        self.starts.position_from_partition(element)
    }

    pub fn element_from_position(&self, position: Position) -> Position {
        if position < self.length() {
            return self.starts.partition_from_position(position);
        }
        self.starts.partitions()
    }

    pub fn value_at(&self, position: Position) -> &T {
        debug_assert!(position <= self.length());
        let partition = self.element_from_position(position);
        let start_partition = self.starts.position_from_partition(partition);
        if start_partition == position {
            return self.values.value_at(partition);
        }
        &self.empty
    }

    /// Mutable access to the value of the element that starts at `position`, if
    /// there is one. The original mutates through the pointer `value_at` returns.
    pub fn value_at_mut(&mut self, position: Position) -> Option<&mut T> {
        let partition = self.element_from_position(position);
        if partition < 0 || partition >= self.values.length() || self.starts.position_from_partition(partition) != position {
            return None;
        }
        Some(self.values.get_mut(partition))
    }

    /// Move the value currently at position out; clear and remove the position;
    /// return the value. Doesn't remove the position at the start or end, where the
    /// value is left empty: the original's `std::move` empties a `unique_ptr` (its
    /// only use, the change history) but would leave a copied `int` in place.
    pub fn extract(&mut self, position: Position) -> T {
        debug_assert!(position <= self.length());
        let partition = self.element_from_position(position);
        if partition < 0 || partition >= self.values.length() {
            return T::default();
        }
        let value = std::mem::take(self.values.get_mut(partition));
        if partition > 0 && partition < self.starts.partitions() {
            self.starts.remove_partition(partition);
            self.values.delete(partition);
        }
        value
    }

    pub fn set_value_at(&mut self, position: Position, value: T) {
        debug_assert!(position <= self.length());
        let partition = self.element_from_position(position);
        let start_partition = self.starts.position_from_partition(partition);
        if value == T::default() {
            // Setting the empty value is equivalent to deleting the position
            if position == 0 || position == self.length() {
                self.clear_value(partition);
            } else if position == start_partition {
                // Currently an element at this position, so remove
                self.clear_value(partition);
                self.starts.remove_partition(partition);
                self.values.delete(partition);
            }
            // Else element remains empty
        } else if position == start_partition {
            // Already a value at this position, so replace
            self.values.set_value_at(partition, value);
        } else {
            // Insert a new element
            self.starts.insert_partition(partition + 1, position);
            self.values.insert(partition + 1, value);
        }
    }

    pub fn insert_space(&mut self, position: Position, insert_length: Position) {
        debug_assert!(position <= self.length());
        let partition = self.starts.partition_from_position(position);
        let start_partition = self.starts.position_from_partition(partition);
        if start_partition == position {
            let position_occupied = *self.values.value_at(partition) != T::default();
            // Inserting at start of run so make previous longer
            if partition == 0 {
                // Inserting at start of document so ensure start empty
                if position_occupied {
                    self.starts.insert_partition(1, 0);
                    self.values.insert_empty(0, 1);
                }
                self.starts.insert_text(partition, insert_length);
            } else if position_occupied {
                self.starts.insert_text(partition - 1, insert_length);
            } else {
                // Insert at end of run so do not extend style
                self.starts.insert_text(partition, insert_length);
            }
        } else {
            self.starts.insert_text(partition, insert_length);
        }
    }

    /// The original asserts that the position is inside. It is not for a contraction state
    /// that `SCI_CREATEDOCUMENT` replaced by one of a single line while the editor shows
    /// more lines, so it is not asserted here.
    pub fn delete_position(&mut self, position: Position) -> Result<(), RuntimeError> {
        let mut partition = self.starts.partition_from_position(position);
        let start_partition = self.starts.position_from_partition(partition);
        if start_partition == position {
            if partition == 0 {
                self.clear_value(0);
                // Removing all space of first partition, so remove next partition
                // and move value if not last
                if self.starts.position_from_partition(1) == 1 && self.elements() > 1 {
                    self.starts.remove_partition(partition + 1);
                    self.values.delete(partition);
                }
            } else if partition == self.starts.partitions() {
                // This should not be possible
                self.clear_value(partition);
                return Err(RuntimeError("SparseVector: deleting end partition."));
            } else {
                self.clear_value(partition);
                self.starts.remove_partition(partition);
                self.values.delete(partition);
                // Its the previous partition now that gets smaller
                partition -= 1;
            }
        }
        self.starts.insert_text(partition, -1);
        Ok(())
    }

    pub fn delete_all(&mut self) {
        *self = Self::new();
    }

    pub fn delete_range(&mut self, position: Position, delete_length: Position) {
        // For now, delete elements in range - may want to leave value at start
        // or combine onto position.
        if position > self.length() || delete_length == 0 {
            return;
        }
        let position_end = position + delete_length;
        debug_assert!(position_end <= self.length());
        if position == 0 {
            // Remove all partitions in range, moving values to start
            while self.elements() > 1 && self.starts.position_from_partition(1) <= delete_length {
                self.starts.remove_partition(1);
                self.values.delete(0);
            }
            self.starts.insert_text(0, -delete_length);
            if self.length() == 0 {
                self.clear_value(0);
            }
        } else {
            let partition = self.starts.partition_from_position(position);
            let at_partition_start = position == self.starts.position_from_partition(partition);
            let partition_delete = partition + if at_partition_start { 0 } else { 1 };
            debug_assert!(partition_delete > 0);
            loop {
                let position_at_index = self.starts.position_from_partition(partition_delete);
                debug_assert!(position <= position_at_index);
                if position_at_index >= position_end {
                    break;
                }
                debug_assert!(partition_delete <= self.elements());
                self.starts.remove_partition(partition_delete);
                self.values.delete(partition_delete);
            }
            self.starts.insert_text(partition - if at_partition_start { 1 } else { 0 }, -delete_length);
        }
    }

    pub fn position_next(&self, start: Position) -> Position {
        let element = self.element_from_position(start);
        if element < self.elements() {
            return self.position_of_element(element + 1);
        }
        self.length() + 1 // Out of bounds to terminate
    }

    pub fn index_after(&self, position: Position) -> Position {
        debug_assert!(position < self.length());
        if position < 0 {
            return 0;
        }
        self.starts.partition_from_position(position) + 1
    }

    pub fn check(&self) -> Result<(), RuntimeError> {
        self.starts.check()?;
        if self.starts.partitions() != self.values.length() - 1 {
            return Err(RuntimeError("SparseVector: Partitions and values different lengths."));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::SparseVector;

    #[test]
    fn values_follow_insertions_and_deletions() {
        let mut sv = SparseVector::<i32>::new();
        sv.insert_space(0, 10);
        sv.set_value_at(3, 7);
        sv.set_value_at(6, 9);
        assert_eq!((sv.elements(), *sv.value_at(3), *sv.value_at(4), *sv.value_at(6)), (3, 7, 0, 9));
        assert_eq!(sv.position_next(0), 3);
        assert_eq!(sv.position_next(3), 6);
        assert_eq!(sv.position_next(6), 10);
        assert_eq!(sv.position_next(10), 11);
        sv.insert_space(3, 2);
        assert_eq!((*sv.value_at(3), *sv.value_at(5), *sv.value_at(8)), (0, 7, 9));
        sv.delete_range(4, 3);
        assert_eq!(sv.length(), 9);
        assert_eq!((sv.elements(), *sv.value_at(5)), (2, 9));
        assert_eq!(sv.extract(5), 9);
        assert_eq!(sv.elements(), 1);
        sv.set_value_at(2, 4);
        sv.delete_position(2).unwrap();
        assert_eq!((sv.length(), sv.elements()), (8, 1));
        sv.set_value_at(0, 5);
        sv.delete_range(0, 8);
        assert_eq!((sv.length(), *sv.value_at(0)), (0, 0));
        sv.check().unwrap();
    }

    #[test]
    fn boxed_values_move_without_copies() {
        let mut sv = SparseVector::<Option<Box<Vec<i32>>>>::new();
        sv.insert_space(0, 4);
        sv.set_value_at(2, Some(Box::new(vec![1])));
        sv.value_at_mut(2).unwrap().as_mut().unwrap().push(2);
        assert!(sv.value_at_mut(1).is_none());
        assert_eq!(sv.value_at(2).as_deref(), Some(&vec![1, 2]));
        sv.set_value_at(2, None);
        assert_eq!(sv.elements(), 1);
    }
}
