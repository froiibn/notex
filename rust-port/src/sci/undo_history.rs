// Rust port of Scintilla's UndoHistory.h and UndoHistory.cxx: manages undo for the
// document.
// Copyright 1998-2024 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file describes the conditions under which this software may be distributed.

use std::cell::Cell;

use super::{Position, RuntimeError};

/// `ActionType`. The original stores it in a 4-bit field and
/// `PushUndoActionType` accepts any value, so this is the raw 4-bit value with
/// names for the three kinds Scintilla itself creates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ActionType(u8);

impl ActionType {
    pub const INSERT: Self = Self(0);
    pub const REMOVE: Self = Self(1);
    pub const CONTAINER: Self = Self(2);

    /// Store a value the way the 4-bit field `at` does.
    pub const fn from_bits(value: i32) -> Self {
        Self((value & 0xF) as u8)
    }

    pub const fn bits(self) -> i32 {
        self.0 as i32
    }
}

/// Actions are used to return the information required to report one undo/redo step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Action<'a> {
    pub at: ActionType,
    pub may_coalesce: bool,
    pub position: Position,
    /// The text of the step; empty where the original has a null pointer.
    pub data: &'a [u8],
    pub len_data: Position,
}

const BYTE_MASK: usize = 0xFF;
const BYTE_BITS: usize = 8;

fn read_value(bytes: &[u8]) -> usize {
    bytes.iter().fold(0, |value, &byte| (value << BYTE_BITS) + usize::from(byte))
}

