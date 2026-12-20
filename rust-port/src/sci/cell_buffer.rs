// Rust port of Scintilla's CellBuffer.h and CellBuffer.cxx: manages the text of the
// document, with its styles, line starts, UTF-16/UTF-32 line indexes, undo and
// change history.
// Copyright 1998-2004 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file describes the conditions under which this software may be distributed.

use std::fmt;

use super::change_history::ChangeHistory;
use super::partitioning::{PartitionInt, Partitioning};
use super::scintilla_types::sci_enum;
use super::split_vector::SplitVector;
use super::undo_history::{Action, ActionType, UndoHistory, COALESCE_FLAG};
use super::uni_conversion::{
    utf8_classify, utf8_is_ascii, utf8_is_multibyte_line_end, utf8_is_nel, utf8_is_separator, utf8_is_trail_byte,
    utf8_is_valid, FIRST_LSPS, FIRST_NEL, LAST_LS, LAST_NEL, LAST_PS, MID_LSPS, UTF8_MASK_INVALID, UTF8_MASK_WIDTH,
    UTF8_MAX_BYTES, UTF8_NEL_LENGTH, UTF8_SEPARATOR_LENGTH,
};
use super::{Line, Position, RuntimeError, INVALID_POSITION};

sci_enum!(
    /// `Scintilla::LineEndType`: the line ends the buffer recognises.
    LineEndType { Default = 0, Unicode = 1 }
);

/// `Scintilla::LineCharacterIndexType` bit set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LineCharacterIndexType(pub i32);

impl LineCharacterIndexType {
    pub const NONE: Self = Self(0);
    pub const UTF32: Self = Self(1);
    pub const UTF16: Self = Self(2);

    pub const fn contains(self, flag: Self) -> bool {
        self.0 & flag.0 == flag.0
    }
}

impl std::ops::BitOr for LineCharacterIndexType {
    type Output = Self;
    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Interface to per-line data that wants to see each line insertion and deletion.
pub trait PerLine {
    fn init(&mut self);
    fn insert_line(&mut self, line: Line);
    fn insert_lines(&mut self, line: Line, lines: Line);
    fn remove_line(&mut self, line: Line);
    /// The concrete per-line data, for an owner that installed it in the buffer
    /// (the document keeps its markers, levels and annotations this way).
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        None
    }
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        None
    }
}

/// Owned per-line data, if any. The original holds a non-owning pointer.
pub type PerLineSlot = Option<Box<dyn PerLine>>;

/// A view of the whole text as the two segments either side of the gap.
#[derive(Clone, Copy, Default)]
pub struct SplitView<'a> {
    pub segment1: &'a [u8],
    pub segment2: &'a [u8],
}

impl SplitView<'_> {
    /// Total length of the view.
    pub fn length(&self) -> usize {
        self.segment1.len() + self.segment2.len()
    }

    pub fn char_at(&self, position: usize) -> u8 {
        if position < self.segment1.len() {
            return self.segment1[position];
        }
        self.segment2.get(position - self.segment1.len()).copied().unwrap_or(0)
    }
}

impl PartialEq for SplitView<'_> {
    /// Same storage, as the original compares pointers and lengths.
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.segment1, other.segment1) && std::ptr::eq(self.segment2, other.segment2)
    }
}

impl fmt::Debug for SplitView<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SplitView").field("length1", &self.segment1.len()).field("length", &self.length()).finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChangedRange {
    pub start: Position,
    pub end: Position,
}

impl Default for ChangedRange {
    fn default() -> Self {
        Self { start: INVALID_POSITION, end: INVALID_POSITION }
    }
}

impl ChangedRange {
    pub fn new(start: Position, end: Position) -> Self {
        Self { start, end }
    }

    pub fn is_empty(&self) -> bool {
        self.start < 0
    }

    pub fn merge(&mut self, cr2: &ChangedRange) {
        if cr2.start >= 0 {
            if self.start < 0 {
                *self = *cr2;
            } else {
                self.end = cr2.end;
            }
        }
    }
}

/// Measures the number of characters in a string divided into those from the
/// Basic Multilingual Plane and those from other planes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CountWidths {
    pub count_base_plane: Position,
    pub count_other_planes: Position,
}

impl std::ops::Neg for CountWidths {
    type Output = Self;
    fn neg(self) -> Self {
        Self { count_base_plane: -self.count_base_plane, count_other_planes: -self.count_other_planes }
    }
}

impl CountWidths {
    pub fn width_utf32(&self) -> Position {
        // All code points take one code unit in UTF-32.
        self.count_base_plane + self.count_other_planes
    }

    pub fn width_utf16(&self) -> Position {
        // UTF-16 takes 2 code units for other planes
        self.count_base_plane + 2 * self.count_other_planes
    }

    pub fn count_char(&mut self, len_char: i32) {
        if len_char == 4 {
            self.count_other_planes += 1;
        } else {
            self.count_base_plane += 1;
        }
    }
}

fn count_character_widths_utf8(mut text: &[u8]) -> CountWidths {
    let mut cw = CountWidths::default();
    while !text.is_empty() {
        let utf8_status = utf8_classify(text);
        let len_char = utf8_status & UTF8_MASK_WIDTH;
        cw.count_char(len_char);
        text = &text[len_char as usize..];
    }
    cw
}

/// The line vector contains information about each of the lines in a cell buffer
/// (`ILineVector`).
trait LineVectorOps {
    fn init(&mut self, per_line: &mut PerLineSlot);
    fn insert_text(&mut self, line: Line, delta: Position);
    fn insert_line(&mut self, line: Line, position: Position, line_start: bool, per_line: &mut PerLineSlot);
    fn insert_lines(&mut self, line: Line, positions: &[Position], line_start: bool, per_line: &mut PerLineSlot);
    fn set_line_start(&mut self, line: Line, position: Position);
    fn remove_line(&mut self, line: Line, per_line: &mut PerLineSlot);
    fn lines(&self) -> Line;
    fn allocate_lines(&mut self, lines: Line);
    fn line_from_position(&self, pos: Position) -> Line;
    fn line_start(&self, line: Line) -> Position;
    fn insert_characters(&mut self, line: Line, delta: CountWidths);
    fn set_line_characters_width(&mut self, line: Line, width: CountWidths);
    fn line_character_index(&self) -> LineCharacterIndexType;
    fn allocate_line_character_index(&mut self, line_character_index: LineCharacterIndexType, lines: Line) -> bool;
    fn release_line_character_index(&mut self, line_character_index: LineCharacterIndexType) -> bool;
    fn index_line_start(&self, line: Line, line_character_index: LineCharacterIndexType) -> Position;
    fn line_from_position_index(&self, pos: Position, line_character_index: LineCharacterIndexType) -> Line;
}

/// Line starts measured in UTF-16 or UTF-32 code units.
#[derive(Debug)]
struct LineStartIndex<P> {
    ref_count: i32,
    starts: Partitioning<P>,
}

impl<P: PartitionInt> LineStartIndex<P> {
    fn new() -> Self {
        // Minimal initial allocation
        Self { ref_count: 0, starts: Partitioning::new(4) }
    }

    fn allocate(&mut self, lines: Line) -> bool {
        self.ref_count += 1;
        let mut length = self.starts.position_from_partition(self.starts.partitions()).to_isize();
        let mut line = self.starts.partitions().to_isize();
        while line < lines {
            // Produce an ascending sequence that will be filled in with correct widths later
            length += 1;
            self.starts.insert_partition(P::from_isize(line), P::from_isize(length));
            line += 1;
        }
        self.ref_count == 1
    }

    fn release(&mut self) -> bool {
        if self.ref_count == 1 {
            self.starts.delete_all();
        }
        self.ref_count -= 1;
        self.ref_count == 0
    }

    fn active(&self) -> bool {
        self.ref_count > 0
    }

    fn line_width(&self, line: Line) -> Position {
        let line = P::from_isize(line);
        (self.starts.position_from_partition(line + P::ONE) - self.starts.position_from_partition(line)).to_isize()
    }

