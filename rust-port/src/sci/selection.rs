// Rust port of Scintilla's Selection.h and Selection.cxx: classes maintaining the
// selection.
// Copyright 2009 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// Behaviour follows the original line for line. Differences, all where the original
// has undefined behaviour:
// - A serialized selection that yields no ranges ("", "L", "#2," and so on) or that
//   fails to parse before its first range leaves the original with an empty range
//   vector, which its next use (or, on a parse failure, its own `Clear`) indexes past
//   the end. Here such a selection holds one empty range at 0.
// - A rectangular serialized selection whose main index cannot be allocated for (the
//   original lets `std::bad_alloc` escape the constructor) returns an error.
// - Position arithmetic wraps instead of overflowing.
// `PLATFORM_ASSERT`s compile to nothing in the original release build and are omitted.

use std::cmp::Ordering;
use std::collections::TryReserveError;
use std::fmt;

use super::{Position, RuntimeError, INVALID_POSITION};

/// Parses a signed decimal integer like `std::from_chars`: an optional '-' then at least
/// one digit, nothing skipped. On success the digits are removed from `sv`.
fn signed_from_string(sv: &mut &[u8]) -> Result<Position, RuntimeError> {
    let bytes = *sv;
    let negative = bytes.first() == Some(&b'-');
    let start = usize::from(negative);
    let digits = bytes[start..].iter().take_while(|byte| byte.is_ascii_digit()).count();
    if digits == 0 {
        return Err(RuntimeError("from_chars failed."));
    }
    let mut value: Position = 0;
    for &byte in &bytes[start..start + digits] {
        let digit = Position::from(byte - b'0');
        let next = value.checked_mul(10).and_then(|v| if negative { v.checked_sub(digit) } else { v.checked_add(digit) });
        match next {
            Some(next) => value = next,
            None => return Err(RuntimeError("from_chars out of range.")),
        }
    }
    *sv = &bytes[start + digits..];
    Ok(value)
}

/// Parses an unsigned decimal integer like `std::from_chars` for `size_t`: no sign.
fn unsigned_from_string(sv: &mut &[u8]) -> Result<usize, RuntimeError> {
    let bytes = *sv;
    let digits = bytes.iter().take_while(|byte| byte.is_ascii_digit()).count();
    if digits == 0 {
        return Err(RuntimeError("from_chars failed."));
    }
    let mut value: usize = 0;
    for &byte in &bytes[..digits] {
        match value.checked_mul(10).and_then(|v| v.checked_add(usize::from(byte - b'0'))) {
            Some(next) => value = next,
            None => return Err(RuntimeError("from_chars out of range.")),
        }
    }
    *sv = &bytes[digits..];
    Ok(value)
}

/// A position in the document plus virtual space beyond the end of its line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SelectionPosition {
    // The field order gives the original ordering: position, then virtual space.
    position: Position,
    virtual_space: Position,
}

impl Default for SelectionPosition {
    fn default() -> Self {
        Self { position: INVALID_POSITION, virtual_space: 0 }
    }
}

impl SelectionPosition {
    /// A position with virtual space; negative virtual space becomes 0.
    pub const fn new(position: Position, virtual_space: Position) -> Self {
        Self { position, virtual_space: if virtual_space < 0 { 0 } else { virtual_space } }
    }

    /// A position without virtual space.
    pub const fn at(position: Position) -> Self {
        Self { position, virtual_space: 0 }
    }

    /// Reads the serialized form "<position>[v<virtual space>]" from the front of `sv`.
    /// The virtual space is stored as read, even when negative, as the original does.
    pub fn parse(sv: &mut &[u8]) -> Result<Self, RuntimeError> {
        let mut result = Self { position: 0, virtual_space: 0 };
        result.position = signed_from_string(sv)?;
        if sv.first() == Some(&b'v') {
            *sv = &sv[1..];
            result.virtual_space = signed_from_string(sv)?;
        }
        Ok(result)
    }

    pub fn reset(&mut self) {
        self.position = 0;
        self.virtual_space = 0;
    }