fn write_value(bytes: &mut [u8], mut value: usize) {
    for byte in bytes.iter_mut().rev() {
        *byte = (value & BYTE_MASK) as u8;
        value >>= BYTE_BITS;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SizeMax {
    size: usize,
    max_value: usize,
}

const fn element_for_value(mut value: usize) -> SizeMax {
    let mut max_n = BYTE_MASK;
    let mut i = 1;
    while value > BYTE_MASK {
        i += 1;
        value >>= BYTE_BITS;
        max_n = (max_n << BYTE_BITS) + BYTE_MASK;
    }
    SizeMax { size: i, max_value: max_n }
}

/// A vector of unsigned integers that uses elements sized to hold the largest
/// value. If an undo history only contains short insertions and deletions the
/// lengths vector may only use 1 or 2 bytes for each length.
#[derive(Debug, Clone)]
pub struct ScaledVector {
    element: SizeMax,
    bytes: Vec<u8>,
}

impl Default for ScaledVector {
    fn default() -> Self {
        Self { element: SizeMax { size: 1, max_value: BYTE_MASK }, bytes: Vec::new() }
    }
}

impl ScaledVector {
    pub fn size(&self) -> usize {
        self.bytes.len() / self.element.size
    }

    pub fn value_at(&self, index: usize) -> usize {
        let start = index * self.element.size;
        self.bytes.get(start..start + self.element.size).map_or(0, read_value)
    }

    pub fn signed_value_at(&self, index: usize) -> isize {
        self.value_at(index) as isize
    }

    pub fn set_value_at(&mut self, index: usize, value: usize) {
        // Check if value fits, if not then expand
        if value > self.element.max_value {
            let element_for_value = element_for_value(value);
            let length = self.bytes.len() / self.element.size;
            let mut bytes_new = vec![0; element_for_value.size * length];
            for i in 0..length {
                let source = &self.bytes[i * self.element.size..(i + 1) * self.element.size];
                let destination_end = (i + 1) * element_for_value.size;
                bytes_new[destination_end - self.element.size..destination_end].copy_from_slice(source);
            }
            self.bytes = bytes_new;
            self.element = element_for_value;
        }
        let start = index * self.element.size;
        if let Some(slot) = self.bytes.get_mut(start..start + self.element.size) {
            write_value(slot, value);
        }
    }

    pub fn clear_value_at(&mut self, index: usize) {
        // 0 fits in any size element so no expansion needed
        let start = index * self.element.size;
        if let Some(slot) = self.bytes.get_mut(start..start + self.element.size) {
            write_value(slot, 0);
        }
    }

    pub fn clear(&mut self) {
        self.bytes.clear();
    }

    pub fn truncate(&mut self, length: usize) {
        self.bytes.truncate(length * self.element.size);
    }

    pub fn re_size(&mut self, length: usize) {
        self.bytes.resize(length * self.element.size, 0);
    }

    pub fn push_back(&mut self) {
        self.bytes.resize(self.bytes.len() + self.element.size, 0);
    }

    /// For testing.
    pub fn size_in_bytes(&self) -> usize {
        self.bytes.len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UndoActionType {
    pub at: ActionType,
    pub may_coalesce: bool,
}

#[derive(Debug, Default)]
pub struct UndoActions {
    pub types: Vec<UndoActionType>,
    pub positions: ScaledVector,
    pub lengths: ScaledVector,
}

impl UndoActions {
    pub fn truncate(&mut self, length: usize) {
        self.types.truncate(length);
        self.positions.truncate(length);
        self.lengths.truncate(length);
    }

    pub fn push_back(&mut self) {
        self.types.push(UndoActionType::default());
        self.positions.push_back();
        self.lengths.push_back();
    }

    pub fn clear(&mut self) {
        self.types.clear();
        self.positions.clear();
        self.lengths.clear();
    }

    pub fn s_size(&self) -> isize {
        self.types.len() as isize
    }

    pub fn create(&mut self, index: usize, at: ActionType, position: Position, len_data: Position, may_coalesce: bool) {
        if let Some(slot) = self.types.get_mut(index) {
            *slot = UndoActionType { at, may_coalesce };
        }
        self.positions.set_value_at(index, position as usize);
        self.lengths.set_value_at(index, len_data as usize);
    }

    pub fn at_start(&self, index: usize) -> bool {
        if index == 0 {
            return true;
        }
        !self.types[index - 1].may_coalesce
    }

    pub fn length_to(&self, index: usize) -> usize {
        (0..index.min(self.types.len())).fold(0usize, |sum, act| sum.wrapping_add(self.lengths.value_at(act)))
    }

    pub fn position(&self, action: i32) -> Position {
        self.positions.signed_value_at(action as usize)
    }

    pub fn length(&self, action: i32) -> Position {
        self.lengths.signed_value_at(action as usize)
    }

    fn type_at(&self, action: i32) -> UndoActionType {
        usize::try_from(action).ok().and_then(|index| self.types.get(index)).copied().unwrap_or_default()
    }

    fn type_at_mut(&mut self, action: i32) -> Option<&mut UndoActionType> {
        usize::try_from(action).ok().and_then(|index| self.types.get_mut(index))
    }
}

/// The text of insertions and deletions, as one stack.
#[derive(Debug, Default)]
pub struct ScrapStack {
    stack: Vec<u8>,
    current: usize,
}

impl ScrapStack {
    pub fn clear(&mut self) {
        self.stack.clear();
        self.current = 0;
    }

    /// Push text at the current point and return where it starts.
    pub fn push(&mut self, text: &[u8]) -> usize {
        if self.current < self.stack.len() {
            self.stack.truncate(self.current);
        }
        self.stack.extend_from_slice(text);
        self.current = self.stack.len();
        self.current - text.len()
    }

    pub fn set_current(&mut self, position: usize) {
        self.current = position;
    }

    pub fn move_forward(&mut self, length: usize) {
        if self.current + length <= self.stack.len() {
            self.current += length;
        }
    }

    pub fn move_back(&mut self, length: usize) {
        if self.current >= length {
            self.current -= length;
        }
    }

    pub fn current(&self) -> usize {
        self.current
    }

    /// `length` bytes starting at `position`, shortened to the stored text.
    pub fn text(&self, position: usize, length: usize) -> &[u8] {
        let start = position.min(self.stack.len());
        let end = position.saturating_add(length).min(self.stack.len());
        &self.stack[start..end]
    }
}

pub const COALESCE_FLAG: i32 = 0x100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ActPos {
    act: i32,
    position: usize,
}

/// The undo history stores a sequence of user operations that represent the
/// user's view of the commands executed on the text. Each user operation contains
/// a sequence of text insertion and text deletion actions. All the user
/// operations are stored in a list of individual actions. A false `may_coalesce`
/// flag acts as an end to a user operation.
///
/// As each action is performed, it is recorded in the history. The action may
/// either become part of the current user operation or may start a new one. If a
/// compound operation has been explicitly started by `begin_undo_action` and no
/// matching `end_undo_action` (these calls nest) has been called, then the action
/// is coalesced into the current operation. Otherwise a new operation is started
/// unless it looks as if the new action is caused by the user typing or deleting
/// a stream of text.
#[derive(Debug)]
pub struct UndoHistory {
    actions: UndoActions,
    current_action: i32,
    undo_sequence_depth: i32,
    save_point: i32,
    tentative_point: i32,
    /// Never set if `save_point` is set (>= 0).
    detach: Option<i32>,
    scraps: ScrapStack,
    memory: Cell<Option<ActPos>>,
}

impl Default for UndoHistory {
    fn default() -> Self {
        Self::new()
    }
}

impl UndoHistory {
    pub fn new() -> Self {
        Self {
            actions: UndoActions::default(),
            current_action: 0,
            undo_sequence_depth: 0,
            save_point: 0,
            tentative_point: -1,
            detach: None,
            scraps: ScrapStack::default(),
            memory: Cell::new(None),
        }
    }

    fn previous_action(&self) -> i32 {
        self.current_action - 1
    }

    /// Record an action. `start_sequence` reports whether the action starts a new
    /// user operation. Returns where the stored copy of `data` starts (see
    /// `scrap_text`), or `None` for an action without text, where the original
    /// returns a null pointer.
    pub fn append_action(
        &mut self,
        at: ActionType,
        position: Position,
        data: &[u8],
        start_sequence: &mut bool,
        mut may_coalesce: bool,
    ) -> Option<usize> {
        if self.current_action < self.save_point {
            self.save_point = -1;
            if self.detach.is_none() {
                self.detach = Some(self.current_action);
            }
        } else if self.detach.is_some_and(|detach| detach > self.current_action) {
            self.detach = Some(self.current_action);
        }
        if self.undo_sequence_depth > 0 {
            // Actions not at top level are always coalesced unless this is after return to top level
            may_coalesce = true;
        }
        let length_data = data.len() as Position;
        let mut coalesce = true;
        if self.current_action >= 1 {
            let mut target_act = self.current_action - 1;
            if self.undo_sequence_depth == 0 {
                // Top level actions may not always be coalesced.
                // Container actions may forward the coalesce state of Scintilla Actions.
                while target_act > 0
                    && self.actions.type_at(target_act).at == ActionType::CONTAINER
                    && self.actions.type_at(target_act).may_coalesce
                {
                    target_act -= 1;
                }
                let target = self.actions.type_at(target_act);
                // See if current action can be coalesced into previous action.
                // Will work if both are inserts or deletes and position is same.
                if self.current_action == self.save_point
                    || self.current_action == self.tentative_point
                    || !may_coalesce
                    || !target.may_coalesce
                {
                    coalesce = false;
                } else if at == ActionType::CONTAINER || target.at == ActionType::CONTAINER {
                    // A coalescible containerAction
                } else if at != target.at {
                    coalesce = false;
                } else if at == ActionType::INSERT
                    && position != self.actions.position(target_act) + self.actions.length(target_act)
                {
                    // Insertions must be immediately after to coalesce
                    coalesce = false;
                } else if at == ActionType::REMOVE {
                    if length_data == 1 || length_data == 2 {
                        if position + length_data == self.actions.position(target_act) {
                            // Backspace -> OK
                        } else if position == self.actions.position(target_act) {
                            // Delete -> OK
                        } else {
                            // Removals must be at same position to coalesce
                            coalesce = false;
                        }
                    } else {
                        // Removals must be of one character to coalesce
                        coalesce = false;
                    }
                } else {
                    // Action coalesced.
                }
            } else if !self.actions.type_at(target_act).may_coalesce {
                // Actions not at top level are always coalesced unless this is after return to top level
                coalesce = false;
            }
        } else {
            coalesce = false;
        }
        *start_sequence = !coalesce;
        // Maybe close previous action
        if self.current_action > 0
            && *start_sequence
            && let Some(previous) = self.actions.type_at_mut(self.previous_action())
        {
            previous.may_coalesce = false;
        }
        let data_new = if length_data != 0 { Some(self.scraps.push(data)) } else { None };
        if self.current_action as isize >= self.actions.s_size() {
            self.actions.push_back();
        } else {
            self.actions.truncate(self.current_action as usize + 1);
        }
        self.actions.create(self.current_action as usize, at, position, length_data, may_coalesce);
        self.current_action += 1;
        data_new
    }

    /// Stored undo text: `length` bytes from `start` in the scrap stack.
    pub fn scrap_text(&self, start: usize, length: usize) -> &[u8] {
        self.scraps.text(start, length)
    }

    pub fn begin_undo_action(&mut self, may_coalesce: bool) {
        if self.undo_sequence_depth == 0
            && self.current_action > 0
            && let Some(previous) = self.actions.type_at_mut(self.previous_action())
        {
            previous.may_coalesce = may_coalesce;
        }
        self.undo_sequence_depth += 1;
    }

    pub fn end_undo_action(&mut self) {
        // The original only asserts depth > 0 in debug builds; release builds go negative.
        self.undo_sequence_depth -= 1;
        if self.undo_sequence_depth == 0
            && self.current_action > 0
            && let Some(previous) = self.actions.type_at_mut(self.previous_action())
        {
            previous.may_coalesce = false;
        }
    }

    pub fn undo_sequence_depth(&self) -> i32 {
        self.undo_sequence_depth
    }

    pub fn after_undo_sequence_start(&self) -> bool {
        if self.current_action == 0 {
            return false;
        }
        // Count back to last sequence start?
        !self.actions.at_start((self.current_action - 1) as usize)
    }

    pub fn drop_undo_sequence(&mut self) {
        self.undo_sequence_depth = 0;
    }

    pub fn delete_undo_history(&mut self) {
        self.actions.clear();
        self.current_action = 0;
        self.save_point = 0;
        self.tentative_point = -1;
        self.scraps.clear();
        self.memory.set(None);
    }

    pub fn actions(&self) -> i32 {
        self.actions.s_size() as i32
    }

    /// Set the save point to an action. The save point is a marker in the undo
    /// stack where the container has stated that the buffer was saved. Undo and
    /// redo can move over the save point.
    pub fn set_save_point_at(&mut self, action: i32) {
        self.save_point = action;
    }

    pub fn save_point(&self) -> i32 {
        self.save_point
    }

    pub fn set_save_point(&mut self) {
        self.save_point = self.current_action;
        self.detach = None;
    }

    pub fn is_save_point(&self) -> bool {
        self.save_point == self.current_action
    }

    pub fn before_save_point(&self) -> bool {
        self.save_point < 0 || self.save_point > self.current_action
    }

    pub fn previous_before_save_point(&self) -> bool {
        self.save_point < 0 || self.save_point >= self.current_action
    }

    pub fn before_reachable_save_point(&self) -> bool {
        self.save_point > 0 && self.save_point > self.current_action
    }

    pub fn after_save_point(&self) -> bool {
        self.save_point >= 0 && self.save_point <= self.current_action
    }

    /// The detach point is the last action that was before an inaccessible
    /// missing save point.
    pub fn set_detach_point(&mut self, action: i32) {
        self.detach = if action == -1 { None } else { Some(action) };
    }

    pub fn detach_point(&self) -> i32 {
        self.detach.unwrap_or(-1)
    }

    pub fn after_detach_point(&self) -> bool {
        self.detach.is_some_and(|detach| detach < self.current_action)
    }

    pub fn after_or_at_detach_point(&self) -> bool {
        self.detach.is_some_and(|detach| detach <= self.current_action)
    }

    pub fn delta(&self, action: i32) -> isize {
        let mut size_change: isize = 0;
        for act in 0..action.min(self.actions()) {
            let length_change = self.actions.length(act);
            if self.actions.type_at(act).at == ActionType::INSERT {
                size_change += length_change;
            } else {
                size_change -= length_change;
            }
        }
        size_change
    }

    /// Check history for validity.
    pub fn validate(&self, length_document: isize) -> bool {
        let size_change = self.delta(self.current_action);
        if size_change > length_document {
            // Current document size too small for changes made in undo history.
            return false;
        }
        let length_original = length_document - size_change;
        let mut length_current = length_original;
        for act in 0..self.actions() {
            let length_change = self.actions.length(act);
            if self.actions.position(act) > length_current {
                // Change outside document.
                return false;
            }
            if self.actions.type_at(act).at == ActionType::INSERT {
                length_current += length_change;
            } else {
                length_current -= length_change;
            }
            if length_current < 0 {
                return false;
            }
        }
        true
    }

    /// Make `action` the current action. An action outside `0 ..= actions()`
    /// is treated as an invalid history (the original reads past its arrays).
    pub fn set_current(&mut self, action: i32, length_document: isize) -> Result<(), RuntimeError> {
        // Find position in scraps for action
        self.memory.set(None);
        let in_range = (0..=self.actions()).contains(&action);
        let length_sum = if in_range { self.actions.length_to(action as usize) } else { 0 };
        self.scraps.set_current(length_sum);
        self.current_action = action;
        if !in_range || !self.validate(length_document) {
            self.current_action = 0;
            self.delete_undo_history();
            return Err(RuntimeError("UndoHistory::SetCurrent: invalid undo history."));
        }
        Ok(())
    }

    pub fn current(&self) -> i32 {
        self.current_action
    }

    pub fn type_of(&self, action: i32) -> i32 {
        let action_type = self.actions.type_at(action);
        let open = if action_type.may_coalesce { COALESCE_FLAG } else { 0 };
        action_type.at.bits() | open
    }

    pub fn position(&self, action: i32) -> Position {
        self.actions.position(action)
    }

    pub fn length(&self, action: i32) -> Position {
        self.actions.length(action)
    }

    /// The text of an action. Assumes the first call after any changes is for
    /// action 0, as the original does.
    pub fn text(&self, action: i32) -> &[u8] {
        if action == 0 {
            self.memory.set(None);
        }
        let mut act = 0;
        let mut position: usize = 0;
        if let Some(memory) = self.memory.get().filter(|memory| memory.act <= action) {
            act = memory.act;
            position = memory.position;
        }
        while act < action {
            position = position.wrapping_add(self.actions.length(act) as usize);
            act += 1;
        }
        let length = self.actions.length(action) as usize;
        self.memory.set(Some(ActPos { act: action, position }));
        self.scraps.text(position, length)
    }

    pub fn push_undo_action_type(&mut self, action_type: i32, position: Position) {
        self.actions.push_back();
        self.actions.create(
            (self.actions.s_size() - 1) as usize,
            ActionType::from_bits(action_type & BYTE_MASK as i32),
            position,
            0,
            action_type & COALESCE_FLAG != 0,
        );
    }

    pub fn change_last_undo_action_text(&mut self, text: &[u8]) {
        let Some(last) = self.actions.types.len().checked_sub(1) else {
            return;
        };
        debug_assert_eq!(self.actions.lengths.value_at(last), 0);
        self.actions.lengths.set_value_at(last, text.len());
        self.scraps.push(text);
    }

    // Tentative actions are used for input composition so that it can be undone cleanly

    pub fn set_tentative(&mut self, action: i32) {
        self.tentative_point = action;
    }

    pub fn tentative_point(&self) -> i32 {
        self.tentative_point
    }

    pub fn tentative_start(&mut self) {
        self.tentative_point = self.current_action;
    }

    pub fn tentative_commit(&mut self) {
        self.tentative_point = -1;
        // Truncate undo history
        self.actions.truncate(self.current_action.max(0) as usize);
    }

    pub fn tentative_active(&self) -> bool {
        self.tentative_point >= 0
    }

    pub fn tentative_steps(&self) -> i32 {
        // Drop any trailing startAction
        if self.tentative_point >= 0 {
            return self.current_action - self.tentative_point;
        }
        -1
    }

    /// To perform an undo, `start_undo` is called to retrieve the number of steps,
    /// then the undo step is performed that many times. Similarly for redo.
    pub fn can_undo(&self) -> bool {
        self.current_action > 0 && self.actions.s_size() != 0
    }

    pub fn start_undo(&self) -> i32 {
        debug_assert!(self.current_action >= 0);
        // Count the steps in this action
        if self.current_action <= 0 {
            return 0;
        }
        let mut act = self.current_action - 1;
        while act > 0 && !self.actions.at_start(act as usize) {
            act -= 1;
        }
        self.current_action - act
    }

    fn action_at(&self, action: i32, data_start: usize) -> Action<'_> {
        let action_type = self.actions.type_at(action);
        let len_data = self.actions.length(action);
        Action {
            at: action_type.at,
            may_coalesce: action_type.may_coalesce,
            position: self.actions.position(action),
            data: if len_data != 0 { self.scraps.text(data_start, len_data as usize) } else { &[] },
            len_data,
        }
    }

    pub fn get_undo_step(&self) -> Action<'_> {
        let previous_action = self.previous_action();
        let len_data = self.actions.length(previous_action) as usize;
        self.action_at(previous_action, self.scraps.current().wrapping_sub(len_data))
    }

    pub fn completed_undo_step(&mut self) {
        self.scraps.move_back(self.actions.length(self.previous_action()) as usize);
        self.current_action -= 1;
    }

    pub fn can_redo(&self) -> bool {
        self.actions.s_size() > self.current_action as isize
    }

    pub fn start_redo(&self) -> i32 {
        // Count the steps in this action
        if self.current_action as isize >= self.actions.s_size() {
            // Already at end so can't redo
            return 0;
        }
        // Slightly unusual logic handles case where last action still has
        // mayCoalesce. Could set mayCoalesce of last action to false in StartUndo
        // but this state is visible to applications so should not be changed.
        let max_action = self.actions() - 1;
        let mut act = self.current_action;
        while act <= max_action && self.actions.type_at(act).may_coalesce {
            act += 1;
        }
        act = act.min(max_action);
        act - self.current_action + 1
    }

    pub fn get_redo_step(&self) -> Action<'_> {
        self.action_at(self.current_action, self.scraps.current())
    }

    pub fn completed_redo_step(&mut self) {
        self.scraps.move_forward(self.actions.length(self.current_action) as usize);
        self.current_action += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn append(uh: &mut UndoHistory, at: ActionType, position: Position, data: &[u8]) -> bool {
        let mut start_sequence = false;
        uh.append_action(at, position, data, &mut start_sequence, true);
        start_sequence
    }

    #[test]
    fn typing_coalesces_until_save_point() {
        let mut uh = UndoHistory::new();
        assert!(append(&mut uh, ActionType::INSERT, 0, b"a"));
        assert!(!append(&mut uh, ActionType::INSERT, 1, b"b"));
        assert!(append(&mut uh, ActionType::INSERT, 5, b"c"));
        uh.set_save_point();
        assert!(append(&mut uh, ActionType::INSERT, 6, b"d"));
        assert_eq!(uh.start_undo(), 1);
        let step = uh.get_undo_step();
        assert_eq!((step.at, step.position, step.data), (ActionType::INSERT, 6, &b"d"[..]));
        uh.completed_undo_step();
        assert!(uh.is_save_point());
        uh.completed_undo_step();
        assert_eq!(uh.start_undo(), 2);
        assert_eq!(uh.get_undo_step().data, b"b");
        assert_eq!(uh.start_redo(), 1);
        assert_eq!(uh.get_redo_step().data, b"c");
        assert_eq!(uh.text(0), b"a");
        assert_eq!(uh.text(3), b"d");
    }

    #[test]
    fn backspace_and_delete_coalesce() {
        let mut uh = UndoHistory::new();
        assert!(append(&mut uh, ActionType::REMOVE, 5, b"x"));
        assert!(!append(&mut uh, ActionType::REMOVE, 4, b"y"));
        assert!(!append(&mut uh, ActionType::REMOVE, 4, b"zz"));
        assert!(append(&mut uh, ActionType::REMOVE, 4, b"long"));
        assert!(append(&mut uh, ActionType::INSERT, 4, b"i"));
        uh.begin_undo_action(false);
        assert!(append(&mut uh, ActionType::INSERT, 9, b"j"));
        assert!(!append(&mut uh, ActionType::REMOVE, 0, b"kkk"));
        uh.end_undo_action();
        assert_eq!(uh.start_undo(), 2);
        assert_eq!(uh.type_of(0), COALESCE_FLAG | 1);
        assert_eq!(uh.type_of(6), 1);
    }

    #[test]
    fn scaled_vector_widens_elements() {
        let mut sv = ScaledVector::default();
        sv.push_back();
        sv.push_back();
        sv.set_value_at(0, 200);
        sv.set_value_at(1, 70_000);
        assert_eq!(sv.size_in_bytes(), 6);
        assert_eq!((sv.value_at(0), sv.value_at(1)), (200, 70_000));
        sv.set_value_at(0, usize::MAX - 5);
        assert_eq!(sv.signed_value_at(0), -6);
        assert_eq!(sv.value_at(1), 70_000);
    }

    #[test]
    fn pushed_types_keep_four_bits() {
        let mut uh = UndoHistory::new();
        uh.push_undo_action_type(0x113, 7);
        uh.change_last_undo_action_text(b"abc");
        assert_eq!(uh.type_of(0), COALESCE_FLAG | 3);
        assert_eq!((uh.position(0), uh.length(0), uh.text(0)), (7, 3, &b"abc"[..]));
        assert!(uh.set_current(1, 0).is_err());
        assert_eq!(uh.actions(), 0);
    }
}