    fn set_line_width(&mut self, line: Line, width: Position) {
        let width_current = self.line_width(line);
        self.starts.insert_text(P::from_isize(line), P::from_isize(width - width_current));
    }

    fn allocate_lines(&mut self, lines: Line) {
        if lines > self.starts.partitions().to_isize() {
            self.starts.re_allocate(lines);
        }
    }

    fn insert_lines(&mut self, line: Line, lines: Line) {
        // Insert multiple lines with each temporarily 1 character wide.
        // The line widths will be fixed up by later measuring code.
        let line_as_pos = P::from_isize(line);
        let line_start = self.starts.position_from_partition(line_as_pos - P::ONE) + P::ONE;
        let mut l = P::ZERO;
        while l < P::from_isize(lines) {
            self.starts.insert_partition(line_as_pos + l, line_start + l);
            l += P::ONE;
        }
    }
}

#[derive(Debug)]
struct LineVector<P> {
    starts: Partitioning<P>,
    starts_utf16: LineStartIndex<P>,
    starts_utf32: LineStartIndex<P>,
    active_indices: LineCharacterIndexType,
}

impl<P: PartitionInt> LineVector<P> {
    const INITIAL_SIZE: usize = 0x100;

    fn new() -> Self {
        Self {
            starts: Partitioning::new(Self::INITIAL_SIZE),
            starts_utf16: LineStartIndex::new(),
            starts_utf32: LineStartIndex::new(),
            active_indices: LineCharacterIndexType::NONE,
        }
    }

    fn set_active_indices(&mut self) {
        let utf32 = if self.starts_utf32.active() { LineCharacterIndexType::UTF32 } else { LineCharacterIndexType::NONE };
        let utf16 = if self.starts_utf16.active() { LineCharacterIndexType::UTF16 } else { LineCharacterIndexType::NONE };
        self.active_indices = utf32 | utf16;
    }

    fn pos_cast(pos: Position) -> P {
        P::from_isize(pos)
    }
}

impl<P: PartitionInt> LineVectorOps for LineVector<P> {
    fn init(&mut self, per_line: &mut PerLineSlot) {
        self.starts.delete_all();
        if let Some(per_line) = per_line {
            per_line.init();
        }
        self.starts_utf32.starts.delete_all();
        self.starts_utf16.starts.delete_all();
    }

    fn insert_text(&mut self, line: Line, delta: Position) {
        self.starts.insert_text(Self::pos_cast(line), Self::pos_cast(delta));
    }

    fn insert_line(&mut self, mut line: Line, position: Position, line_start: bool, per_line: &mut PerLineSlot) {
        let line_as_pos = Self::pos_cast(line);
        self.starts.insert_partition(line_as_pos, Self::pos_cast(position));
        if self.active_indices != LineCharacterIndexType::NONE {
            if self.active_indices.contains(LineCharacterIndexType::UTF32) {
                self.starts_utf32.insert_lines(line, 1);
            }
            if self.active_indices.contains(LineCharacterIndexType::UTF16) {
                self.starts_utf16.insert_lines(line, 1);
            }
        }
        if let Some(per_line) = per_line {
            if line > 0 && line_start {
                line -= 1;
            }
            per_line.insert_line(line);
        }
    }

    fn insert_lines(&mut self, mut line: Line, positions: &[Position], line_start: bool, per_line: &mut PerLineSlot) {
        let line_as_pos = Self::pos_cast(line);
        self.starts.insert_partitions(line_as_pos, positions);
        let lines = positions.len() as Line;
        if self.active_indices != LineCharacterIndexType::NONE {
            if self.active_indices.contains(LineCharacterIndexType::UTF32) {
                self.starts_utf32.insert_lines(line, lines);
            }
            if self.active_indices.contains(LineCharacterIndexType::UTF16) {
                self.starts_utf16.insert_lines(line, lines);
            }
        }
        if let Some(per_line) = per_line {
            if line > 0 && line_start {
                line -= 1;
            }
            per_line.insert_lines(line, lines);
        }
    }

    fn set_line_start(&mut self, line: Line, position: Position) {
        self.starts.set_partition_start_position(Self::pos_cast(line), Self::pos_cast(position));
    }

    fn remove_line(&mut self, line: Line, per_line: &mut PerLineSlot) {
        self.starts.remove_partition(Self::pos_cast(line));
        if self.active_indices.contains(LineCharacterIndexType::UTF32) {
            self.starts_utf32.starts.remove_partition(Self::pos_cast(line));
        }
        if self.active_indices.contains(LineCharacterIndexType::UTF16) {
            self.starts_utf16.starts.remove_partition(Self::pos_cast(line));
        }
        if let Some(per_line) = per_line {
            per_line.remove_line(line);
        }
    }

    fn lines(&self) -> Line {
        self.starts.partitions().to_isize()
    }

    fn allocate_lines(&mut self, lines: Line) {
        if lines > self.lines() {
            self.starts.re_allocate(lines);
            if self.active_indices.contains(LineCharacterIndexType::UTF32) {
                self.starts_utf32.allocate_lines(lines);
            }
            if self.active_indices.contains(LineCharacterIndexType::UTF16) {
                self.starts_utf16.allocate_lines(lines);
            }
        }
    }

    fn line_from_position(&self, pos: Position) -> Line {
        self.starts.partition_from_position(Self::pos_cast(pos)).to_isize()
    }

    fn line_start(&self, line: Line) -> Position {
        self.starts.position_from_partition(Self::pos_cast(line)).to_isize()
    }

    fn insert_characters(&mut self, line: Line, delta: CountWidths) {
        if self.active_indices.contains(LineCharacterIndexType::UTF32) {
            self.starts_utf32.starts.insert_text(Self::pos_cast(line), Self::pos_cast(delta.width_utf32()));
        }
        if self.active_indices.contains(LineCharacterIndexType::UTF16) {
            self.starts_utf16.starts.insert_text(Self::pos_cast(line), Self::pos_cast(delta.width_utf16()));
        }
    }

    // The original asserts that each index has as many lines as the document. An
    // application that releases an index it did not allocate breaks that, so it is not
    // asserted here.
    fn set_line_characters_width(&mut self, line: Line, width: CountWidths) {
        if self.active_indices.contains(LineCharacterIndexType::UTF32) {
            self.starts_utf32.set_line_width(line, width.width_utf32());
        }
        if self.active_indices.contains(LineCharacterIndexType::UTF16) {
            self.starts_utf16.set_line_width(line, width.width_utf16());
        }
    }

    fn line_character_index(&self) -> LineCharacterIndexType {
        self.active_indices
    }

    fn allocate_line_character_index(&mut self, line_character_index: LineCharacterIndexType, lines: Line) -> bool {
        let active_indices_start = self.active_indices;
        if line_character_index.contains(LineCharacterIndexType::UTF32) {
            self.starts_utf32.allocate(lines);
        }
        if line_character_index.contains(LineCharacterIndexType::UTF16) {
            self.starts_utf16.allocate(lines);
        }
        self.set_active_indices();
        active_indices_start != self.active_indices
    }

    fn release_line_character_index(&mut self, line_character_index: LineCharacterIndexType) -> bool {
        let active_indices_start = self.active_indices;
        if line_character_index.contains(LineCharacterIndexType::UTF32) {
            self.starts_utf32.release();
        }
        if line_character_index.contains(LineCharacterIndexType::UTF16) {
            self.starts_utf16.release();
        }
        self.set_active_indices();
        active_indices_start != self.active_indices
    }

    fn index_line_start(&self, line: Line, line_character_index: LineCharacterIndexType) -> Position {
        if line_character_index == LineCharacterIndexType::UTF32 {
            return self.starts_utf32.starts.position_from_partition(Self::pos_cast(line)).to_isize();
        }
        self.starts_utf16.starts.position_from_partition(Self::pos_cast(line)).to_isize()
    }

    fn line_from_position_index(&self, pos: Position, line_character_index: LineCharacterIndexType) -> Line {
        if line_character_index == LineCharacterIndexType::UTF32 {
            return self.starts_utf32.starts.partition_from_position(Self::pos_cast(pos)).to_isize();
        }
        self.starts_utf16.starts.partition_from_position(Self::pos_cast(pos)).to_isize()
    }
}