    pub fn move_for_insert_delete(&mut self, insertion: bool, start_change: Position, length: Position, move_for_equal: bool) {
        if insertion {
            if self.position == start_change {
                // Always consume virtual space
                let virtual_length_remove = length.min(self.virtual_space);
                self.virtual_space = self.virtual_space.wrapping_sub(virtual_length_remove);
                self.position = self.position.wrapping_add(virtual_length_remove);
                if move_for_equal {
                    let length_after_virtual_remove = length.wrapping_sub(virtual_length_remove);
                    self.position = self.position.wrapping_add(length_after_virtual_remove);
                }
            } else if self.position > start_change {
                self.position = self.position.wrapping_add(length);
            }
        } else {
            if self.position == start_change {
                self.virtual_space = 0;
            }
            if self.position > start_change {
                let end_deletion = start_change.wrapping_add(length);
                if self.position > end_deletion {
                    self.position = self.position.wrapping_sub(length);
                } else {
                    self.position = start_change;
                    self.virtual_space = 0;
                }
            }
        }
    }

    pub fn position(&self) -> Position {
        self.position
    }

    /// Sets the position and removes any virtual space.
    pub fn set_position(&mut self, position: Position) {
        self.position = position;
        self.virtual_space = 0;
    }

    pub fn virtual_space(&self) -> Position {
        self.virtual_space
    }

    pub fn virtual_space_width(&self, space_width: f64) -> f64 {
        self.virtual_space as f64 * space_width
    }

    /// Negative values are ignored.
    pub fn set_virtual_space(&mut self, virtual_space: Position) {
        if virtual_space >= 0 {
            self.virtual_space = virtual_space;
        }
    }

    pub fn add(&mut self, increment: Position) {
        self.position = self.position.wrapping_add(increment);
    }

    pub fn add_virtual_space(&mut self, increment: Position) {
        self.set_virtual_space(self.virtual_space.wrapping_add(increment));
    }

    pub fn is_valid(&self) -> bool {
        self.position >= 0
    }
}

/// `SelectionPosition::ToString`: the position, then 'v' and the virtual space if any.
impl From<Position> for SelectionPosition {
    fn from(position: Position) -> Self {
        Self::at(position)
    }
}

impl fmt::Display for SelectionPosition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.position)?;
        if self.virtual_space != 0 {
            write!(f, "v{}", self.virtual_space)?;
        }
        Ok(())
    }
}

/// Ordered range to make drawing simpler.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SelectionSegment {
    pub start: SelectionPosition,
    pub end: SelectionPosition,
}

impl SelectionSegment {
    pub const fn single(single: SelectionPosition) -> Self {
        Self { start: single, end: single }
    }

    /// The segment between two positions in either order.
    pub fn new(a: SelectionPosition, b: SelectionPosition) -> Self {
        if a < b { Self { start: a, end: b } } else { Self { start: b, end: a } }
    }

    pub fn from_positions(a: Position, b: Position) -> Self {
        Self::new(SelectionPosition::at(a), SelectionPosition::at(b))
    }

    pub fn empty(&self) -> bool {
        self.start == self.end
    }

    pub fn length(&self) -> Position {
        self.end.position().wrapping_sub(self.start.position())
    }

    pub fn extend(&mut self, p: SelectionPosition) {
        if self.start > p {
            self.start = p;
        }
        if self.end < p {
            self.end = p;
        }
    }

    pub fn subtract(&self, increment: Position) -> Self {
        let mut ret = Self::new(self.start, self.end);
        ret.start.add(increment.wrapping_neg());
        ret.end.add(increment.wrapping_neg());
        ret
    }
}

/// A selection range: the caret and the anchor in either order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SelectionRange {
    pub caret: SelectionPosition,
    pub anchor: SelectionPosition,
}

/// The original orders ranges by caret, then anchor.
impl PartialOrd for SelectionRange {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for SelectionRange {
    fn cmp(&self, other: &Self) -> Ordering {
        self.caret.cmp(&other.caret).then(self.anchor.cmp(&other.anchor))
    }
}

impl SelectionRange {
    pub const fn single(single: SelectionPosition) -> Self {
        Self { caret: single, anchor: single }
    }

