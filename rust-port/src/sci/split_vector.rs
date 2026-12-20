// Rust port of Scintilla's SplitVector.h: the gap buffer that holds arrays which
// handle insertions and deletions efficiently.
// Copyright 1998-2007 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file describes the conditions under which this software may be distributed.

const GROWTH_PORTION: usize = 6;
const INITIAL_GROW_SIZE: usize = 8;

/// A vector with a movable gap. Logical positions are `isize` like the original
/// `ptrdiff_t`; out-of-range reads return the empty value and out-of-range writes do
/// nothing, as in the original release build.
#[derive(Debug)]
pub struct SplitVector<T> {
    body: Vec<T>,
    /// Returned as the result of out-of-bounds access.
    empty: T,
    length_body: isize,
    part1_length: isize,
    /// Invariant: `gap_length == body.len() - length_body`.
    gap_length: isize,
    grow_size: usize,
}

impl<T: Default> Default for SplitVector<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Default> SplitVector<T> {
    pub fn new() -> Self {
        Self::with_grow_size(INITIAL_GROW_SIZE)
    }

    pub fn with_grow_size(grow_size: usize) -> Self {
        Self { body: Vec::new(), empty: T::default(), length_body: 0, part1_length: 0, gap_length: 0, grow_size }
    }

    /// Move the gap to a particular position so that insertion and deletion at
    /// that point will not require much copying and hence be fast.
    fn gap_to(&mut self, position: isize) {
        if position != self.part1_length {
            let gap = self.gap_length as usize;
            let from = self.part1_length as usize;
            let to = position as usize;
            let moved = from.abs_diff(to);
            // The elements in the gap have no meaning, so where the moved ones fit in it
            // they only change places with them. The cost must not depend on the size of
            // the gap, which is large in a large document.
            if gap >= moved {
                // Moving the gap towards start moves elements towards end, and back.
                let (low, high) = if to < from { (to, from + gap - moved) } else { (from, from + gap) };
                let (before, after) = self.body.split_at_mut(high);
                before[low..low + moved].swap_with_slice(&mut after[..moved]);
            } else if to < from {
                self.body[to..from + gap].rotate_right(gap);
            } else {
                self.body[from..to + gap].rotate_left(gap);
            }
            self.part1_length = position;
        }
    }

    /// Check that there is room in the buffer for an insertion, reallocating if
    /// more space is needed.
    fn room_for(&mut self, insertion_length: isize) {
        if self.gap_length < insertion_length {
            while self.grow_size < self.body.len() / GROWTH_PORTION {
                self.grow_size *= 2;
            }
            self.re_allocate(self.body.len() + insertion_length as usize + self.grow_size);
        }
    }

    fn init(&mut self) {
        self.body = Vec::new();
        self.length_body = 0;
        self.part1_length = 0;
        self.gap_length = 0;
        self.grow_size = INITIAL_GROW_SIZE;
    }

    pub fn grow_size(&self) -> usize {
        self.grow_size
    }

    pub fn set_grow_size(&mut self, grow_size: usize) {
        self.grow_size = grow_size;
    }

    /// Reallocate the storage for the buffer to be `new_size` and copy existing
    /// contents to the new buffer. Never decreases the size of the buffer.
    pub fn re_allocate(&mut self, new_size: usize) {
        if new_size > self.body.len() {
            // Move the gap to the end
            self.gap_to(self.length_body);
            let added = new_size - self.body.len();
            self.gap_length += added as isize;
            // Allocate exactly the amount wanted, as the original does.
            self.body.reserve_exact(added);
            self.body.resize_with(new_size, T::default);
        }
    }

    /// `re_allocate` that reports a failed allocation instead of ending the process, as the
    /// original's `std::bad_alloc` reaches the application as `SC_STATUS_BADALLOC`.
    pub fn try_re_allocate(&mut self, new_size: usize) -> Result<(), std::collections::TryReserveError> {
        if new_size > self.body.len() {
            self.body.try_reserve_exact(new_size - self.body.len())?;
            self.re_allocate(new_size);
        }
        Ok(())
    }