/// The text, its styles and its lines: everything an edit changes without undo.
struct TextStore {
    has_styles: bool,
    substance: SplitVector<u8>,
    style: SplitVector<u8>,
    utf8_substance: bool,
    utf8_line_ends: LineEndType,
    plv: Box<dyn LineVectorOps>,
    per_line: PerLineSlot,
}

impl TextStore {
    fn length(&self) -> Position {
        self.substance.length()
    }

    fn lines(&self) -> Line {
        self.plv.lines()
    }

    fn line_start(&self, line: Line) -> Position {
        if line < 0 {
            return 0;
        }
        if line >= self.lines() {
            return self.length();
        }
        self.plv.line_start(line)
    }

    fn get_char_range(&self, buffer: &mut [u8], position: Position) {
        let length_retrieve = buffer.len() as Position;
        if length_retrieve <= 0 || position < 0 {
            return;
        }
        if position + length_retrieve > self.substance.length() {
            // The original reports "Bad GetCharRange" through Platform::DebugPrintf.
            return;
        }
        self.substance.get_range(buffer, position);
    }

    fn insert_line(&mut self, line: Line, position: Position, line_start: bool) {
        self.plv.insert_line(line, position, line_start, &mut self.per_line);
    }

    fn insert_lines(&mut self, line: Line, positions: &[Position], line_start: bool) {
        self.plv.insert_lines(line, positions, line_start, &mut self.per_line);
    }

    fn remove_line(&mut self, line: Line) {
        self.plv.remove_line(line, &mut self.per_line);
    }

    fn init_lines(&mut self) {
        self.plv.init(&mut self.per_line);
    }

    fn byte(&self, position: Position) -> u8 {
        *self.substance.value_at(position)
    }

    fn utf8_line_end_overlaps(&self, position: Position) -> bool {
        let bytes = [self.byte(position - 2), self.byte(position - 1), self.byte(position), self.byte(position + 1)];
        utf8_is_separator(&bytes) || utf8_is_separator(&bytes[1..]) || utf8_is_nel(&bytes[1..])
    }

    fn utf8_is_character_boundary(&self, position: Position) -> bool {
        debug_assert!(position >= 0 && position <= self.length());
        if position > 0 {
            let mut back = Vec::with_capacity(UTF8_MAX_BYTES);
            for i in 0..UTF8_MAX_BYTES as Position {
                let pos_back = position - i;
                if pos_back < 0 {
                    return false;
                }
                back.insert(0, self.byte(pos_back));
                if !utf8_is_trail_byte(back[0]) {
                    if i > 0 {
                        // Have reached a non-trail
                        let cla = utf8_classify(&back);
                        if (cla & UTF8_MASK_INVALID) != 0 || cla as Position != i {
                            return false;
                        }
                    }
                    break;
                }
            }
        }
        if position < self.length() {
            let fore = self.byte(position);
            if utf8_is_trail_byte(fore) {
                return false;
            }
        }
        true
    }

    fn reset_line_ends(&mut self) {
        // Reinitialize line data -- too much work to preserve
        let lines = self.plv.lines();
        self.init_lines();
        self.plv.allocate_lines(lines);

        let position: Position = 0;
        let length = self.length();
        self.plv.insert_text(0, length);
        let mut line_insert: Line = 1;
        let at_line_start = true;
        let mut ch_before_prev = 0u8;
        let mut ch_prev = 0u8;
        for i in 0..length {
            let ch = self.byte(position + i);
            if ch == b'\r' {
                self.insert_line(line_insert, (position + i) + 1, at_line_start);
                line_insert += 1;
            } else if ch == b'\n' {
                if ch_prev == b'\r' {
                    // Patch up what was end of line
                    self.plv.set_line_start(line_insert - 1, (position + i) + 1);
                } else {
                    self.insert_line(line_insert, (position + i) + 1, at_line_start);
                    line_insert += 1;
                }
            } else if self.utf8_line_ends == LineEndType::Unicode && utf8_is_multibyte_line_end(ch_before_prev, ch_prev, ch) {
                self.insert_line(line_insert, (position + i) + 1, at_line_start);
                line_insert += 1;
            }
            ch_before_prev = ch_prev;
            ch_prev = ch;
        }
    }

    fn maintaining_line_character_index(&self) -> bool {
        self.plv.line_character_index() != LineCharacterIndexType::NONE
    }

    fn recalculate_index_line_starts(&mut self, line_first: Line, line_last: Line) {
        let mut text = Vec::new();
        let mut pos_line_end = self.line_start(line_first);
        for line in line_first..=line_last {
            // Find line start and end, retrieve text of line, count characters and update line width
            let pos_line_start = pos_line_end;
            pos_line_end = self.line_start(line + 1);
            let width = pos_line_end - pos_line_start;
            text.resize(width.max(0) as usize, 0);
            self.get_char_range(&mut text, pos_line_start);
            let cw = count_character_widths_utf8(&text);
            self.plv.set_line_characters_width(line, cw);
        }
    }