    pub const fn at(single: Position) -> Self {
        Self::single(SelectionPosition::at(single))
    }

    pub const fn new(caret: SelectionPosition, anchor: SelectionPosition) -> Self {
        Self { caret, anchor }
    }

    pub const fn from_positions(caret: Position, anchor: Position) -> Self {
        Self::new(SelectionPosition::at(caret), SelectionPosition::at(anchor))
    }

    /// Reads the serialized form "<anchor>[-<caret>]" from the front of `sv`.
    pub fn parse(sv: &mut &[u8]) -> Result<Self, RuntimeError> {
        let anchor = SelectionPosition::parse(sv)?;
        let caret = if sv.first() != Some(&b'-') {
            anchor
        } else {
            *sv = &sv[1..];
            SelectionPosition::parse(sv)?
        };
        Ok(Self { caret, anchor })
    }

    pub fn as_segment(&self) -> SelectionSegment {
        SelectionSegment::new(self.caret, self.anchor)
    }

    pub fn empty(&self) -> bool {
        self.anchor == self.caret
    }

    pub fn length(&self) -> Position {
        self.anchor.position().wrapping_sub(self.caret.position()).wrapping_abs()
    }

    pub fn reset(&mut self) {
        self.anchor.reset();
        self.caret.reset();
    }

    pub fn clear_virtual_space(&mut self) {
        self.anchor.set_virtual_space(0);
        self.caret.set_virtual_space(0);
    }

    pub fn move_for_insert_delete(&mut self, insertion: bool, start_change: Position, length: Position) {
        // For insertions that occur at the start of the selection move both the start
        // and end of the selection to preserve the selected length.
        // The end will automatically move since it is after the insertion, so determine
        // which position is the start and pass this into
        // SelectionPosition::MoveForInsertDelete.
        // There isn't any reason to move an empty selection so don't move it.
        let caret_start = self.caret.position() < self.anchor.position();
        let anchor_start = self.anchor.position() < self.caret.position();

        self.caret.move_for_insert_delete(insertion, start_change, length, caret_start);
        self.anchor.move_for_insert_delete(insertion, start_change, length, anchor_start);
    }

    pub fn contains(&self, pos: Position) -> bool {
        if self.anchor.position() > self.caret.position() {
            return pos >= self.caret.position() && pos <= self.anchor.position();
        }
        pos >= self.anchor.position() && pos <= self.caret.position()
    }

    pub fn contains_position(&self, sp: SelectionPosition) -> bool {
        if self.anchor > self.caret {
            return sp >= self.caret && sp <= self.anchor;
        }
        sp >= self.anchor && sp <= self.caret
    }

    pub fn contains_character(&self, pos_character: Position) -> bool {
        if self.anchor.position() > self.caret.position() {
            return pos_character >= self.caret.position() && pos_character < self.anchor.position();
        }
        pos_character >= self.anchor.position() && pos_character < self.caret.position()
    }

    pub fn contains_character_position(&self, sp_character: SelectionPosition) -> bool {
        if self.anchor > self.caret {
            return sp_character >= self.caret && sp_character < self.anchor;
        }
        sp_character >= self.anchor && sp_character < self.caret
    }

    pub fn intersect(&self, check: SelectionSegment) -> SelectionSegment {
        let in_order = self.as_segment();
        if in_order.start > check.end || in_order.end < check.start {
            // Nothing in common, not even touching so return empty *invalid* segment
            return SelectionSegment::default();
        }
        SelectionSegment::new(check.start.max(in_order.start), check.end.min(in_order.end))
    }

    pub fn start(&self) -> SelectionPosition {
        if self.anchor < self.caret { self.anchor } else { self.caret }
    }

    pub fn end(&self) -> SelectionPosition {
        if self.anchor < self.caret { self.caret } else { self.anchor }
    }