    fn physical(&self, position: isize) -> usize {
        if position < self.part1_length { position as usize } else { (self.gap_length + position) as usize }
    }

    /// Retrieve the element at a particular position. Positions outside the range
    /// of the buffer return the empty value.
    pub fn value_at(&self, position: isize) -> &T {
        if position < self.part1_length {
            if position < 0 {
                return &self.empty;
            }
            return &self.body[position as usize];
        }
        if position >= self.length_body {
            return &self.empty;
        }
        &self.body[(self.gap_length + position) as usize]
    }

    /// Set the element at a particular position. Positions outside the range of
    /// the buffer perform no assignment.
    pub fn set_value_at(&mut self, position: isize, v: T) {
        if position < 0 || position >= self.length_body {
            return;
        }
        let index = self.physical(position);
        self.body[index] = v;
    }

    /// The element at a position that must be within bounds (`operator[]`).
    pub fn get(&self, position: isize) -> &T {
        debug_assert!(position >= 0 && position < self.length_body);
        &self.body[self.physical(position)]
    }

    /// Mutable reference to the element at a position that must be within bounds.
    pub fn get_mut(&mut self, position: isize) -> &mut T {
        debug_assert!(position >= 0 && position < self.length_body);
        let index = self.physical(position);
        &mut self.body[index]
    }

    /// Retrieve the length of the buffer.
    pub fn length(&self) -> isize {
        self.length_body
    }

    /// Insert a single value into the buffer. Inserting at positions outside the
    /// current range fails.
    pub fn insert(&mut self, position: isize, v: T) {
        if position < 0 || position > self.length_body {
            return;
        }
        self.room_for(1);
        self.gap_to(position);
        self.body[self.part1_length as usize] = v;
        self.length_body += 1;
        self.part1_length += 1;
        self.gap_length -= 1;
    }

    /// Insert a number of elements into the buffer setting their value.
    pub fn insert_value(&mut self, position: isize, insert_length: isize, v: T)
    where
        T: Clone,
    {
        if insert_length > 0 {
            if position < 0 || position > self.length_body {
                return;
            }
            self.room_for(insert_length);
            self.gap_to(position);
            let start = self.part1_length as usize;
            self.body[start..start + insert_length as usize].fill(v);
            self.length_body += insert_length;
            self.part1_length += insert_length;
            self.gap_length -= insert_length;
        }
    }

    /// Add some new empty elements and return them so callers can fill them in
    /// without copies.
    pub fn insert_empty(&mut self, position: isize, insert_length: isize) -> &mut [T] {
        if insert_length > 0 {
            if position < 0 || position > self.length_body {
                return &mut [];
            }
            self.room_for(insert_length);
            self.gap_to(position);
            let start = self.part1_length as usize;
            let inserted = &mut self.body[start..start + insert_length as usize];
            inserted.iter_mut().for_each(|element| *element = T::default());
            self.length_body += insert_length;
            self.part1_length += insert_length;
            self.gap_length -= insert_length;
            return &mut self.body[start..start + insert_length as usize];
        }
        &mut []
    }

    /// Ensure at least `wanted_length` elements, appending empty elements if needed.
    pub fn ensure_length(&mut self, wanted_length: isize) {
        if self.length() < wanted_length {
            self.insert_empty(self.length(), wanted_length - self.length());
        }
    }

    /// Insert elements copied from a slice (`InsertFromArray`).
    pub fn insert_from_slice(&mut self, position_to_insert: isize, values: &[T])
    where
        T: Clone,
    {
        let insert_length = values.len() as isize;
        if insert_length > 0 {
            if position_to_insert < 0 || position_to_insert > self.length_body {
                return;
            }
            self.room_for(insert_length);
            self.gap_to(position_to_insert);
            let start = self.part1_length as usize;
            self.body[start..start + values.len()].clone_from_slice(values);
            self.length_body += insert_length;
            self.part1_length += insert_length;
            self.gap_length -= insert_length;
        }
    }