    /// Insert without undo.
    fn basic_insert_string(&mut self, position: Position, s: &[u8]) {
        let insert_length = s.len() as Position;
        if insert_length == 0 {
            return;
        }
        let unicode_line_ends = self.utf8_line_ends == LineEndType::Unicode;

        let ch_after = self.byte(position);
        let mut breaking_utf8_line_end = false;
        if unicode_line_ends && utf8_is_trail_byte(ch_after) {
            breaking_utf8_line_end = self.utf8_line_end_overlaps(position);
        }

        let line_position = self.plv.line_from_position(position);
        let mut line_insert = line_position + 1;

        // A simple insertion is one that inserts valid text on a single line at a character boundary
        let mut simple_insertion = false;

        let maintaining_index = self.maintaining_line_character_index();

        // Check for breaking apart a UTF-8 sequence and inserting invalid UTF-8
        if self.utf8_substance && maintaining_index {
            // Actually, don't need to check that whole insertion is valid just that
            // there are no potential fragments at ends.
            simple_insertion = self.utf8_is_character_boundary(position) && utf8_is_valid(s);
        }

        self.substance.insert_from_slice(position, s);
        if self.has_styles {
            self.style.insert_value(position, insert_length, 0);
        }

        let at_line_start = self.plv.line_start(line_insert - 1) == position;
        // Point all the lines after the insertion point further along in the buffer
        self.plv.insert_text(line_insert - 1, insert_length);
        let mut ch_before_prev = self.byte(position - 2);
        let mut ch_prev = self.byte(position - 1);
        if ch_prev == b'\r' && ch_after == b'\n' {
            // Splitting up a crlf pair at position
            self.insert_line(line_insert, position, false);
            line_insert += 1;
        }
        if breaking_utf8_line_end {
            self.remove_line(line_insert);
        }

        const POSITION_BLOCK_SIZE: usize = 128;
        let mut positions = [0 as Position; POSITION_BLOCK_SIZE];
        let mut n_positions = 0;
        let line_start = line_insert;

        // Indexes into s: end is the last byte, ptr the next byte to read.
        let end = s.len() - 1;
        let mut ptr = 0;
        let mut ch: u8;

        if ch_prev == b'\r' && s[ptr] == b'\n' {
            ptr += 1;
            // Patch up what was end of line
            self.plv.set_line_start(line_insert - 1, position + ptr as Position);
            simple_insertion = false;
        }

        if ptr < end {
            let mut eol_table = [0u8; 0x100];
            eol_table[usize::from(b'\n')] = 1;
            eol_table[usize::from(b'\r')] = 2;
            if unicode_line_ends {
                // LS, PS and NEL
                eol_table[usize::from(LAST_NEL)] = 4;
                eol_table[usize::from(LAST_LS)] = 3;
                eol_table[usize::from(LAST_PS)] = 3;
            }

            loop {
                // Many bytes at once where there is no line end. Without Unicode line ends
                // the bytes before the current one do not matter.
                if !unicode_line_ends {
                    while let Some(chunk) = s[ptr..end].first_chunk::<32>()
                        && !chunk.iter().fold(false, |found, &byte| found | (byte == b'\n') | (byte == b'\r'))
                    {
                        ptr += chunk.len();
                    }
                    if ptr == end {
                        break;
                    }
                }

                // skip to line end
                ch = s[ptr];
                ptr += 1;
                let mut kind = eol_table[usize::from(ch)];
                while kind == 0 && ptr < end {
                    ch_before_prev = ch_prev;
                    ch_prev = ch;
                    ch = s[ptr];
                    ptr += 1;
                    kind = eol_table[usize::from(ch)];
                }
                let line_end_found = match kind {
                    // '\r'
                    2 => {
                        if s[ptr] == b'\n' {
                            ptr += 1;
                        }
                        true
                    }
                    // '\n'
                    1 => true,
                    // LS, PS and NEL
                    3 | 4 => (kind == 3 && ch_prev == MID_LSPS && ch_before_prev == FIRST_LSPS) || (kind == 4 && ch_prev == FIRST_NEL),
                    _ => false,
                };
                if line_end_found {
                    positions[n_positions] = position + ptr as Position;
                    n_positions += 1;
                    if n_positions == POSITION_BLOCK_SIZE {
                        self.insert_lines(line_insert, &positions, at_line_start);
                        line_insert += n_positions as Line;
                        n_positions = 0;
                    }
                }

                ch_before_prev = ch_prev;
                ch_prev = ch;
                if ptr >= end {
                    break;
                }
            }
        }

        if n_positions != 0 {
            self.insert_lines(line_insert, &positions[..n_positions], at_line_start);
            line_insert += n_positions as Line;
        }

        ch = s[end];
        if ptr == end {
            ptr += 1;
            if ch == b'\r'
                || ch == b'\n'
                || (unicode_line_ends && !utf8_is_ascii(ch) && utf8_is_multibyte_line_end(ch_before_prev, ch_prev, ch))
            {
                self.insert_line(line_insert, position + ptr as Position, at_line_start);
                line_insert += 1;
            }
        }

        // Joining two lines where last insertion is cr and following substance starts with lf
        if ch_after == b'\n' {
            if ch == b'\r' {
                // End of line already in buffer so drop the newly created one
                self.remove_line(line_insert - 1);
                simple_insertion = false;
            }
        } else if unicode_line_ends && !utf8_is_ascii(ch_after) {
            ch_before_prev = ch_prev;
            ch_prev = ch;
            // May have end of UTF-8 line end in buffer and start in insertion
            for j in 0..(UTF8_SEPARATOR_LENGTH - 1) as Position {
                let ch_at = self.byte(position + insert_length + j);
                let back3 = [ch_before_prev, ch_prev, ch_at];
                if utf8_is_separator(&back3) {
                    self.insert_line(line_insert, (position + insert_length + j) + 1, at_line_start);
                    line_insert += 1;
                }
                if j == 0 && utf8_is_nel(&back3[1..]) {
                    self.insert_line(line_insert, (position + insert_length + j) + 1, at_line_start);
                    line_insert += 1;
                }
                ch_before_prev = ch_prev;
                ch_prev = ch_at;
            }
        }
        if maintaining_index {
            if simple_insertion && line_insert == line_start {
                let cw = count_character_widths_utf8(s);
                self.plv.insert_characters(line_position, cw);
            } else {
                self.recalculate_index_line_starts(line_position, line_insert - 1);
            }
        }
    }

    /// Delete without undo.
    fn basic_delete_chars(&mut self, position: Position, delete_length: Position) {
        if delete_length == 0 {
            return;
        }
        let unicode_line_ends = self.utf8_line_ends == LineEndType::Unicode;

        let mut line_recalculate_start = INVALID_POSITION;

        if position == 0 && delete_length == self.substance.length() {
            // If whole buffer is being deleted, faster to reinitialise lines data
            // than to delete each line.
            self.init_lines();
        } else {
            // Have to fix up line positions before doing deletion as looking at text
            // in buffer to work out which lines have been removed

            let line_position = self.plv.line_from_position(position);
            let mut line_remove = line_position + 1;

            self.plv.insert_text(line_remove - 1, -delete_length);
            let ch_prev = self.byte(position - 1);
            let ch_before = ch_prev;
            let mut ch_next = self.byte(position);

            // Check for breaking apart a UTF-8 sequence
            // Needs further checks that text is UTF-8 or that some other break apart is occurring
            if self.utf8_substance && self.maintaining_line_character_index() {
                let pos_end = position + delete_length;
                let line_end_remove = self.plv.line_from_position(pos_end);
                let simple_deletion = line_position == line_end_remove
                    && self.utf8_is_character_boundary(position)
                    && self.utf8_is_character_boundary(pos_end);
                if simple_deletion {
                    let mut text = vec![0u8; delete_length as usize];
                    self.get_char_range(&mut text, position);
                    if utf8_is_valid(&text) {
                        // Everything is good
                        let cw = count_character_widths_utf8(&text);
                        self.plv.insert_characters(line_position, -cw);
                    } else {
                        line_recalculate_start = line_position;
                    }
                } else {
                    line_recalculate_start = line_position;
                }
            }

            let mut ignore_nl = false;
            if ch_prev == b'\r' && ch_next == b'\n' {
                // Move back one
                self.plv.set_line_start(line_remove, position);
                line_remove += 1;
                ignore_nl = true; // First \n is not real deletion
            }
            if unicode_line_ends && utf8_is_trail_byte(ch_next) && self.utf8_line_end_overlaps(position) {
                self.remove_line(line_remove);
            }

            let mut ch = ch_next;
            for i in 0..delete_length {
                ch_next = self.byte(position + i + 1);
                if ch == b'\r' {
                    if ch_next != b'\n' {
                        self.remove_line(line_remove);
                    }
                } else if ch == b'\n' {
                    if ignore_nl {
                        ignore_nl = false; // Further \n are real deletions
                    } else {
                        self.remove_line(line_remove);
                    }
                } else if unicode_line_ends && !utf8_is_ascii(ch) {
                    let next3 = [ch, ch_next, self.byte(position + i + 2)];
                    if utf8_is_separator(&next3) || utf8_is_nel(&next3) {
                        self.remove_line(line_remove);
                    }
                }

                ch = ch_next;
            }
            // May have to fix up end if last deletion causes cr to be next to lf
            // or removes one of a crlf pair
            let ch_after = self.byte(position + delete_length);
            if ch_before == b'\r' && ch_after == b'\n' {
                // Using lineRemove-1 as cr ended line before start of deletion
                self.remove_line(line_remove - 1);
                self.plv.set_line_start(line_remove - 1, position + 1);
            }
        }
        self.substance.delete_range(position, delete_length);
        if line_recalculate_start >= 0 {
            self.recalculate_index_line_starts(line_recalculate_start, line_recalculate_start);
        }
        if self.has_styles {
            self.style.delete_range(position, delete_length);
        }
    }
}

fn copy_bytes(p: &mut [u8], styles: &[u8], offset: Position) -> ChangedRange {
    let Some(start) = p.iter().zip(styles).position(|(old, new)| old != new) else {
        return ChangedRange::default();
    };
    let end = p.iter().zip(styles).rposition(|(old, new)| old != new).unwrap_or(start);
    p[start..=end].copy_from_slice(&styles[start..=end]);
    ChangedRange::new(start as Position + offset, end as Position + offset)
}

fn set_bytes(p: &mut [u8], style: u8, offset: Position) -> ChangedRange {
    let Some(start) = p.iter().position(|&old| old != style) else {
        return ChangedRange::default();
    };
    let end = p.iter().rposition(|&old| old != style).unwrap_or(start);
    p[start..=end].fill(style);
    ChangedRange::new(start as Position + offset, end as Position + offset)
}

/// Divide a style update into the parts before and after the gap.
fn split_update(style: &SplitVector<u8>, position: Position, length: Position) -> (Position, Position) {
    let length = length.min(style.length() - position);

    // Divide length into two parts if it overlaps the gap
    let part1_length = style.gap_position();

    // If all after gap then place in length1 to avoid second call
    if position >= part1_length {
        return (length, 0);
    }
    // If all before gap then place in length1
    let before_gap = part1_length - position;
    if length <= before_gap {
        return (length, 0);
    }
    // Some before gap and some after gap so put portion in length1 and rest in length2
    (before_gap, length - before_gap)
}