    pub fn start_set(&mut self, sp: SelectionPosition) {
        if self.anchor <= self.caret {
            self.anchor = sp;
            if self.caret < self.anchor {
                self.caret = self.anchor;
            }
        } else {
            self.caret = sp;
            if self.anchor < self.caret {
                self.anchor = self.caret;
            }
        }
    }

    pub fn end_set(&mut self, sp: SelectionPosition) {
        if self.caret >= self.anchor {
            self.caret = sp;
            if self.anchor > self.caret {
                self.anchor = self.caret;
            }
        } else {
            self.anchor = sp;
            if self.caret > self.anchor {
                self.caret = self.anchor;
            }
        }
    }

    pub fn swap(&mut self) {
        std::mem::swap(&mut self.caret, &mut self.anchor);
    }

    /// Removes the part of this range that overlaps `range`; returns whether this
    /// range became empty.
    pub fn trim(&mut self, range: SelectionRange) -> bool {
        let start_range = range.start();
        let end_range = range.end();
        let mut start = self.start();
        let mut end = self.end();
        if start_range <= end && end_range >= start {
            if start > start_range && end < end_range {
                // Completely covered by range -> empty at start
                end = start;
            } else if start < start_range && end > end_range {
                // Completely covers range -> empty at start
                end = start;
            } else if start <= start_range {
                // Trim end
                end = start_range;
            } else {
                // Trim start
                start = end_range;
            }
            if self.anchor > self.caret {
                self.caret = start;
                self.anchor = end;
            } else {
                self.anchor = start;
                self.caret = end;
            }
            return self.empty();
        }
        false
    }

    pub fn truncate(&mut self, length: Position) {
        if self.anchor.position() > length {
            self.anchor.set_position(length);
        }
        if self.caret.position() > length {
            self.caret.set_position(length);
        }
    }

    /// If range is all virtual collapse to start of virtual space.
    pub fn minimize_virtual_space(&mut self) {
        if self.caret.position() == self.anchor.position() {
            let virtual_space = self.caret.virtual_space().min(self.anchor.virtual_space());
            self.caret.set_virtual_space(virtual_space);
            self.anchor.set_virtual_space(virtual_space);
        }
    }

    pub fn back_space_virtual(&mut self) -> bool {
        let virtual_space = self.caret.virtual_space();
        if virtual_space != 0 {
            self.caret.set_virtual_space(virtual_space - 1);
            self.anchor.set_virtual_space(virtual_space - 1);
        }
        virtual_space != 0
    }
}

/// `SelectionRange::ToString`: the anchor, then '-' and the caret if they differ.
impl fmt::Display for SelectionRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.anchor)?;
        if self.caret != self.anchor {
            write!(f, "-{}", self.caret)?;
        }
        Ok(())
    }
}

/// Whether a position is in a selection and which one. The original is a plain enum so
/// it can be treated as a bool: `InSelection::None` is false.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InSelection {
    None = 0,
    Main = 1,
    Additional = 2,
}

/// `Selection::SelTypes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelTypes {
    None,
    Stream,
    Rectangle,
    Lines,
    Thin,
}

/// The selection: one or more ranges, one of which is the main range, and for
/// rectangular selections the rectangle they came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    ranges: Vec<SelectionRange>,
    ranges_saved: Vec<SelectionRange>,
    range_rectangular: SelectionRange,
    main_range: usize,
    move_extends: bool,
    tentative_main: bool,
    pub sel_type: SelTypes,
}

impl Default for Selection {
    fn default() -> Self {
        Self::new()
    }
}

impl Selection {
    /// A stream selection with one empty range at 0.
    pub fn new() -> Self {
        let mut selection = Self::empty_selection();
        selection.add_selection(SelectionRange::single(SelectionPosition::at(0)));
        selection
    }

    fn empty_selection() -> Self {
        Self {
            ranges: Vec::new(),
            ranges_saved: Vec::new(),
            range_rectangular: SelectionRange::default(),
            main_range: 0,
            move_extends: false,
            tentative_main: false,
            sel_type: SelTypes::Stream,
        }
    }

