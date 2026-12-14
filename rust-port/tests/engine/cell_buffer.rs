//! The document layer (`src/sci`: cell_buffer, undo_history, change_history, run_styles,
//! partitioning, sparse_vector) against what the original answered (see `recorded.rs`).
//! Long seeded random operation sequences run on it, and everything observable is looked at
//! after each step.

use std::cell::RefCell;
use std::rc::Rc;

use super::recorded::{Digest, Recorded};
use crate::sci::cell_buffer::{CellBuffer, LineCharacterIndexType, LineEndType, PerLine};
use crate::sci::partitioning::Partitioning;
use crate::sci::run_styles::RunStyles;
use crate::sci::sparse_vector::SparseVector;
use crate::sci::{Line, Position};

/// Deterministic generator (SplitMix64) so failures reproduce from the seed.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `0..n` (0 when n is 0).
    fn below(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { (self.next() % n as u64) as usize }
    }

    /// Uniform in `low..=high`.
    fn range(&mut self, low: isize, high: isize) -> isize {
        if high <= low { low } else { low + self.below((high - low + 1) as usize) as isize }
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Reply {
    ret: isize,
    out: [isize; 3],
    failed: bool,
    bytes: Vec<u8>,
}

struct Recorder(Rc<RefCell<Vec<isize>>>);

impl PerLine for Recorder {
    fn init(&mut self) {
        self.0.borrow_mut().extend([0, 0, 0]);
    }
    fn insert_line(&mut self, line: Line) {
        self.0.borrow_mut().extend([1, line, 0]);
    }
    fn insert_lines(&mut self, line: Line, lines: Line) {
        self.0.borrow_mut().extend([2, line, lines]);
    }
    fn remove_line(&mut self, line: Line) {
        self.0.borrow_mut().extend([3, line, 0]);
    }
}

struct Port {
    cb: CellBuffer,
    log: Rc<RefCell<Vec<isize>>>,
}

fn action_reply(at: i32, may_coalesce: bool, position: Position, data: &[u8], len_data: Position) -> Reply {
    Reply {
        ret: at as isize,
        out: [isize::from(may_coalesce), position, len_data],
        failed: false,
        bytes: if len_data > 0 { data.to_vec() } else { Vec::new() },
    }
}

fn index_type(value: isize) -> LineCharacterIndexType {
    LineCharacterIndexType(value as i32)
}

impl Port {
    fn new(has_styles: bool, large: bool) -> Self {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut cb = CellBuffer::new(has_styles, large);
        cb.set_per_line(Some(Box::new(Recorder(log.clone()))));
        Self { cb, log }
    }

    fn take_per_line(&mut self) -> Vec<isize> {
        std::mem::take(&mut *self.log.borrow_mut())
    }

    fn call(&mut self, op: i32, a: isize, b: isize, c: isize, text: &[u8]) -> Reply {
        let cb = &mut self.cb;
        let mut reply = Reply::default();
        let flag = |value: bool| isize::from(value);
        reply.ret = match op {
            0 => cb.length(),
            1 => isize::from(cb.char_at(a)),
            2 => isize::from(cb.style_at(a)),
            3 => cb.lines(),
            4 => cb.line_start(a),
            5 => cb.line_end(a),
            6 => cb.line_from_position(a),
            7 => cb.index_line_start(a, index_type(b)),
            8 => cb.line_from_position_index(a, index_type(b)),
            9 => cb.line_character_index().0 as isize,
            10 => cb.gap_position(),
            11 => {
                cb.set_utf8_substance(a != 0);
                0
            }
            12 => {
                cb.set_line_end_types(if a == 1 { LineEndType::Unicode } else { LineEndType::Default });
                0
            }
            13 => {
                cb.allocate_line_character_index(index_type(a));
                0
            }
            14 => {
                cb.release_line_character_index(index_type(a));
                0
            }
            15 => {
                cb.allocate_lines(a);
                0
            }
            16 => {
                reply.failed = cb.allocate(a).is_err();
                0
            }
            17 => {
                let returns_input = cb.is_read_only() || !cb.is_collecting_undo();
                let mut start_sequence = c != 0;
                let data = cb.insert_string(a, text, &mut start_sequence);
                if returns_input {
                    assert!(std::ptr::eq(data, text), "InsertString returns its input when not recording");
                    reply.out[0] = 1;
                } else if data.is_empty() {
                    reply.out[0] = 2;
                } else {
                    reply.bytes = data.to_vec();
                }
                flag(start_sequence)
            }
            18 => {
                let mut start_sequence = c != 0;
                match cb.delete_chars(a, b, &mut start_sequence) {
                    None => reply.out[0] = 1,
                    Some(data) => reply.bytes = data.to_vec(),
                }
                flag(start_sequence)
            }
            19 => {
                let cr = cb.set_styles(a, text);
                reply.out[0] = cr.end;
                cr.start
            }
            20 => {
                let cr = cb.set_style_for(a, b, c as u8);
                reply.out[0] = cr.end;
                cr.start
            }
            21 => {
                cb.set_read_only(a != 0);
                0
            }
            22 => flag(cb.is_read_only()),
            23 => {
                cb.set_save_point();
                0
            }
            24 => flag(cb.is_save_point()),
            25 => {
                cb.tentative_start();
                0
            }
            26 => {
                cb.tentative_commit();
                0
            }
            27 => flag(cb.tentative_active()),
            28 => cb.tentative_steps() as isize,
            29 => flag(cb.set_undo_collection(a != 0)),
            30 => flag(cb.is_collecting_undo()),
            31 => {
                cb.begin_undo_action(a != 0);
                0
            }
            32 => {
                cb.end_undo_action();
                0
            }
            33 => cb.undo_sequence_depth() as isize,
            34 => flag(cb.after_undo_sequence_start()),
            35 => {
                cb.add_undo_action(a, b != 0);
                0
            }
            36 => {
                cb.delete_undo_history();
                0
            }
            37 => flag(cb.can_undo()),
            38 => cb.start_undo() as isize,
            39 => {
                let action = cb.get_undo_step();
                return action_reply(action.at.bits(), action.may_coalesce, action.position, action.data, action.len_data);
            }
            40 => {
                reply.failed = cb.perform_undo_step().is_err();
                0
            }
            41 => flag(cb.can_redo()),
            42 => cb.start_redo() as isize,
            43 => {
                let action = cb.get_redo_step();
                return action_reply(action.at.bits(), action.may_coalesce, action.position, action.data, action.len_data);
            }
            44 => {
                cb.perform_redo_step();
                0
            }
            45 => cb.undo_actions() as isize,
            46 => {
                cb.set_undo_save_point(a as i32);
                0
            }
            47 => cb.undo_save_point() as isize,
            48 => {
                cb.set_undo_detach(a as i32);
                0
            }
            49 => cb.undo_detach() as isize,
            50 => {
                cb.set_undo_tentative(a as i32);
                0
            }
            51 => cb.undo_tentative() as isize,
            52 => {
                reply.failed = cb.set_undo_current(a as i32).is_err();
                0
            }
            53 => cb.undo_current() as isize,
            54 => cb.undo_action_type(a as i32) as isize,
            55 => cb.undo_action_position(a as i32),
            56 => {
                let data = cb.undo_action_text(a as i32);
                reply.bytes = data.to_vec();
                data.len() as isize
            }
            57 => {
                cb.push_undo_action_type(a as i32, b);
                0
            }
            58 => {
                cb.change_last_undo_action_text(text);
                0
            }
            59 => {
                cb.change_history_set(a != 0);
                0
            }
            60 => cb.edition_at(a) as isize,
            61 => cb.edition_end_run(a),
            62 => cb.edition_deletes_at(a) as isize,
            63 => cb.edition_next_delete(a),
            64 => flag(cb.contains_line_end(text)),
            65 => {
                reply.bytes = vec![b'Z'; b as usize];
                cb.get_char_range(&mut reply.bytes, a);
                0
            }
            66 => {
                reply.bytes = vec![b'Z'; b as usize];
                cb.get_style_range(&mut reply.bytes, a);
                0
            }
            67 => flag(cb.is_large()),
            68 => flag(cb.has_styles()),
            69 => {
                let view = cb.all_view();
                reply.out[0] = view.segment1.len() as isize;
                reply.bytes = (0..view.length()).map(|i| view.char_at(i)).collect();
                view.length() as isize
            }
            70 => {
                reply.bytes = cb.buffer_pointer().to_vec();
                0
            }
            71 => {
                reply.bytes = cb.range_pointer(a, b)[..b as usize].to_vec();
                0
            }
            72 => cb.get_line_end_types().0 as isize,
            _ => unreachable!("operation {op}"),
        };
        reply
    }
}

/// One configuration of the random walk.
#[derive(Debug, Clone, Copy)]
struct Config {
    seed: u64,
    has_styles: bool,
    large: bool,
    utf8: bool,
    unicode_line_ends: bool,
    indexes: isize,
    change_history: bool,
    /// Avoid deletions that save deletion markers (see `Walk::first_saved_deletion`).
    guard_saved_deletions: bool,
}

const PIECES: &[&[u8]] = &[
    b"a", b"b", b"xyz", b" ", b"\t", b"\r", b"\n", b"\r\n", b"\r\n", b"\n\r", "é".as_bytes(), "€".as_bytes(),
    "😀".as_bytes(), "\u{2028}".as_bytes(), "\u{2029}".as_bytes(), "\u{85}".as_bytes(), &[0xE2], &[0xE2, 0x80],
    &[0x80], &[0xA8], &[0xA9], &[0xC2], &[0x85], &[0xF0, 0x9F], &[0x98, 0x80], &[0xFF], &[0],
];

const MAX_LENGTH: isize = 1200;

struct Walk {
    rng: Rng,
    port: Port,
    log: Digest,
    step: usize,
    config: Config,
    queries: usize,
    /// Change history is on.
    history_on: bool,
    /// Every action in the undo history was recorded with change history on and undo
    /// collection on, so a restored history replays the markers the walk avoided.
    replayable: bool,
    collecting: bool,
    /// Text changed while undo collection was off. Scintilla's contract is that the
    /// application then empties the undo history (as Notepad++ does after loading)
    /// before undoing: the recorded positions no longer match the text, and with
    /// change history on, the uncollected deletion left an extra step on its stack.
    uncollected_edits: bool,
    trace: bool,
}

impl Walk {
    fn new(config: Config) -> Self {
        Self {
            rng: Rng(config.seed),
            port: Port::new(config.has_styles, config.large),
            log: Digest::default(),
            step: 0,
            config,
            queries: 0,
            history_on: false,
            replayable: false,
            collecting: true,
            uncollected_edits: false,
            trace: std::env::var_os("NOTEX_SCI_TRACE").is_some(),
        }
    }

    /// Follow the contract described at `uncollected_edits` before using the history.
    fn settle_history(&mut self) {
        if self.uncollected_edits {
            self.delete_undo_history();
        }
    }

    /// The first deletion marker that deleting `count` bytes at `position` would save
    /// into the change history: those at `position + 1 ..= position + count`.
    ///
    /// Undoing such a deletion runs `ChangeLog::PopDeletion` in the original with
    /// saved deletions to restore. It keeps a reference to a slot of the deletion
    /// vector across `InsertFrontDeletionAt`, whose `SetValueAt` can insert a value
    /// and so move the gap or reallocate, leaving the reference on another slot
    /// (undefined behaviour). The Rust port looks the set up again. Configurations
    /// with `guard_saved_deletions` keep the original on its defined paths by not
    /// making such deletions; the others make them, so the restore path is compared
    /// too (their fixed seeds do not reach the moved slot).
    fn first_saved_deletion(&mut self, position: isize, count: isize) -> Option<isize> {
        if !self.history_on || !self.config.guard_saved_deletions {
            return None;
        }
        (position + 1..=position + count).find(|&p| self.apply(62, p, 0, 0, &[]).ret != 0)
    }

    /// Whether deleting `count` bytes at `position` joins the bytes on either side
    /// into a UTF-8 line end (LS, PS or NEL) while Unicode line ends are on.
    ///
    /// The original `BasicDeleteChars` only re-checks a CR LF join, so such a line end
    /// is never added to the line starts. A later edit that splits or deletes it then
    /// removes another line, possibly the end partition, after which
    /// `Partitioning::ApplyStep` writes past its storage (heap corruption). The Rust port skips writes outside the body. The walk does not make
    /// such joins, so both stay on defined behaviour.
    fn joins_line_end(&mut self, position: isize, count: isize) -> bool {
        if self.apply(72, 0, 0, 0, &[]).ret != 1 {
            return false;
        }
        let end = position + count;
        let w = [position - 2, position - 1, end, end + 1].map(|p| self.apply(1, p, 0, 0, &[]).ret as u8);
        let separator = |a: u8, b: u8, c: u8| a == 0xE2 && b == 0x80 && (c == 0xA8 || c == 0xA9);
        separator(w[0], w[1], w[2]) || separator(w[1], w[2], w[3]) || (w[1] == 0xC2 && w[2] == 0x85)
    }

    /// Delete up to `count` bytes at `position`, shortened to stop before a saved
    /// deletion marker. Returns the reply, or `None` when nothing could be deleted.
    fn delete_at(&mut self, position: isize, count: isize, start_sequence: isize) -> Option<Reply> {
        let count = match self.first_saved_deletion(position, count) {
            Some(marker) => marker - position - 1,
            None => count,
        };
        if count <= 0 || self.joins_line_end(position, count) {
            return None;
        }
        self.uncollected_edits |= !self.collecting;        Some(self.apply(18, position, count, start_sequence, &[]))
    }

    fn set_change_history(&mut self, on: bool) {
        if !on {
            self.apply(59, 0, 0, 0, &[]);
            self.history_on = false;
            self.replayable = false;
        } else if !self.history_on {
            let can_undo = self.apply(37, 0, 0, 0, &[]).ret != 0;
            let actions = self.apply(45, 0, 0, 0, &[]).ret;
            self.apply(59, 1, 0, 0, &[]);
            if !can_undo {
                self.history_on = true;
                self.replayable = actions == 0 && self.collecting;
            }
        } else {
            self.apply(59, 1, 0, 0, &[]);
        }
    }

    fn delete_undo_history(&mut self) {
        self.apply(36, 0, 0, 0, &[]);
        self.replayable = self.history_on && self.collecting;
        self.uncollected_edits = false;
    }

    /// Apply one operation and log what can be seen of it.
    fn apply(&mut self, op: i32, a: isize, b: isize, c: isize, text: &[u8]) -> Reply {
        if self.trace {
            eprintln!("  op {op}({a}, {b}, {c}, {text:?})");
        }
        let reply = self.port.call(op, a, b, c, text);
        self.queries += 1;
        for value in [reply.ret, reply.out[0], reply.out[1], reply.out[2]] {
            self.log.add(value);
        }
        self.log.add(reply.failed);
        self.log.add(&reply.bytes[..]);
        reply
    }

    fn length(&mut self) -> isize {
        self.apply(0, 0, 0, 0, &[]).ret
    }

    fn random_text(&mut self) -> Vec<u8> {
        let mut text = Vec::new();
        if self.rng.chance(2) {
            // Enough line ends to fill several blocks of 128 positions.
            let line_end: &[u8] = [&b"\n"[..], b"\r\n", b"\r", "\u{2028}".as_bytes()][self.rng.below(4)];
            for _ in 0..self.rng.range(120, 300) {
                text.extend_from_slice(line_end);
            }
            return text;
        }
        for _ in 0..self.rng.range(0, 8) {
            text.extend_from_slice(PIECES[self.rng.below(PIECES.len())]);
        }
        text
    }

    fn insert(&mut self) {
        let length = self.length();
        let position = self.rng.range(0, length);
        let text = self.random_text();
        if self.config.large || text.len() as isize + length <= MAX_LENGTH * 2 {
            let start_sequence = isize::from(self.rng.chance(50));
            self.uncollected_edits |= !self.collecting;
            self.apply(17, position, 0, start_sequence, &text);
        }
    }

    fn delete(&mut self) {
        let length = self.length();
        if length == 0 {
            return;
        }
        let (position, count) = if self.rng.chance(3) {
            (0, length)
        } else {
            let position = self.rng.range(0, length - 1);
            let most = if length > MAX_LENGTH || self.rng.chance(10) { length - position } else { (length - position).min(12) };
            (position, self.rng.range(1, most))
        };
        let start_sequence = isize::from(self.rng.chance(50));
        self.delete_at(position, count, start_sequence);
    }

    fn style(&mut self) {
        let length = self.length();
        let position = self.rng.range(-1, length + 1);
        let count = self.rng.range(-1, 20);
        if self.rng.chance(50) {
            let styles: Vec<u8> = (0..count.max(0)).map(|_| self.rng.below(4) as u8).collect();
            self.apply(19, position, 0, 0, &styles);
        } else {
            let value = self.rng.below(4) as isize;
            self.apply(20, position, count, value, &[]);
        }
    }

    fn undo(&mut self) {
        self.settle_history();
        if self.apply(22, 0, 0, 0, &[]).ret != 0 || self.apply(37, 0, 0, 0, &[]).ret == 0 {
            return;
        }
        let steps = self.apply(38, 0, 0, 0, &[]).ret;
        for _ in 0..steps {
            if !self.undo_step() {
                break;
            }
        }
    }

    /// Undo one step unless undoing an insertion would join a UTF-8 line end (see
    /// `joins_line_end`). Returns whether the step was performed.
    fn undo_step(&mut self) -> bool {
        let step = self.apply(39, 0, 0, 0, &[]);
        if step.ret == 0 && step.out[2] > 0 && self.joins_line_end(step.out[1], step.out[2]) {
            return false;
        }
        !self.apply(40, 0, 0, 0, &[]).failed
    }

    fn redo(&mut self) {
        self.settle_history();
        if self.apply(22, 0, 0, 0, &[]).ret != 0 || self.apply(41, 0, 0, 0, &[]).ret == 0 {
            return;
        }
        let steps = self.apply(42, 0, 0, 0, &[]).ret;
        for _ in 0..steps {
            let step = self.apply(43, 0, 0, 0, &[]);
            // A redone deletion saves markers the same way (see first_saved_deletion).
            if step.ret == 1
                && (self.first_saved_deletion(step.out[1], step.out[2]).is_some()
                    || self.joins_line_end(step.out[1], step.out[2]))
            {
                break;
            }
            self.apply(44, 0, 0, 0, &[]);
        }
    }

    fn tentative_undo(&mut self) {
        self.settle_history();
        if self.apply(27, 0, 0, 0, &[]).ret == 0 {
            return;
        }
        let steps = self.apply(28, 0, 0, 0, &[]).ret;
        for _ in 0..steps {
            if !self.undo_step() {
                break;
            }
        }
        self.apply(26, 0, 0, 0, &[]);
    }

    /// Restore an undo history the way an application does after reloading a
    /// session: delete it, then push every action back and set the points.
    fn restore_history(&mut self) {
        self.settle_history();
        let actions = self.apply(45, 0, 0, 0, &[]).ret;
        let mut saved = Vec::new();
        for act in 0..actions {
            let action_type = self.apply(54, act, 0, 0, &[]).ret;
            let position = self.apply(55, act, 0, 0, &[]).ret;
            let text = self.apply(56, act, 0, 0, &[]).bytes;
            saved.push((action_type, position, text));
        }
        let save_point = self.apply(47, 0, 0, 0, &[]).ret;
        let detach = self.apply(49, 0, 0, 0, &[]).ret;
        let tentative = self.apply(51, 0, 0, 0, &[]).ret;
        let current = self.apply(53, 0, 0, 0, &[]).ret;
        // Rebuilding change history replays every action, so it is only safe when the
        // actions were all recorded under the same guard.
        let change_history = self.replayable && (self.config.change_history || self.rng.chance(30));
        self.delete_undo_history();
        self.set_change_history(false);
        self.set_change_history(change_history);
        for (action_type, position, text) in &saved {
            self.apply(57, *action_type, *position, 0, &[]);
            self.apply(58, 0, 0, 0, text);
        }
        self.apply(46, save_point, 0, 0, &[]);
        self.apply(48, detach, 0, 0, &[]);
        self.apply(50, tentative, 0, 0, &[]);
        if self.apply(52, current, 0, 0, &[]).failed {
            // The history and the change history were discarded.
            self.history_on = false;
            self.replayable = false;
        }
    }

    fn random_step(&mut self) {
        let roll = self.rng.below(1000);
        match roll {
            0..=329 => self.insert(),
            330..=579 => self.delete(),
            580..=659 => self.style(),
            660..=719 => self.undo(),
            720..=759 => self.redo(),
            760..=789 => {
                let may_coalesce = isize::from(self.rng.chance(50));
                self.apply(31, may_coalesce, 0, 0, &[]);
            }
            790..=819 => {
                // Mostly balanced; the release build lets the depth go negative.
                if self.apply(33, 0, 0, 0, &[]).ret > 0 || self.rng.chance(5) {
                    self.apply(32, 0, 0, 0, &[]);
                }
            }
            820..=834 => {
                let token = self.rng.range(0, 1000);
                let may_coalesce = isize::from(self.rng.chance(50));
                self.apply(35, token, may_coalesce, 0, &[]);
            }
            835..=864 => {
                self.apply(23, 0, 0, 0, &[]);
            }
            865..=884 => {
                self.apply(25, 0, 0, 0, &[]);
            }
            885..=899 => self.tentative_undo(),
            900..=909 => {
                self.apply(26, 0, 0, 0, &[]);
            }
            910..=917 => {
                let collect = !self.rng.chance(30);
                self.collecting = self.apply(29, isize::from(collect), 0, 0, &[]).ret != 0;
                if !self.collecting {
                    self.replayable = false;
                }
            }
            918..=923 => {
                let read_only = isize::from(self.rng.chance(40));
                self.apply(21, read_only, 0, 0, &[]);
            }
            924..=927 => self.delete_undo_history(),
            928..=935 => {
                let set = self.config.change_history || self.rng.chance(30);
                self.set_change_history(set);
            }
            936..=941 => {
                let length = self.length();
                let size = if self.rng.chance(10) && !self.config.large {
                    i32::MAX as isize + 1
                } else {
                    length + self.rng.range(0, 3000)
                };
                self.apply(16, size, 0, 0, &[]);
            }
            942..=945 => {
                let lines = self.rng.range(0, 600);
                self.apply(15, lines, 0, 0, &[]);
            }
            946..=953 => {
                let index = self.rng.range(1, 3);
                self.apply(13, index, 0, 0, &[]);
            }
            954..=959 => {
                let index = self.rng.range(1, 3);
                self.apply(14, index, 0, 0, &[]);
            }
            960..=965 => {
                let unicode = isize::from(self.rng.chance(if self.config.unicode_line_ends { 80 } else { 20 }));
                self.apply(12, unicode, 0, 0, &[]);
            }
            966..=969 => {
                let utf8 = isize::from(self.rng.chance(if self.config.utf8 { 80 } else { 20 }));
                self.apply(11, utf8, 0, 0, &[]);
            }
            970..=981 => self.restore_history(),
            982..=987 => {
                let text = self.random_text();
                self.apply(64, 0, 0, 0, &text);
            }
            988..=991 => {
                self.apply(69, 0, 0, 0, &[]);
            }
            992..=995 => {
                self.apply(70, 0, 0, 0, &[]);
            }
            _ => {
                let length = self.length();
                let position = self.rng.range(0, length);
                let count = self.rng.range(0, length - position);
                self.apply(71, position, count, 0, &[]);
            }
        }
    }

    /// Compare every observable part of the state.
    fn compare_state(&mut self) {
        for op in [0, 3, 9, 10, 22, 24, 27, 28, 30, 33, 34, 37, 41, 45, 47, 49, 51, 53, 67, 68, 72] {
            self.apply(op, 0, 0, 0, &[]);
        }
        let length = self.length();
        self.apply(65, 0, length, 0, &[]);
        self.apply(66, 0, length, 0, &[]);
        // Out-of-range retrievals leave the buffer untouched.
        self.apply(65, length - 2, 4, 0, &[]);
        self.apply(66, -1, 3, 0, &[]);
        let lines = self.apply(3, 0, 0, 0, &[]).ret;
        for line in -1..=lines + 1 {
            self.apply(4, line, 0, 0, &[]);
            self.apply(5, line, 0, 0, &[]);
        }
        let indexes = self.apply(9, 0, 0, 0, &[]).ret;
        for index in [1, 2] {
            if indexes & index != 0 {
                for line in 0..=lines {
                    self.apply(7, line, index, 0, &[]);
                }
                let end = self.apply(7, lines, index, 0, &[]).ret;
                for _ in 0..8 {
                    let position = self.rng.range(0, end + 1);
                    self.apply(8, position, index, 0, &[]);
                }
            }
        }
        for position in -1..=length + 1 {
            self.apply(1, position, 0, 0, &[]);
            self.apply(2, position, 0, 0, &[]);
            self.apply(6, position, 0, 0, &[]);
        }
        for position in 0..=length {
            self.apply(60, position, 0, 0, &[]);
            self.apply(61, position, 0, 0, &[]);
            self.apply(62, position, 0, 0, &[]);
            self.apply(63, position, 0, 0, &[]);
        }
        let actions = self.apply(45, 0, 0, 0, &[]).ret;
        for act in 0..actions {
            self.apply(54, act, 0, 0, &[]);
            self.apply(55, act, 0, 0, &[]);
            self.apply(56, act, 0, 0, &[]);
        }
        for value in self.port.take_per_line() {
            self.log.add(value);
        }
    }

    fn run(&mut self, steps: usize) -> usize {
        let config = self.config;
        self.apply(11, isize::from(config.utf8), 0, 0, &[]);
        self.apply(12, isize::from(config.unicode_line_ends), 0, 0, &[]);
        if config.indexes != 0 {
            self.apply(13, config.indexes, 0, 0, &[]);
        }
        self.set_change_history(config.change_history);
        self.compare_state();
        for step in 0..steps {
            self.step = step;
            if self.trace {
                eprintln!("step {step} of {config:?}");
            }
            self.random_step();
            // Keep documents small enough to compare in full after every step.
            if !config.large || self.length() > MAX_LENGTH * 3 {
                let mut attempts = 0;
                while self.length() > MAX_LENGTH {
                    let length = self.length();
                    let count = self.rng.range(1, length - MAX_LENGTH / 2);
                    let position = self.rng.range(0, length - count);
                    if self.apply(22, 0, 0, 0, &[]).ret != 0 {
                        self.apply(21, 0, 0, 0, &[]);
                    }
                    attempts += 1;
                    if self.delete_at(position, count, 0).is_none() && attempts > 20 {
                        self.set_change_history(false);
                    }
                }
            }
            self.compare_state();
        }
        self.queries
    }
}

const STEPS: usize = 1500;

fn configs() -> Vec<Config> {
    let mut configs = Vec::new();
    for i in 0..16u64 {
        configs.push(Config {
            seed: 0x5EED_0000 + i * 7919,
            has_styles: i & 1 == 0,
            large: i & 2 != 0,
            utf8: i & 4 == 0,
            unicode_line_ends: i % 3 != 2,
            indexes: [0, 1, 2, 3][(i as usize / 2) % 4],
            change_history: i & 8 == 0 || i == 9,
            guard_saved_deletions: i & 1 == 1,
        });
    }
    configs
}

#[test]
fn cell_buffer_random_walks_as_recorded() {
    let mut recorded = Recorded::new("cell_buffer_random_walks");
    let mut queries = 0;
    for config in configs() {
        let mut walk = Walk::new(config);
        queries += walk.run(STEPS);
        recorded.check(&format!("seed {:#x}", config.seed), &walk.log);
    }
    eprintln!("cell buffer: {} configurations x {STEPS} steps, {queries} compared operations", configs().len());
    recorded.finish();
}

#[test]
fn cell_buffer_edge_cases_as_recorded() {
    let mut recorded = Recorded::new("cell_buffer_edge_cases");
    let mut walk = Walk::new(Config {
        seed: 1,
        has_styles: true,
        large: false,
        utf8: true,
        unicode_line_ends: true,
        indexes: 3,
        change_history: true,
        guard_saved_deletions: true,
    });
    walk.apply(11, 1, 0, 0, &[]);
    walk.apply(12, 1, 0, 0, &[]);
    walk.apply(13, 3, 0, 0, &[]);
    walk.set_change_history(true);
    // Splitting and joining CR LF and multibyte line ends at every position.
    for text in [&b"ab\r\ncd\r\n"[..], "x\u{2028}y\u{85}z\u{2029}".as_bytes(), "😀\r\n€\r".as_bytes()] {
        walk.apply(17, 0, 0, 0, text);
        let length = walk.length();
        for position in 0..=length {
            for insert in [&b"\n"[..], b"\r", b"q", &[0x80], &[0xE2], &[0xA8]] {
                walk.apply(17, position, 0, 0, insert);
                walk.compare_state();
                walk.delete_at(position, insert.len() as isize, 0);
                walk.compare_state();
            }
        }
        for position in 0..length {
            for count in 1..=length - position {
                // Undo may take back more than the deletion when actions coalesced.
                if position + count > walk.length()
                    || walk.first_saved_deletion(position, count).is_some()
                    || walk.joins_line_end(position, count)
                {
                    continue;
                }
                walk.apply(18, position, count, 0, &[]);
                walk.compare_state();
                walk.undo();
                walk.compare_state();
            }
        }
        let length = walk.length();
        if length > 0 {
            walk.delete_at(0, length, 0);
        }
        walk.compare_state();
    }
    // Insertions that cross a block of 128 line starts.
    for count in [127usize, 128, 129, 256, 257] {
        walk.apply(17, 0, 0, 0, &b"\n".repeat(count));
        walk.apply(17, 3, 0, 0, &b"\r".repeat(count));
        walk.compare_state();
    }
    // A standard document refuses 2 GiB.
    walk.apply(16, i32::MAX as isize + 1, 0, 0, &[]);
    walk.compare_state();
    recorded.check("edge cases", &walk.log);
    recorded.finish();
}

/// The standalone structures, with positions beyond 32 bits for the 64-bit forms.
struct Structures {
    p64: Partitioning<isize>,
    p32: Partitioning<i32>,
    rs64: RunStyles<isize, i32>,
    rs32: RunStyles<i32, i8>,
    sv: SparseVector<i32>,
}

fn partitioning_call<T: crate::sci::partitioning::PartitionInt>(
    p: &mut Partitioning<T>,
    op: i32,
    a: isize,
    b: isize,
    values: &[isize],
) -> isize {
    let t = T::from_isize;
    match op {
        0 => p.partitions().to_isize(),
        1 => p.length().to_isize(),
        2 => {
            p.insert_partition(t(a), t(b));
            0
        }
        3 => {
            p.set_partition_start_position(t(a), t(b));
            0
        }
        4 => {
            p.insert_text(t(a), t(b));
            0
        }
        5 => {
            p.remove_partition(t(a));
            0
        }
        6 => p.position_from_partition(t(a)).to_isize(),
        7 => p.partition_from_position(t(a)).to_isize(),
        8 => {
            p.delete_all();
            0
        }
        9 => {
            p.re_allocate(a);
            0
        }
        10 => {
            p.insert_partitions(t(a), values);
            0
        }
        _ => unreachable!(),
    }
}

macro_rules! run_styles_call {
    ($rs:expr, $op:expr, $a:expr, $b:expr, $c:expr, $d:ty, $s:ty) => {{
        let rs = $rs;
        let d = |v: isize| v as $d;
        let mut out = [0isize; 2];
        let mut failed = false;
        let ret = match $op {
            0 => rs.length() as isize,
            1 => rs.value_at(d($a)) as isize,
            2 => rs.find_next_change(d($a), d($b)) as isize,
            3 => rs.start_run(d($a)) as isize,
            4 => rs.end_run(d($a)) as isize,
            5 => {
                let result = rs.fill_range(d($a), $b as $s, d($c));
                out = [result.position as isize, result.fill_length as isize];
                isize::from(result.changed)
            }
            6 => {
                rs.set_value_at(d($a), $b as $s);
                0
            }
            7 => {
                rs.insert_space(d($a), d($b));
                0
            }
            8 => {
                rs.delete_all();
                0
            }
            9 => {
                rs.delete_range(d($a), d($b));
                0
            }
            10 => rs.runs() as isize,
            11 => isize::from(rs.all_same()),
            12 => isize::from(rs.all_same_as($a as $s)),
            13 => rs.find($a as $s, d($b)) as isize,
            14 => {
                failed = rs.check().is_err();
                0
            }
            _ => unreachable!(),
        };
        (ret, out, failed)
    }};
}

impl Structures {
    fn call(&mut self, kind: i32, op: i32, a: isize, b: isize, c: isize, values: &[isize]) -> (isize, [isize; 2], bool) {
        match kind {
            0 => (partitioning_call(&mut self.p64, op, a, b, values), [0; 2], false),
            1 => (partitioning_call(&mut self.p32, op, a, b, values), [0; 2], false),
            2 => run_styles_call!(&mut self.rs64, op, a, b, c, isize, i32),
            3 => run_styles_call!(&mut self.rs32, op, a, b, c, i32, i8),
            _ => {
                let sv = &mut self.sv;
                let mut failed = false;
                let ret = match op {
                    0 => sv.length(),
                    1 => sv.elements(),
                    2 => sv.position_of_element(a),
                    3 => sv.element_from_position(a),
                    4 => *sv.value_at(a) as isize,
                    5 => {
                        sv.set_value_at(a, b as i32);
                        0
                    }
                    6 => {
                        sv.insert_space(a, b);
                        0
                    }
                    7 => {
                        failed = sv.delete_position(a).is_err();
                        0
                    }
                    8 => {
                        sv.delete_all();
                        0
                    }
                    9 => {
                        sv.delete_range(a, b);
                        0
                    }
                    10 => sv.position_next(a),
                    11 => sv.index_after(a),
                    12 => sv.extract(a) as isize,
                    _ => unreachable!(),
                };
                (ret, [0; 2], failed)
            }
        }
    }
}

struct StructureWalk {
    rng: Rng,
    port: Structures,
    log: Digest,
    /// Unit of positions: 1, or a stride that puts positions beyond 32 bits.
    scale: isize,
    step: usize,
    compared: usize,
}

impl StructureWalk {
    fn apply(&mut self, kind: i32, op: i32, a: isize, b: isize, c: isize, values: &[isize]) -> isize {
        if std::env::var_os("NOTEX_SCI_TRACE").is_some() {
            eprintln!("  structure {kind} op {op}({a}, {b}, {c}, {values:?})");
        }
        let (ret, out, failed) = self.port.call(kind, op, a, b, c, values);
        self.compared += 1;
        self.log.add((ret, out[0], out[1]));
        self.log.add(failed);
        ret
    }

    fn partitioning_step(&mut self, kind: i32) {
        let scale = if kind == 0 { self.scale } else { 1 };
        let partitions = self.apply(kind, 0, 0, 0, 0, &[]);
        let length = self.apply(kind, 1, 0, 0, 0, &[]);
        match self.rng.below(10) {
            0 | 1 => {
                let partition = self.rng.range(1, partitions);
                let low = self.apply(kind, 6, partition - 1, 0, 0, &[]);
                let high = self.apply(kind, 6, partition, 0, 0, &[]);
                let position = low + (high - low) / 2;
                self.apply(kind, 2, partition, position, 0, &[]);
            }
            2 => {
                let partition = self.rng.range(1, partitions);
                let low = self.apply(kind, 6, partition - 1, 0, 0, &[]);
                let count = self.rng.range(0, 5);
                let values: Vec<isize> = (0..count).map(|i| low + i).collect();
                self.apply(kind, 10, partition, 0, 0, &values);
            }
            3 | 4 => {
                let partition = self.rng.range(0, partitions);
                let delta = self.rng.range(-3, 10) * scale;
                let delta = delta.max(-length);
                self.apply(kind, 4, partition, delta, 0, &[]);
            }
            5 => {
                if partitions > 1 {
                    let partition = self.rng.range(1, partitions - 1);
                    self.apply(kind, 5, partition, 0, 0, &[]);
                }
            }
            6 => {
                // ApplyStep(partition + 1) runs first, so the original requires a
                // partition before the last, as CellBuffer's SetLineStart does.
                if partitions > 1 {
                    let partition = self.rng.range(1, partitions - 1);
                    let position = self.rng.range(0, length);
                    self.apply(kind, 3, partition, position, 0, &[]);
                }
            }
            7 => {
                let size = self.rng.range(0, 300);
                self.apply(kind, 9, size, 0, 0, &[]);
            }
            8 => {
                if self.rng.chance(5) {
                    self.apply(kind, 8, 0, 0, 0, &[]);
                }
            }
            _ => {}
        }
        let partitions = self.apply(kind, 0, 0, 0, 0, &[]);
        let length = self.apply(kind, 1, 0, 0, 0, &[]);
        for partition in -1..=partitions + 1 {
            self.apply(kind, 6, partition, 0, 0, &[]);
        }
        for _ in 0..16 {
            let position = self.rng.range(-2, length + 2);
            self.apply(kind, 7, position, 0, 0, &[]);
        }
    }

    fn run_styles_step(&mut self, kind: i32) {
        let scale = if kind == 2 { self.scale } else { 1 };
        let length = self.apply(kind, 0, 0, 0, 0, &[]);
        let value = self.rng.range(0, 4);
        match self.rng.below(8) {
            0 | 1 => {
                let position = self.rng.range(0, length);
                let count = self.rng.range(1, 6) * scale;
                self.apply(kind, 7, position, count, 0, &[]);
            }
            2 | 3 => {
                let position = self.rng.range(0, length);
                let count = self.rng.range(-1, length - position);
                self.apply(kind, 5, position, value, count, &[]);
            }
            4 => {
                if length > 0 {
                    let position = self.rng.range(0, length - 1);
                    self.apply(kind, 6, position, value, 0, &[]);
                }
            }
            5 => {
                let position = self.rng.range(0, length);
                let count = self.rng.range(0, (length - position).min(8 * scale));
                self.apply(kind, 9, position, count, 0, &[]);
            }
            6 => {
                if self.rng.chance(5) {
                    self.apply(kind, 8, 0, 0, 0, &[]);
                }
            }
            _ => {}
        }
        let length = self.apply(kind, 0, 0, 0, 0, &[]);
        for op in [10, 11, 14] {
            self.apply(kind, op, 0, 0, 0, &[]);
        }
        for v in 0..4 {
            self.apply(kind, 12, v, 0, 0, &[]);
        }
        for _ in 0..12 {
            let position = self.rng.range(0, length);
            self.apply(kind, 1, position, 0, 0, &[]);
            self.apply(kind, 3, position, 0, 0, &[]);
            self.apply(kind, 4, position, 0, 0, &[]);
            let end = self.rng.range(position, length);
            self.apply(kind, 2, position, end, 0, &[]);
            let value = self.rng.range(0, 4);
            self.apply(kind, 13, value, position, 0, &[]);
        }
    }

    fn sparse_step(&mut self) {
        let kind = 4;
        let length = self.apply(kind, 0, 0, 0, 0, &[]);
        let elements = self.apply(kind, 1, 0, 0, 0, &[]);
        match self.rng.below(9) {
            0 | 1 => {
                let position = self.rng.range(0, length);
                let value = self.rng.range(0, 3) as isize;
                self.apply(kind, 5, position, value, 0, &[]);
            }
            2 | 3 => {
                let position = self.rng.range(0, length);
                let count = self.rng.range(0, 5) * self.scale;
                self.apply(kind, 6, position, count, 0, &[]);
            }
            4 => {
                if length > 0 {
                    let position = self.rng.range(0, length - 1);
                    self.apply(kind, 7, position, 0, 0, &[]);
                }
            }
            5 => {
                let position = self.rng.range(0, length);
                let count = self.rng.range(0, (length - position).min(6 * self.scale));
                self.apply(kind, 9, position, count, 0, &[]);
            }
            6 => {
                // At the first and last element the original moves an int out (a copy)
                // and keeps the element; the port takes the value (see sparse_vector.rs).
                if elements > 1 {
                    let element = self.rng.range(1, elements - 1);
                    let position = self.apply(kind, 2, element, 0, 0, &[]);
                    self.apply(kind, 12, position, 0, 0, &[]);
                }
            }
            7 => {
                if self.rng.chance(5) {
                    self.apply(kind, 8, 0, 0, 0, &[]);
                }
            }
            _ => {}
        }
        let length = self.apply(kind, 0, 0, 0, 0, &[]);
        let elements = self.apply(kind, 1, 0, 0, 0, &[]);
        for element in 0..=elements {
            let position = self.apply(kind, 2, element, 0, 0, &[]);
            self.apply(kind, 4, position, 0, 0, &[]);
        }
        for _ in 0..12 {
            let position = self.rng.range(0, length);
            self.apply(kind, 3, position, 0, 0, &[]);
            self.apply(kind, 4, position, 0, 0, &[]);
            self.apply(kind, 10, position, 0, 0, &[]);
            if position < length {
                self.apply(kind, 11, position, 0, 0, &[]);
            }
        }
    }
}

#[test]
fn structures_random_walks_as_recorded() {
    let mut recorded = Recorded::new("structures_random_walks");
    let mut total = 0;
    for (seed, scale) in [(11u64, 1isize), (12, 1), (13, 1 << 31), (14, (1 << 33) + 7)] {
        let mut walk = StructureWalk {
            rng: Rng(seed),
            log: Digest::default(),
            port: Structures {
                p64: Partitioning::new(8),
                p32: Partitioning::new(8),
                rs64: RunStyles::new(),
                rs32: RunStyles::new(),
                sv: SparseVector::new(),
            },
            scale,
            step: 0,
            compared: 0,
        };
        for step in 0..4000 {
            walk.step = step;
            match walk.rng.below(5) {
                0 => walk.partitioning_step(0),
                1 => walk.partitioning_step(1),
                2 => walk.run_styles_step(2),
                3 => walk.run_styles_step(3),
                _ => walk.sparse_step(),
            }
        }
        total += walk.compared;
        recorded.check(&format!("seed {seed}"), &walk.log);
    }
    eprintln!("structures: 4 walks x 4000 steps, {total} compared operations");
    recorded.finish();
}