/// Holder for an expandable array of characters that supports undo and line
/// markers. Based on article "Data Structures in a Bit-Mapped Text Editor" by
/// Wilfred J. Hansen, Byte January 1987, page 183.
pub struct CellBuffer {
    text: TextStore,
    large_document: bool,
    read_only: bool,
    collecting_undo: bool,
    uh: UndoHistory,
    change_history: Option<Box<ChangeHistory>>,
}

impl fmt::Debug for CellBuffer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CellBuffer").field("length", &self.length()).field("lines", &self.lines()).finish_non_exhaustive()
    }
}

impl CellBuffer {
    /// A buffer; `large_document` selects 64-bit line positions, otherwise lines
    /// use 32-bit positions and the size is limited to 2 GiB.
    pub fn new(has_styles: bool, large_document: bool) -> Self {
        let plv: Box<dyn LineVectorOps> =
            if large_document { Box::new(LineVector::<Position>::new()) } else { Box::new(LineVector::<i32>::new()) };
        Self {
            text: TextStore {
                has_styles,
                substance: SplitVector::new(),
                style: SplitVector::new(),
                utf8_substance: false,
                utf8_line_ends: LineEndType::Default,
                plv,
                per_line: None,
            },
            large_document,
            read_only: false,
            collecting_undo: true,
            uh: UndoHistory::new(),
            change_history: None,
        }
    }

    /// Retrieving positions outside the range of the buffer works and returns 0.
    pub fn char_at(&self, position: Position) -> u8 {
        self.text.byte(position)
    }

    pub fn u_char_at(&self, position: Position) -> u8 {
        self.text.byte(position)
    }

    /// Fill `buffer` from `position`. Nothing is written for an invalid range.
    pub fn get_char_range(&self, buffer: &mut [u8], position: Position) {
        self.text.get_char_range(buffer, position);
    }

    pub fn style_at(&self, position: Position) -> u8 {
        if self.text.has_styles { *self.text.style.value_at(position) } else { 0 }
    }

    /// Fill `buffer` with styles from `position`. Without styles the buffer is
    /// zeroed; nothing is written for an invalid range.
    pub fn get_style_range(&self, buffer: &mut [u8], position: Position) {
        let length_retrieve = buffer.len() as Position;
        if position < 0 {
            return;
        }
        if !self.text.has_styles {
            buffer.fill(0);
            return;
        }
        if position + length_retrieve > self.text.style.length() {
            // The original reports "Bad GetStyleRange" through Platform::DebugPrintf.
            return;
        }
        self.text.style.get_range(buffer, position);
    }

    /// The whole text, made contiguous, followed by a NUL.
    pub fn buffer_pointer(&mut self) -> &[u8] {
        self.text.substance.buffer_pointer()
    }

    /// A range of text, made contiguous.
    pub fn range_pointer(&mut self, position: Position, range_length: Position) -> &[u8] {
        self.text.substance.range_pointer(position, range_length)
    }

    pub fn gap_position(&self) -> Position {
        self.text.substance.gap_position()
    }