    /// Reads the form written by `Display` (`SCI_SETSELECTIONSERIALIZED`): an optional
    /// type letter ('R' rectangle, 'L' lines, 'T' thin), an optional "#<main>," and the
    /// ranges separated by ','; for rectangular types only the rectangle. A string that
    /// fails to parse gives an empty selection at 0. Fails only when a rectangular form
    /// names a main range that cannot be allocated for.
    pub fn from_serialized(sv: &[u8]) -> Result<Self, TryReserveError> {
        let mut selection = Self::empty_selection();
        if !sv.is_empty() {
            let mut view = sv;
            match selection.parse_serialized(&mut view) {
                Ok(Ok(())) => {}
                Ok(Err(alloc)) => return Err(alloc),
                // On failure, produce an empty selection.
                Err(_) => selection.clear(),
            }
        }
        if selection.ranges.is_empty() {
            // The original leaves no range here; keep the one range every other
            // selection has so it can be used.
            selection.ranges.push(SelectionRange::at(0));
            selection.main_range = 0;
        }
        Ok(selection)
    }

    fn parse_serialized(&mut self, sv: &mut &[u8]) -> Result<Result<(), TryReserveError>, RuntimeError> {
        // Decode initial letter prefix if any
        match sv.first() {
            Some(b'R') => self.sel_type = SelTypes::Rectangle,
            Some(b'L') => self.sel_type = SelTypes::Lines,
            Some(b'T') => self.sel_type = SelTypes::Thin,
            _ => {}
        }
        if self.sel_type != SelTypes::Stream {
            *sv = &sv[1..];
        }

        // Non-zero main index at start after '#'
        if sv.first() == Some(&b'#') {
            *sv = &sv[1..];
            self.main_range = unsigned_from_string(sv)?;
            if sv.first() == Some(&b',') {
                *sv = &sv[1..];
            }
        }

        // Remainder is list of ranges
        if self.sel_type == SelTypes::Rectangle || self.sel_type == SelTypes::Thin {
            self.range_rectangular = SelectionRange::parse(sv)?;
            // Ensure enough ranges exist for mainRange to be in bounds
            let count = self.main_range.saturating_add(1);
            if let Err(alloc) = self.ranges.try_reserve_exact(count) {
                return Ok(Err(alloc));
            }
            self.ranges.resize(count, SelectionRange::at(0));
        } else {
            while !sv.is_empty() {
                if sv.first() == Some(&b',') {
                    *sv = &sv[1..];
                }
                let range = SelectionRange::parse(sv)?;
                self.ranges.push(range);
            }
            if self.main_range >= self.ranges.len() {
                self.main_range = self.ranges.len().wrapping_sub(1);
            }
        }
        Ok(Ok(()))
    }

    pub fn is_rectangular(&self) -> bool {
        self.sel_type == SelTypes::Rectangle || self.sel_type == SelTypes::Thin
    }

    pub fn main_caret(&self) -> Position {
        self.ranges[self.main_range].caret.position()
    }

    pub fn main_anchor(&self) -> Position {
        self.ranges[self.main_range].anchor.position()
    }

    pub fn rectangular(&mut self) -> &mut SelectionRange {
        &mut self.range_rectangular
    }

    pub fn rectangular_copy(&self) -> SelectionRange {
        self.range_rectangular
    }

    pub fn limits(&self) -> SelectionSegment {
        let mut sr = self.ranges[0].as_segment();
        for range in &self.ranges[1..] {
            sr.extend(range.anchor);
            sr.extend(range.caret);
        }
        sr
    }

    /// This is for when you want to move the caret in response to a user direction
    /// command - for rectangular selections, use the range that covers all selected
    /// text otherwise return the main selection.
    pub fn limits_for_rectangular_else_main(&self) -> SelectionSegment {
        if self.is_rectangular() {
            return self.limits();
        }
        self.ranges[self.main_range].as_segment()
    }

    pub fn count(&self) -> usize {
        self.ranges.len()
    }