    /// Delete one element from the buffer.
    pub fn delete(&mut self, position: isize) {
        self.delete_range(position, 1);
    }

    /// Delete a range from the buffer. Deleting positions outside the current range
    /// fails.
    pub fn delete_range(&mut self, position: isize, delete_length: isize) {
        if position < 0 || position + delete_length > self.length_body {
            return;
        }
        if position == 0 && delete_length == self.length_body {
            // Full deallocation returns storage and is faster
            self.init();
        } else if delete_length > 0 {
            self.gap_to(position);
            self.length_body -= delete_length;
            self.gap_length += delete_length;
            // Release the removed values now rather than when the gap is reused.
            let start = (self.part1_length + self.gap_length - delete_length) as usize;
            self.body[start..start + delete_length as usize].iter_mut().for_each(|element| *element = T::default());
        }
    }

    /// Delete all the buffer contents.
    pub fn delete_all(&mut self) {
        self.delete_range(0, self.length_body);
    }

    /// The two physical segments holding the elements before and after the gap.
    pub fn segments(&self) -> (&[T], &[T]) {
        let part1 = self.part1_length as usize;
        let part2 = (self.part1_length + self.gap_length) as usize;
        (&self.body[..part1], &self.body[part2..(self.length_body + self.gap_length) as usize])
    }

    /// Retrieve a range of elements into `buffer`; the range is `buffer.len()`
    /// elements starting at `position` and must lie within the buffer.
    pub fn get_range(&self, buffer: &mut [T], position: isize)
    where
        T: Clone,
    {
        // Split into up to 2 ranges, before and after the split.
        let retrieve_length = buffer.len() as isize;
        let mut range1_length = 0;
        if position < self.part1_length {
            let part1_after_position = self.part1_length - position;
            range1_length = retrieve_length.min(part1_after_position);
        }
        let start1 = position as usize;
        buffer[..range1_length as usize].clone_from_slice(&self.body[start1..start1 + range1_length as usize]);
        let start2 = (position + range1_length + self.gap_length) as usize;
        let range2_length = (retrieve_length - range1_length) as usize;
        buffer[range1_length as usize..].clone_from_slice(&self.body[start2..start2 + range2_length]);
    }

    /// Compact the buffer and return its contents followed by one empty element,
    /// for callers expecting a terminated sequence.
    pub fn buffer_pointer(&mut self) -> &[T] {
        self.room_for(1);
        self.gap_to(self.length_body);
        let end = self.length_body as usize;
        self.body[end] = T::default();
        &self.body[..=end]
    }

    /// Return a range of elements, first rearranging the buffer if needed to make
    /// that range contiguous. A range reaching past the storage is shortened.
    pub fn range_pointer(&mut self, position: isize, range_length: isize) -> &[T] {
        let start = if position < self.part1_length {
            if position + range_length > self.part1_length {
                // Range overlaps gap, so move gap to start of range.
                self.gap_to(position);
                position + self.gap_length
            } else {
                position
            }
        } else {
            position + self.gap_length
        };
        let start = start.clamp(0, self.body.len() as isize) as usize;
        let end = (start as isize + range_length.max(0)).min(self.body.len() as isize) as usize;
        &self.body[start..end]
    }

    /// Mutable view of a range that does not cross the gap (`&operator[]` plus a
    /// length in the original). Does not rearrange the buffer.
    pub fn contiguous_mut(&mut self, position: isize, length: isize) -> &mut [T] {
        let start = self.physical(position);
        debug_assert!(position >= self.part1_length || position + length <= self.part1_length);
        &mut self.body[start..start + length as usize]
    }

    /// Apply `f` to each element of positions `start..end` that lies in the buffer.
    pub fn for_each_mut_in(&mut self, start: isize, end: isize, mut f: impl FnMut(&mut T)) {
        let start = start.max(0);
        let end = end.min(self.length_body);
        if start >= end {
            return;
        }
        let split = self.part1_length.clamp(start, end);
        let gap = self.gap_length;
        self.body[start as usize..split as usize].iter_mut().for_each(&mut f);
        self.body[(split + gap) as usize..(end + gap) as usize].iter_mut().for_each(&mut f);
    }