    pub fn all_view(&self) -> SplitView<'_> {
        let (segment1, segment2) = self.text.substance.segments();
        if segment1.is_empty() {
            // Assign segment2 to segment1 to avoid a useless test against 0 length1
            return SplitView { segment1: segment2, segment2: &[] };
        }
        SplitView { segment1, segment2 }
    }

    pub fn length(&self) -> Position {
        self.text.length()
    }

    pub fn allocate(&mut self, new_size: Position) -> Result<(), RuntimeError> {
        if !self.large_document && new_size > i32::MAX as Position {
            return Err(RuntimeError("CellBuffer::Allocate: size of standard document limited to 2G."));
        }
        // A negative size is a request for more than the address space in the
        // original, which fails while allocating.
        let new_size = usize::try_from(new_size).map_err(|_| RuntimeError("CellBuffer::Allocate: invalid size."))?;
        let out_of_memory = |_| RuntimeError("CellBuffer::Allocate: out of memory.");
        self.text.substance.try_re_allocate(new_size).map_err(out_of_memory)?;
        if self.text.has_styles {
            self.text.style.try_re_allocate(new_size).map_err(out_of_memory)?;
        }
        Ok(())
    }

    pub fn set_utf8_substance(&mut self, utf8_substance: bool) {
        self.text.utf8_substance = utf8_substance;
    }

    pub fn get_line_end_types(&self) -> LineEndType {
        self.text.utf8_line_ends
    }

    pub fn set_line_end_types(&mut self, utf8_line_ends: LineEndType) {
        if self.text.utf8_line_ends != utf8_line_ends {
            let indexes = self.text.plv.line_character_index();
            self.text.utf8_line_ends = utf8_line_ends;
            self.text.reset_line_ends();
            self.allocate_line_character_index(indexes);
        }
    }

    pub fn contains_line_end(&self, s: &[u8]) -> bool {
        let mut ch_before_prev = 0u8;
        let mut ch_prev = 0u8;
        for &ch in s {
            if ch == b'\r' || ch == b'\n' {
                return true;
            }
            if self.text.utf8_line_ends == LineEndType::Unicode && utf8_is_multibyte_line_end(ch_before_prev, ch_prev, ch) {
                return true;
            }
            ch_before_prev = ch_prev;
            ch_prev = ch;
        }
        false
    }

    /// Set the per-line data that sees each line insertion and removal.
    pub fn set_per_line(&mut self, per_line: PerLineSlot) {
        self.text.per_line = per_line;
    }

    pub fn per_line(&self) -> Option<&dyn PerLine> {
        self.text.per_line.as_deref()
    }

    pub fn per_line_mut(&mut self) -> Option<&mut (dyn PerLine + 'static)> {
        self.text.per_line.as_deref_mut()
    }

    pub fn line_character_index(&self) -> LineCharacterIndexType {
        self.text.plv.line_character_index()
    }

    pub fn allocate_line_character_index(&mut self, line_character_index: LineCharacterIndexType) {
        if self.text.utf8_substance {
            let lines = self.lines();
            if self.text.plv.allocate_line_character_index(line_character_index, lines) {
                // Changed so recalculate whole file
                self.text.recalculate_index_line_starts(0, lines - 1);
            }
        }
    }

    pub fn release_line_character_index(&mut self, line_character_index: LineCharacterIndexType) {
        self.text.plv.release_line_character_index(line_character_index);
    }

    pub fn lines(&self) -> Line {
        self.text.lines()
    }

    pub fn allocate_lines(&mut self, lines: Line) {
        self.text.plv.allocate_lines(lines);
    }

    pub fn line_start(&self, line: Line) -> Position {
        self.text.line_start(line)
    }

    pub fn line_end(&self, line: Line) -> Position {
        if line < 0 {
            return -1;
        }
        if line >= self.lines() - 1 {
            return self.length();
        }
        let mut position = self.line_start(line + 1);
        if self.get_line_end_types() == LineEndType::Unicode {
            let bytes = [self.u_char_at(position - 3), self.u_char_at(position - 2), self.u_char_at(position - 1)];
            if utf8_is_separator(&bytes) {
                return position - UTF8_SEPARATOR_LENGTH as Position;
            }
            if utf8_is_nel(&bytes[1..]) {
                return position - UTF8_NEL_LENGTH as Position;
            }
        }
        position -= 1; // Back over CR or LF
        // When line terminator is CR+LF, may need to go back one more
        if position > self.line_start(line) && self.char_at(position - 1) == b'\r' {
            position -= 1;
        }
        position
    }

    pub fn index_line_start(&self, line: Line, line_character_index: LineCharacterIndexType) -> Position {
        self.text.plv.index_line_start(line, line_character_index)
    }

    pub fn line_from_position(&self, pos: Position) -> Line {
        self.text.plv.line_from_position(pos)
    }

    pub fn line_from_position_index(&self, pos: Position, line_character_index: LineCharacterIndexType) -> Line {
        self.text.plv.line_from_position_index(pos, line_character_index)
    }

    // Without undo

    pub fn insert_line(&mut self, line: Line, position: Position, line_start: bool) {
        self.text.insert_line(line, position, line_start);
    }

    pub fn remove_line(&mut self, line: Line) {
        self.text.remove_line(line);
    }

    /// Insert text, recording it for undo. Returns the text as stored by the
    /// undo history (or `s` itself when not collecting undo). `start_sequence`
    /// reports whether a new undo sequence was started; it is left unchanged when
    /// undo is not collected.
    pub fn insert_string<'a>(&'a mut self, position: Position, s: &'a [u8], start_sequence: &mut bool) -> &'a [u8] {
        // InsertString and DeleteChars are the bottleneck though which all changes occur
        if self.read_only {
            return s;
        }
        let mut stored = None;
        if self.collecting_undo {
            // Save into the undo/redo stack, but only the characters - not the formatting
            stored = Some(self.uh.append_action(ActionType::INSERT, position, s, start_sequence, true));
        }
        self.text.basic_insert_string(position, s);
        if let Some(change_history) = &mut self.change_history {
            change_history.insert(position, s.len() as Position, self.collecting_undo, self.uh.before_reachable_save_point());
        }
        match stored {
            Some(Some(start)) => self.uh.scrap_text(start, s.len()),
            Some(None) => &[],
            None => s,
        }
    }

    /// Setting styles for positions outside the range of the buffer is safe and has
    /// no effect. Returns the range where the style of characters changed.
    pub fn set_styles(&mut self, position: Position, styles: &[u8]) -> ChangedRange {
        let length = styles.len() as Position;
        if !self.text.has_styles || position < 0 || length <= 0 {
            return ChangedRange::default();
        }
        let (length1, length2) = split_update(&self.text.style, position, length);
        if length1 <= 0 {
            return ChangedRange::default();
        }
        let mut cr = copy_bytes(self.text.style.contiguous_mut(position, length1), &styles[..length1 as usize], position);
        if length2 > 0 {
            let cr2 = copy_bytes(
                self.text.style.contiguous_mut(position + length1, length2),
                &styles[length1 as usize..(length1 + length2) as usize],
                position + length1,
            );
            cr.merge(&cr2);
        }
        cr
    }

    pub fn set_style_for(&mut self, position: Position, length: Position, value: u8) -> ChangedRange {
        if !self.text.has_styles || position < 0 || length <= 0 {
            return ChangedRange::default();
        }
        let (length1, length2) = split_update(&self.text.style, position, length);
        if length1 <= 0 {
            return ChangedRange::default();
        }
        let mut cr = set_bytes(self.text.style.contiguous_mut(position, length1), value, position);
        if length2 > 0 {
            let cr2 = set_bytes(self.text.style.contiguous_mut(position + length1, length2), value, position + length1);
            cr.merge(&cr2);
        }
        cr
    }

    /// Delete text, recording it for undo. Returns the deleted text as stored by
    /// the undo history, or `None` when not collecting undo or read-only.
    pub fn delete_chars(&mut self, position: Position, delete_length: Position, start_sequence: &mut bool) -> Option<&[u8]> {
        // InsertString and DeleteChars are the bottleneck though which all changes occur
        debug_assert!(delete_length > 0);
        if self.read_only {
            return None;
        }
        let mut stored = None;
        if self.collecting_undo {
            // Save into the undo/redo stack, but only the characters - not the formatting.
            // The gap would be moved to position anyway for the deletion so this doesn't cost extra
            let removed = self.text.substance.range_pointer(position, delete_length);
            let length = removed.len();
            stored = Some((self.uh.append_action(ActionType::REMOVE, position, removed, start_sequence, true), length));
        }

        if let Some(change_history) = &mut self.change_history {
            change_history.delete_range_saving_history(
                position,
                delete_length,
                self.uh.before_reachable_save_point(),
                self.uh.after_or_at_detach_point(),
            );
        }

        self.text.basic_delete_chars(position, delete_length);
        stored.map(|(start, length)| match start {
            Some(start) => self.uh.scrap_text(start, length),
            None => &[],
        })
    }

    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    pub fn set_read_only(&mut self, set: bool) {
        self.read_only = set;
    }

    pub fn is_large(&self) -> bool {
        self.large_document
    }

    pub fn has_styles(&self) -> bool {
        self.text.has_styles
    }

    /// The save point is a marker in the undo stack where the container has stated
    /// that the buffer was saved. Undo and redo can move over the save point.
    pub fn set_save_point(&mut self) {
        self.uh.set_save_point();
        if let Some(change_history) = &mut self.change_history {
            change_history.set_save_point();
        }
    }

    pub fn is_save_point(&self) -> bool {
        self.uh.is_save_point()
    }

    pub fn tentative_start(&mut self) {
        self.uh.tentative_start();
    }

    pub fn tentative_commit(&mut self) {
        self.uh.tentative_commit();
    }

    pub fn tentative_steps(&self) -> i32 {
        self.uh.tentative_steps()
    }

    pub fn tentative_active(&self) -> bool {
        self.uh.tentative_active()
    }

    pub fn set_undo_collection(&mut self, collect_undo: bool) -> bool {
        self.collecting_undo = collect_undo;
        self.uh.drop_undo_sequence();
        self.collecting_undo
    }

    pub fn is_collecting_undo(&self) -> bool {
        self.collecting_undo
    }

    pub fn begin_undo_action(&mut self, may_coalesce: bool) {
        self.uh.begin_undo_action(may_coalesce);
    }

    pub fn end_undo_action(&mut self) {
        self.uh.end_undo_action();
    }

    pub fn undo_sequence_depth(&self) -> i32 {
        self.uh.undo_sequence_depth()
    }

    pub fn after_undo_sequence_start(&self) -> bool {
        self.uh.after_undo_sequence_start()
    }

    pub fn add_undo_action(&mut self, token: Position, may_coalesce: bool) {
        let mut start_sequence = false;
        self.uh.append_action(ActionType::CONTAINER, token, &[], &mut start_sequence, may_coalesce);
    }

    pub fn delete_undo_history(&mut self) {
        self.uh.delete_undo_history();
    }

    /// To perform an undo, `start_undo` is called to retrieve the number of steps,
    /// then `perform_undo_step` is called that many times. Similarly for redo.
    pub fn can_undo(&self) -> bool {
        self.uh.can_undo()
    }

    pub fn start_undo(&self) -> i32 {
        self.uh.start_undo()
    }

    pub fn get_undo_step(&self) -> Action<'_> {
        self.uh.get_undo_step()
    }

    pub fn perform_undo_step(&mut self) -> Result<(), RuntimeError> {
        let previous_step = self.uh.get_undo_step();
        // PreviousBeforeSavePoint and AfterDetachPoint are called since acting on
        // the previous action, that is currentAction-1
        if let Some(change_history) = &mut self.change_history
            && self.uh.previous_before_save_point()
        {
            change_history.start_reversion();
        }
        if previous_step.at == ActionType::INSERT {
            if self.text.substance.length() < previous_step.len_data {
                return Err(RuntimeError("CellBuffer::PerformUndoStep: deletion must be less than document length."));
            }
            if let Some(change_history) = &mut self.change_history {
                change_history.delete_range(
                    previous_step.position,
                    previous_step.len_data,
                    self.uh.previous_before_save_point() && !self.uh.after_detach_point(),
                );
            }
            self.text.basic_delete_chars(previous_step.position, previous_step.len_data);
        } else if previous_step.at == ActionType::REMOVE {
            self.text.basic_insert_string(previous_step.position, previous_step.data);
            if let Some(change_history) = &mut self.change_history {
                change_history.undo_delete_step(previous_step.position, previous_step.len_data, self.uh.after_detach_point());
            }
        }
        self.uh.completed_undo_step();
        Ok(())
    }

    pub fn can_redo(&self) -> bool {
        self.uh.can_redo()
    }

    pub fn start_redo(&self) -> i32 {
        self.uh.start_redo()
    }

    pub fn get_redo_step(&self) -> Action<'_> {
        self.uh.get_redo_step()
    }

    pub fn perform_redo_step(&mut self) {
        let action_step = self.uh.get_redo_step();
        if action_step.at == ActionType::INSERT {
            self.text.basic_insert_string(action_step.position, action_step.data);
            if let Some(change_history) = &mut self.change_history {
                change_history.insert(
                    action_step.position,
                    action_step.len_data,
                    self.collecting_undo,
                    self.uh.before_save_point() && !self.uh.after_or_at_detach_point(),
                );
            }
        } else if action_step.at == ActionType::REMOVE {
            if let Some(change_history) = &mut self.change_history {
                change_history.delete_range_saving_history(
                    action_step.position,
                    action_step.len_data,
                    self.uh.before_reachable_save_point(),
                    self.uh.after_or_at_detach_point(),
                );
            }
            self.text.basic_delete_chars(action_step.position, action_step.len_data);
        }
        if let Some(change_history) = &mut self.change_history
            && self.uh.after_save_point()
        {
            change_history.end_reversion();
        }
        self.uh.completed_redo_step();
    }

    pub fn undo_actions(&self) -> i32 {
        self.uh.actions()
    }

    pub fn set_undo_save_point(&mut self, action: i32) {
        self.uh.set_save_point_at(action);
    }

    pub fn undo_save_point(&self) -> i32 {
        self.uh.save_point()
    }

    pub fn set_undo_detach(&mut self, action: i32) {
        self.uh.set_detach_point(action);
    }

    pub fn undo_detach(&self) -> i32 {
        self.uh.detach_point()
    }

    pub fn set_undo_tentative(&mut self, action: i32) {
        self.uh.set_tentative(action);
    }

    pub fn undo_tentative(&self) -> i32 {
        self.uh.tentative_point()
    }

    pub fn set_undo_current(&mut self, action: i32) -> Result<(), RuntimeError> {
        let length = self.length();
        self.uh.set_current(action, length)?;
        if self.change_history.is_some() {
            if self.uh.detach_point() >= 0 && self.uh.save_point() >= 0 {
                // Can't have a valid save point and a valid detach point at same time
                self.uh.delete_undo_history();
                self.change_history = None;
                return Err(RuntimeError("UndoHistory::SetCurrent: invalid undo history."));
            }
            let size_change = self.uh.delta(action);
            let length_original = length - size_change;
            // Recreate empty change history
            let mut change_history = Box::new(ChangeHistory::new(length_original));
            restore_change_history(&self.uh, &mut change_history);
            if length != change_history.length() {
                self.uh.delete_undo_history();
                self.change_history = None;
                return Err(RuntimeError("UndoHistory::SetCurrent: invalid undo history."));
            }
            self.change_history = Some(change_history);
        }
        Ok(())
    }

    pub fn undo_current(&self) -> i32 {
        self.uh.current()
    }

    pub fn undo_action_type(&self, action: i32) -> i32 {
        self.uh.type_of(action)
    }

    pub fn undo_action_position(&self, action: i32) -> Position {
        self.uh.position(action)
    }

    pub fn undo_action_text(&self, action: i32) -> &[u8] {
        self.uh.text(action)
    }

    pub fn push_undo_action_type(&mut self, action_type: i32, position: Position) {
        self.uh.push_undo_action_type(action_type, position);
    }

    pub fn change_last_undo_action_text(&mut self, text: &[u8]) {
        self.uh.change_last_undo_action_text(text);
    }

    pub fn change_history_set(&mut self, set: bool) {
        if set {
            if self.change_history.is_none() && !self.uh.can_undo() {
                self.change_history = Some(Box::new(ChangeHistory::new(self.length())));
            }
        } else {
            self.change_history = None;
        }
    }

    pub fn edition_at(&self, pos: Position) -> i32 {
        self.change_history.as_ref().map_or(0, |change_history| change_history.edition_at(pos))
    }

    pub fn edition_end_run(&self, pos: Position) -> Position {
        self.change_history.as_ref().map_or(self.length(), |change_history| change_history.edition_end_run(pos))
    }

    pub fn edition_deletes_at(&self, pos: Position) -> u32 {
        self.change_history.as_ref().map_or(0, |change_history| change_history.edition_deletes_at(pos))
    }

    pub fn edition_next_delete(&self, pos: Position) -> Position {
        self.change_history.as_ref().map_or(self.length() + 1, |change_history| change_history.edition_next_delete(pos))
    }
}