    pub fn main(&self) -> usize {
        self.main_range
    }

    pub fn set_main(&mut self, r: usize) {
        self.main_range = r;
    }

    pub fn range(&self, r: usize) -> &SelectionRange {
        &self.ranges[r]
    }

    pub fn range_mut(&mut self, r: usize) -> &mut SelectionRange {
        &mut self.ranges[r]
    }

    pub fn range_main(&self) -> &SelectionRange {
        &self.ranges[self.main_range]
    }

    pub fn range_main_mut(&mut self) -> &mut SelectionRange {
        &mut self.ranges[self.main_range]
    }

    pub fn start(&self) -> SelectionPosition {
        if self.is_rectangular() {
            return self.range_rectangular.start();
        }
        self.ranges[self.main_range].start()
    }

    pub fn move_extends(&self) -> bool {
        self.move_extends
    }

    pub fn set_move_extends(&mut self, move_extends: bool) {
        self.move_extends = move_extends;
    }

    pub fn empty(&self) -> bool {
        self.ranges.iter().all(SelectionRange::empty)
    }

    pub fn last(&self) -> SelectionPosition {
        let mut last_position = SelectionPosition::default();
        for range in &self.ranges {
            if last_position < range.caret {
                last_position = range.caret;
            }
            if last_position < range.anchor {
                last_position = range.anchor;
            }
        }
        last_position
    }

    pub fn length(&self) -> Position {
        self.ranges.iter().fold(0, |len: Position, range| len.wrapping_add(range.length()))
    }

    pub fn move_positions(&mut self, insertion: bool, start_change: Position, length: Position) {
        for range in &mut self.ranges {
            range.move_for_insert_delete(insertion, start_change, length);
        }
        if self.sel_type == SelTypes::Rectangle {
            self.range_rectangular.move_for_insert_delete(insertion, start_change, length);
        }
    }

    /// Trims every range other than the main range by `range`, dropping ranges that
    /// become empty.
    pub fn trim_selection(&mut self, range: SelectionRange) {
        let mut i = 0;
        while i < self.ranges.len() {
            if i != self.main_range && self.ranges[i].trim(range) {
                // Trimmed to empty so remove. The original shifts the later ranges down
                // one by one and decrements the main index when the shift passes the
                // slot before it.
                let before_main = self.main_range.wrapping_sub(1);
                if before_main >= i && before_main < self.ranges.len() - 1 {
                    self.main_range = before_main;
                }
                self.ranges.remove(i);
            } else {
                i += 1;
            }
        }
    }

    pub fn trim_other_selections(&mut self, r: usize, range: SelectionRange) {
        for (i, current) in self.ranges.iter_mut().enumerate() {
            if i != r {
                current.trim(range);
            }
        }
    }

    pub fn set_selection(&mut self, range: SelectionRange) {
        self.ranges.truncate(1);
        self.ranges[0] = range;
        self.main_range = 0;
    }

    pub fn add_selection(&mut self, range: SelectionRange) {
        self.trim_selection(range);
        self.ranges.push(range);
        self.main_range = self.ranges.len() - 1;
    }

    pub fn add_selection_without_trim(&mut self, range: SelectionRange) {
        self.ranges.push(range);
        self.main_range = self.ranges.len() - 1;
    }

    pub fn drop_selection(&mut self, r: usize) {
        if self.ranges.len() > 1 && r < self.ranges.len() {
            let mut main_new = self.main_range;
            if main_new >= r {
                if main_new == 0 {
                    main_new = self.ranges.len() - 2;
                } else {
                    main_new -= 1;
                }
            }
            self.ranges.remove(r);
            self.main_range = main_new;
        }
    }

    pub fn drop_additional_ranges(&mut self) {
        self.set_selection(*self.range_main());
    }

    pub fn tentative_selection(&mut self, range: SelectionRange) {
        if !self.tentative_main {
            self.ranges_saved = self.ranges.clone();
        }
        self.ranges = self.ranges_saved.clone();
        self.add_selection(range);
        let main = self.ranges[self.main_range];
        self.trim_selection(main);
        self.tentative_main = true;
    }