    /// Return the position of the gap within the buffer.
    pub fn gap_position(&self) -> isize {
        self.part1_length
    }

    /// Allocated element count, for tests of the growth policy.
    pub fn allocated(&self) -> usize {
        self.body.len()
    }
}

#[cfg(test)]
mod tests {
    use super::SplitVector;

    fn contents(sv: &SplitVector<i32>) -> Vec<i32> {
        (0..sv.length()).map(|i| *sv.value_at(i)).collect()
    }

    /// Moves of the gap that are shorter than it, as long as it, and longer.
    #[test]
    fn gap_moves_of_every_length_keep_order() {
        const LENGTH: isize = 40;
        for gap in 0..=LENGTH + 2 {
            for from in 0..=LENGTH {
                for to in 0..=LENGTH {
                    let mut sv = SplitVector::<i32>::new();
                    let expected: Vec<i32> = (1..=LENGTH as i32).collect();
                    sv.insert_from_slice(0, &expected);
                    sv.re_allocate((LENGTH + gap) as usize);
                    sv.gap_to(from);
                    sv.gap_to(to);
                    assert_eq!(sv.gap_position(), to);
                    assert_eq!(contents(&sv), expected, "gap {gap} from {from} to {to}");
                }
            }
        }
    }

    #[test]
    fn insert_delete_and_gap_moves_keep_order() {
        let mut sv = SplitVector::<i32>::new();
        sv.insert_from_slice(0, &[1, 2, 3, 4, 5]);
        sv.insert(2, 9);
        assert_eq!(contents(&sv), [1, 2, 9, 3, 4, 5]);
        assert_eq!(sv.gap_position(), 3);
        sv.insert(0, 7);
        assert_eq!(contents(&sv), [7, 1, 2, 9, 3, 4, 5]);
        sv.delete_range(5, 2);
        assert_eq!(contents(&sv), [7, 1, 2, 9, 3]);
        sv.insert_value(5, 3, 8);
        assert_eq!(contents(&sv), [7, 1, 2, 9, 3, 8, 8, 8]);
        let mut out = [0; 4];
        sv.get_range(&mut out, 2);
        assert_eq!(out, [2, 9, 3, 8]);
        assert_eq!(*sv.value_at(-1), 0);
        assert_eq!(*sv.value_at(8), 0);
        assert_eq!(sv.range_pointer(1, 6), &[1, 2, 9, 3, 8, 8]);
        assert_eq!(sv.buffer_pointer(), &[7, 1, 2, 9, 3, 8, 8, 8, 0]);
        sv.delete_all();
        assert_eq!(sv.length(), 0);
        assert_eq!(sv.allocated(), 0);
    }

    #[test]
    fn growth_follows_original_policy() {
        let mut sv = SplitVector::<u8>::new();
        sv.insert(0, 1);
        // RoomFor(1) with an empty body allocates 0 + 1 + 8.
        assert_eq!(sv.allocated(), 9);
        for i in 0..200 {
            sv.insert(sv.length(), i as u8);
        }
        // Grow size doubles once the body exceeds six times its value.
        assert!(sv.grow_size() > 8);
        let mut out = vec![0; 201];
        sv.get_range(&mut out, 0);
        assert_eq!(out[1..], (0..200).map(|i| i as u8).collect::<Vec<_>>()[..]);
    }

    #[test]
    fn out_of_range_edits_are_ignored() {
        let mut sv = SplitVector::<i32>::new();
        sv.insert(1, 5);
        sv.insert_value(-1, 2, 5);
        sv.set_value_at(0, 3);
        sv.delete_range(0, 1);
        assert_eq!(sv.length(), 0);
        sv.insert_from_slice(0, &[1, 2]);
        sv.delete_range(1, 5);
        assert_eq!(contents(&sv), [1, 2]);
        let mut touched = Vec::new();
        sv.for_each_mut_in(-3, 9, |v| touched.push(*v));
        assert_eq!(touched, [1, 2]);
    }
}