/// Replay all undo actions into a fresh change history, then undo back to the
/// current action.
fn restore_change_history(uh: &UndoHistory, change_history: &mut ChangeHistory) {
    let save_point = uh.save_point();
    let detach_point = uh.detach_point();
    let current_point = uh.current();
    for act in 0..uh.actions() {
        let action_type = ActionType::from_bits(uh.type_of(act) & !COALESCE_FLAG);
        let position = uh.position(act);
        let length = uh.length(act);
        let before_save = act < save_point || (detach_point >= 0 && detach_point > act);
        let after_detach = detach_point >= 0 && detach_point < act;
        // Only insertions and deletions go into change history
        if action_type == ActionType::INSERT {
            change_history.insert(position, length, true, before_save);
        } else if action_type == ActionType::REMOVE {
            change_history.delete_range_saving_history(position, length, before_save, after_detach);
        }
        change_history.check();
    }
    // Undo back to currentPoint, updating change history
    let mut act = uh.actions() - 1;
    while act >= current_point {
        let action_type = ActionType::from_bits(uh.type_of(act) & !COALESCE_FLAG);
        let position = uh.position(act);
        let length = uh.length(act);
        let before_save = act < save_point;
        let after_detach = detach_point >= 0 && detach_point < act;
        if before_save {
            change_history.start_reversion();
        }
        if action_type == ActionType::INSERT {
            change_history.delete_range(position, length, before_save && !after_detach);
        } else if action_type == ActionType::REMOVE {
            change_history.undo_delete_step(position, length, after_detach);
        }
        change_history.check();
        act -= 1;
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    fn text(cb: &CellBuffer) -> Vec<u8> {
        let mut buffer = vec![0; cb.length() as usize];
        cb.get_char_range(&mut buffer, 0);
        buffer
    }

    fn line_starts(cb: &CellBuffer) -> Vec<Position> {
        (0..=cb.lines()).map(|line| cb.line_start(line)).collect()
    }

    fn insert(cb: &mut CellBuffer, position: Position, s: &[u8]) -> bool {
        let mut start_sequence = false;
        cb.insert_string(position, s, &mut start_sequence);
        start_sequence
    }

    fn delete(cb: &mut CellBuffer, position: Position, length: Position) -> bool {
        let mut start_sequence = false;
        cb.delete_chars(position, length, &mut start_sequence);
        start_sequence
    }

    fn undo(cb: &mut CellBuffer) {
        for _ in 0..cb.start_undo() {
            cb.perform_undo_step().unwrap();
        }
    }

    fn redo(cb: &mut CellBuffer) {
        for _ in 0..cb.start_redo() {
            cb.perform_redo_step();
        }
    }

    /// Text without line ends is skipped many bytes at once.
    #[test]
    fn finds_line_ends_at_every_distance() {
        for before in 0..100 {
            for end in ["\r", "\n", "\r\n", "\r\r", "\n\r"] {
                for after in [0, 1, 31, 32, 33, 70] {
                    let s = format!("{}{end}{}", "a".repeat(before), "\u{e9}".repeat(after));
                    let mut whole = CellBuffer::new(false, false);
                    insert(&mut whole, 0, s.as_bytes());
                    let mut pieces = CellBuffer::new(false, false);
                    for (position, byte) in s.bytes().enumerate() {
                        insert(&mut pieces, position as Position, &[byte]);
                    }
                    assert_eq!(line_starts(&whole), line_starts(&pieces), "{s:?}");
                }
            }
        }
    }

    #[test]
    fn line_ends_split_and_join() {
        for large in [false, true] {
            let mut cb = CellBuffer::new(true, large);
            insert(&mut cb, 0, b"ab\r\ncd\ref\ngh");
            assert_eq!(line_starts(&cb), [0, 4, 7, 10, 12]);
            assert_eq!((cb.line_end(0), cb.line_end(1), cb.line_end(3)), (2, 6, 12));
            // Split the CR LF pair.
            insert(&mut cb, 3, b"x");
            assert_eq!(text(&cb), b"ab\rx\ncd\ref\ngh");
            assert_eq!(line_starts(&cb), [0, 3, 5, 8, 11, 13]);
            // Rejoin it.
            delete(&mut cb, 3, 1);
            assert_eq!(line_starts(&cb), [0, 4, 7, 10, 12]);
            // Delete across line ends.
            delete(&mut cb, 1, 8);
            assert_eq!(text(&cb), b"a\ngh");
            assert_eq!(line_starts(&cb), [0, 2, 4]);
            assert_eq!(cb.line_from_position(3), 1);
            undo(&mut cb);
            assert_eq!(text(&cb), b"ab\r\ncd\ref\ngh");
            assert_eq!(line_starts(&cb), [0, 4, 7, 10, 12]);
            redo(&mut cb);
            assert_eq!(text(&cb), b"a\ngh");
        }
    }

    #[test]
    fn unicode_line_ends_and_character_indexes() {
        let mut cb = CellBuffer::new(false, false);
        cb.set_utf8_substance(true);
        insert(&mut cb, 0, "a\u{2028}b\u{85}c😀\nd".as_bytes());
        assert_eq!(cb.lines(), 2);
        cb.set_line_end_types(LineEndType::Unicode);
        assert_eq!(cb.lines(), 4);
        assert_eq!(cb.line_end(0), 1);
        assert_eq!(cb.line_end(1), 5);
        cb.allocate_line_character_index(LineCharacterIndexType::UTF16 | LineCharacterIndexType::UTF32);
        assert_eq!(cb.line_character_index(), LineCharacterIndexType(3));
        let utf32: Vec<_> = (0..=cb.lines()).map(|l| cb.index_line_start(l, LineCharacterIndexType::UTF32)).collect();
        let utf16: Vec<_> = (0..=cb.lines()).map(|l| cb.index_line_start(l, LineCharacterIndexType::UTF16)).collect();
        assert_eq!(utf32, [0, 2, 4, 7, 8]);
        assert_eq!(utf16, [0, 2, 4, 8, 9]);
        // Simple insertion of a supplementary character on the last line.
        let end = cb.length();
        insert(&mut cb, end, "😀".as_bytes());
        assert_eq!(cb.index_line_start(4, LineCharacterIndexType::UTF16), 11);
        assert_eq!(cb.line_from_position_index(9, LineCharacterIndexType::UTF16), 3);
        // Inserting inside the separator breaks it.
        insert(&mut cb, 2, b"z");
        assert_eq!(cb.lines(), 3);
    }

    #[test]
    fn styles_report_changed_ranges() {
        let mut cb = CellBuffer::new(true, false);
        insert(&mut cb, 0, b"abcdef");
        insert(&mut cb, 3, b"XY");
        assert_eq!(cb.set_styles(1, &[0, 4, 4, 0]), ChangedRange::new(2, 3));
        assert_eq!(cb.set_style_for(0, 10, 7), ChangedRange::new(0, 7));
        assert_eq!(cb.set_style_for(0, 8, 7), ChangedRange::default());
        let mut styles = [9u8; 3];
        // A range past the end is not read.
        cb.get_style_range(&mut styles, 6);
        assert_eq!(styles, [9, 9, 9]);
        cb.get_style_range(&mut styles, 5);
        assert_eq!(styles, [7, 7, 7]);
        assert_eq!(cb.style_at(100), 0);
    }

    #[test]
    fn undo_records_typing_and_change_history() {
        let mut cb = CellBuffer::new(true, false);
        cb.change_history_set(true);
        insert(&mut cb, 0, b"hello");
        cb.set_save_point();
        assert!(insert(&mut cb, 5, b"!"));
        assert!(!insert(&mut cb, 6, b"?"));
        assert_eq!((cb.edition_at(0), cb.edition_at(5)), (2, 3));
        assert!(delete(&mut cb, 0, 1));
        assert_eq!(cb.edition_deletes_at(0), 4);
        assert_eq!(cb.start_undo(), 1);
        undo(&mut cb);
        undo(&mut cb);
        assert!(cb.is_save_point());
        assert_eq!(text(&cb), b"hello");
        assert_eq!(cb.edition_at(0), 2);
        undo(&mut cb);
        assert_eq!(cb.length(), 0);
        assert_eq!(cb.edition_deletes_at(0), 1);
        redo(&mut cb);
        assert_eq!((cb.edition_at(0), cb.edition_end_run(0)), (2, 5));
        let action = cb.get_redo_step();
        assert_eq!((action.at, action.position, action.data), (ActionType::INSERT, 5, &b"!"[..]));
        assert_eq!((cb.undo_action_text(0), cb.undo_action_text(1), cb.undo_action_text(2)), (&b"hello"[..], &b"!"[..], &b"?"[..]));
    }

    #[test]
    fn restore_history_through_set_undo_current() {
        let mut cb = CellBuffer::new(false, true);
        cb.change_history_set(true);
        insert(&mut cb, 0, b"abc");
        cb.set_save_point();
        delete(&mut cb, 1, 1);
        let snapshot: Vec<_> = (0..cb.undo_actions())
            .map(|act| (cb.undo_action_type(act), cb.undo_action_position(act), cb.undo_action_text(act).to_vec()))
            .collect();
        let editions: Vec<_> = (0..=cb.length()).map(|p| (cb.edition_at(p), cb.edition_deletes_at(p))).collect();
        cb.delete_undo_history();
        cb.change_history_set(false);
        cb.change_history_set(true);
        for (action_type, position, text) in &snapshot {
            cb.push_undo_action_type(*action_type, *position);
            cb.change_last_undo_action_text(text);
        }
        cb.set_undo_save_point(1);
        cb.set_undo_current(2).unwrap();
        assert_eq!(editions, (0..=cb.length()).map(|p| (cb.edition_at(p), cb.edition_deletes_at(p))).collect::<Vec<_>>());
        undo(&mut cb);
        assert_eq!(text(&cb), b"abc");
        assert!(cb.set_undo_current(9).is_err());
        assert_eq!(cb.undo_actions(), 0);
    }

    #[test]
    fn standard_documents_are_limited_to_two_gibibytes() {
        let mut cb = CellBuffer::new(false, false);
        assert!(cb.allocate(1 << 31).is_err());
        assert!(cb.allocate(-1).is_err());
        cb.allocate(100).unwrap();
        assert_eq!(cb.length(), 0);
    }

    #[derive(Default)]
    struct Recorder(Rc<RefCell<Vec<(u8, Line, Line)>>>);

    impl PerLine for Recorder {
        fn init(&mut self) {
            self.0.borrow_mut().push((0, 0, 0));
        }
        fn insert_line(&mut self, line: Line) {
            self.0.borrow_mut().push((1, line, 0));
        }
        fn insert_lines(&mut self, line: Line, lines: Line) {
            self.0.borrow_mut().push((2, line, lines));
        }
        fn remove_line(&mut self, line: Line) {
            self.0.borrow_mut().push((3, line, 0));
        }
    }

    #[test]
    fn per_line_sees_line_changes() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut cb = CellBuffer::new(false, false);
        cb.set_per_line(Some(Box::new(Recorder(log.clone()))));
        insert(&mut cb, 0, b"a\nb\nc");
        insert(&mut cb, 0, b"\n");
        delete(&mut cb, 1, 2);
        let length = cb.length();
        delete(&mut cb, 0, length);
        assert_eq!(*log.borrow(), [(2, 0, 2), (1, 0, 0), (3, 2, 0), (0, 0, 0)]);
        // Many lines are inserted in blocks of 128.
        log.borrow_mut().clear();
        insert(&mut cb, 0, &b"\n".repeat(300));
        assert_eq!(*log.borrow(), [(2, 0, 128), (2, 128, 128), (2, 256, 43), (1, 299, 0)]);
        assert_eq!(cb.lines(), 301);
    }
}