    pub fn commit_tentative(&mut self) {
        self.ranges_saved.clear();
        self.tentative_main = false;
    }

    pub fn range_type(&self, r: usize) -> InSelection {
        if r == self.main() { InSelection::Main } else { InSelection::Additional }
    }

    pub fn character_in_selection(&self, pos_character: Position) -> InSelection {
        for (i, range) in self.ranges.iter().enumerate() {
            if range.contains_character(pos_character) {
                return self.range_type(i);
            }
        }
        InSelection::None
    }

    pub fn in_selection_for_eol(&self, pos: Position) -> InSelection {
        for (i, range) in self.ranges.iter().enumerate() {
            if !range.empty() && pos > range.start().position() && pos <= range.end().position() {
                return self.range_type(i);
            }
        }
        InSelection::None
    }

    pub fn virtual_space_for(&self, pos: Position) -> Position {
        let mut virtual_space = 0;
        for range in &self.ranges {
            if range.caret.position() == pos && virtual_space < range.caret.virtual_space() {
                virtual_space = range.caret.virtual_space();
            }
            if range.anchor.position() == pos && virtual_space < range.anchor.virtual_space() {
                virtual_space = range.anchor.virtual_space();
            }
        }
        virtual_space
    }

    pub fn clear(&mut self) {
        self.ranges.truncate(1);
        if self.ranges.is_empty() {
            // Only reached from a serialized selection that failed before its first
            // range; the original writes through an empty vector here.
            self.ranges.push(SelectionRange::default());
        }
        self.ranges[0].reset();
        self.ranges_saved.clear();
        self.range_rectangular.reset();
        self.main_range = 0;
        self.move_extends = false;
        self.tentative_main = false;
        self.sel_type = SelTypes::Stream;
    }

    pub fn remove_duplicates(&mut self) {
        let mut i = 0;
        while i + 1 < self.ranges.len() {
            if self.ranges[i].empty() {
                let mut j = i + 1;
                while j < self.ranges.len() {
                    if self.ranges[i] == self.ranges[j] {
                        self.ranges.remove(j);
                        if self.main_range >= j {
                            self.main_range -= 1;
                        }
                    } else {
                        j += 1;
                    }
                }
            }
            i += 1;
        }
    }

    pub fn rotate_main(&mut self) {
        self.main_range = (self.main_range + 1) % self.ranges.len();
    }

    pub fn tentative(&self) -> bool {
        self.tentative_main
    }

    pub fn ranges_copy(&self) -> Vec<SelectionRange> {
        self.ranges.clone()
    }

    pub fn set_ranges(&mut self, ranges_to_set: &[SelectionRange]) {
        self.ranges = ranges_to_set.to_vec();
    }

    /// Moves every position beyond `length` back to it. This may be needed when
    /// applying a persisted selection onto a document that has been shortened.
    pub fn truncate(&mut self, length: Position) {
        for range in &mut self.ranges {
            range.truncate(length);
        }
        // Above may have made some non-unique empty ranges.
        self.remove_duplicates();
        self.range_rectangular.truncate(length);
    }
}

/// `Selection::ToString`, the serialized form read by `Selection::from_serialized`.
impl fmt::Display for Selection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.sel_type {
            SelTypes::Rectangle => f.write_str("R")?,
            SelTypes::Lines => f.write_str("L")?,
            SelTypes::Thin => f.write_str("T")?,
            // No handling of none as not a real value of enumeration, just used for
            // empty arguments. No prefix.
            SelTypes::None | SelTypes::Stream => {}
        }
        if self.main_range > 0 {
            write!(f, "#{},", self.main_range)?;
        }
        if self.is_rectangular() {
            write!(f, "{}", self.range_rectangular)?;
        } else {
            for (r, range) in self.ranges.iter().enumerate() {
                if r > 0 {
                    f.write_str(",")?;
                }
                write!(f, "{range}")?;
            }
        }
        Ok(())
    }
}
