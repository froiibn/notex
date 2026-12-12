//! Differential tests of the Rust editor model (`src/sci/selection.rs`, `key_map.rs`,
//! `case_convert.rs`, `edit_model.rs`) against the original Selection.cxx, KeyMap.cxx,
//! CaseConvert.cxx and EditModel.cxx compiled unchanged from the pinned upstream sources
//! (`tests/native_sci_edit_model_oracle.cxx`). Seeded random operation sequences run on
//! both sides; every result is compared and, after each step, a snapshot of the whole
//! state.

use std::cell::Cell;
use std::ffi::c_void;
use std::rc::Rc;

use crate::sci::case_convert::{case_convert, case_convert_string, case_convert_string_owned, CaseConversion};
use crate::sci::document::{modification, DocModification, DocWatcher, Document, DocumentError, Status, ViewState};
use crate::sci::edit_model::{undo_selection_history_option, EditModel, ModelState, SelectionHistory, UndoRedo};
use crate::sci::key_map::{KeyMap, MAP_DEFAULT};
use crate::sci::selection::{SelTypes, Selection, SelectionPosition, SelectionRange, SelectionSegment};
use crate::sci::{Line, Position};

unsafe extern "C" {
    fn notex_sel_oracle_new() -> *mut c_void;
    fn notex_sel_oracle_free(oracle: *mut c_void);
    fn notex_sel_oracle_op(oracle: *mut c_void, op: i32, args: *const i64, text: *const u8, length: usize, status: *mut i32) -> i64;
    fn notex_sel_oracle_values(oracle: *mut c_void, length: *mut usize) -> *const i64;
    fn notex_model_oracle_new() -> *mut c_void;
    fn notex_model_oracle_free(oracle: *mut c_void);
    fn notex_model_oracle_op(oracle: *mut c_void, op: i32, args: *const i64, text: *const u8, length: usize, status: *mut i32) -> i64;
    fn notex_model_oracle_values(oracle: *mut c_void, length: *mut usize) -> *const i64;
    fn notex_key_map_oracle_new() -> *mut c_void;
    fn notex_key_map_oracle_free(map: *mut c_void);
    fn notex_key_map_oracle_clear(map: *mut c_void);
    fn notex_key_map_oracle_assign(map: *mut c_void, key: i32, modifiers: i32, msg: i32);
    fn notex_key_map_oracle_find(map: *const c_void, key: i32, modifiers: i32) -> i32;
    fn notex_key_map_oracle_dump(map: *const c_void, out: *mut i64, capacity: usize) -> usize;
    fn notex_case_oracle_convert(character: i32, conversion: i32, out: *mut u8, capacity: usize) -> i32;
    fn notex_case_oracle_convert_string(converted: *mut u8, size: usize, mixed: *const u8, len: usize, conversion: i32) -> usize;
    fn notex_case_oracle_convert_std_string(mixed: *const u8, len: usize, conversion: i32, out: *mut u8, capacity: usize) -> usize;
}

/// Deterministic generator (SplitMix64) so failures reproduce from the seed.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5DEE_CE66_D1CE_4E5B)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { (self.next() % n as u64) as usize }
    }

    fn range(&mut self, low: i64, high: i64) -> i64 {
        if high <= low { low } else { low + self.below((high - low + 1) as usize) as i64 }
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Reply {
    /// 0 returned, 2 runtime error, 4 other exception.
    status: i32,
    ret: i64,
    values: Vec<i64>,
}

fn slice_of(data: *const i64, length: usize) -> Vec<i64> {
    if length == 0 { Vec::new() } else { unsafe { std::slice::from_raw_parts(data, length) }.to_vec() }
}

fn first_difference(actual: &[i64], expected: &[i64], context: &str) -> ! {
    let index = actual.iter().zip(expected).position(|(a, b)| a != b).unwrap_or(actual.len().min(expected.len()));
    let from = index.saturating_sub(4);
    panic!(
        "{context}: values differ at {index} (lengths {} and {}): port {:?} original {:?}",
        actual.len(),
        expected.len(),
        &actual[from..actual.len().min(index + 8)],
        &expected[from..expected.len().min(index + 8)]
    );
}

fn compare(actual: &Reply, expected: &Reply, context: impl Fn() -> String) {
    if actual.status != expected.status || actual.ret != expected.ret {
        panic!("{}: returned {}/{} instead of {}/{}", context(), actual.status, actual.ret, expected.status, expected.ret);
    }
    if actual.values != expected.values {
        first_difference(&actual.values, &expected.values, &context());
    }
}

type OpFn = unsafe extern "C" fn(*mut c_void, i32, *const i64, *const u8, usize, *mut i32) -> i64;
type ValuesFn = unsafe extern "C" fn(*mut c_void, *mut usize) -> *const i64;

/// One C++ oracle object behind the common op interface.
struct Oracle {
    handle: *mut c_void,
    op: OpFn,
    values: ValuesFn,
    free: unsafe extern "C" fn(*mut c_void),
}

impl Oracle {
    fn selection() -> Self {
        Self { handle: unsafe { notex_sel_oracle_new() }, op: notex_sel_oracle_op, values: notex_sel_oracle_values, free: notex_sel_oracle_free }
    }

    fn model() -> Self {
        Self { handle: unsafe { notex_model_oracle_new() }, op: notex_model_oracle_op, values: notex_model_oracle_values, free: notex_model_oracle_free }
    }

    fn op(&mut self, op: i32, a: &[i64; 12], text: Option<&[u8]>) -> Reply {
        let (data, length) = match text {
            Some(text) => (text.as_ptr(), text.len()),
            None => (std::ptr::null(), 0),
        };
        let mut status = 0;
        let ret = unsafe { (self.op)(self.handle, op, a.as_ptr(), data, length, &mut status) };
        let mut count = 0;
        let values = unsafe { (self.values)(self.handle, &mut count) };
        let values = if status == 0 { slice_of(values, count) } else { Vec::new() };
        Reply { status, ret, values }
    }
}

impl Drop for Oracle {
    fn drop(&mut self) {
        unsafe { (self.free)(self.handle) };
    }
}

// ---- Shared snapshot helpers, in the order of the oracle ----

fn push_position(values: &mut Vec<i64>, sp: SelectionPosition) {
    values.push(sp.position() as i64);
    values.push(sp.virtual_space() as i64);
}

fn push_range(values: &mut Vec<i64>, range: &SelectionRange) {
    push_position(values, range.caret);
    push_position(values, range.anchor);
}

fn push_segment(values: &mut Vec<i64>, segment: &SelectionSegment) {
    push_position(values, segment.start);
    push_position(values, segment.end);
}

fn push_string(values: &mut Vec<i64>, text: &[u8]) {
    values.push(text.len() as i64);
    values.extend(text.iter().map(|&byte| i64::from(byte)));
}

fn push_text(values: &mut Vec<i64>, text: Option<&[u8]>) {
    match text {
        None => values.push(-1),
        Some(text) => push_string(values, text),
    }
}

fn sp(a: &[i64]) -> SelectionPosition {
    SelectionPosition::new(a[0] as Position, a[1] as Position)
}

fn sr(a: &[i64]) -> SelectionRange {
    SelectionRange::new(sp(a), sp(&a[2..]))
}

fn snapshot_selection(values: &mut Vec<i64>, sel: &Selection) {
    values.push(sel.sel_type as i64);
    values.push(sel.count() as i64);
    values.push(sel.main() as i64);
    values.push(i64::from(sel.move_extends()));
    values.push(i64::from(sel.tentative()));
    values.push(i64::from(sel.is_rectangular()));
    push_range(values, &sel.rectangular_copy());
    for r in 0..sel.count() {
        push_range(values, sel.range(r));
    }
    values.push(sel.main_caret() as i64);
    values.push(sel.main_anchor() as i64);
    push_segment(values, &sel.limits());
    push_segment(values, &sel.limits_for_rectangular_else_main());
    push_position(values, sel.start());
    values.push(i64::from(sel.empty()));
    push_position(values, sel.last());
    values.push(sel.length() as i64);
    push_string(values, sel.to_string().as_bytes());
}

fn sel_type_from(value: i64) -> SelTypes {
    match value {
        0 => SelTypes::None,
        1 => SelTypes::Stream,
        2 => SelTypes::Rectangle,
        3 => SelTypes::Lines,
        _ => SelTypes::Thin,
    }
}

/// The Rust side of the selection oracle.
struct SelectionPort {
    sel: Selection,
}

impl SelectionPort {
    /// Mirrors `SelectionOracle::Op`. Operation 24 (deserialize) is handled by the walk.
    fn op(&mut self, op: i32, a: &[i64; 12]) -> Reply {
        let mut values = Vec::new();
        let sel = &mut self.sel;
        let ret = match op {
            0 => {
                snapshot_selection(&mut values, sel);
                0
            }
            1 => {
                sel.set_selection(sr(a));
                0
            }
            2 => {
                sel.add_selection(sr(a));
                0
            }
            3 => {
                sel.add_selection_without_trim(sr(a));
                0
            }
            4 => {
                sel.drop_selection(a[0] as usize);
                0
            }
            5 => {
                sel.drop_additional_ranges();
                0
            }
            6 => {
                sel.tentative_selection(sr(a));
                0
            }
            7 => {
                sel.commit_tentative();
                0
            }
            8 => {
                sel.rotate_main();
                0
            }
            9 => {
                sel.set_main(a[0] as usize);
                0
            }
            10 => {
                sel.move_positions(a[0] != 0, a[1] as Position, a[2] as Position);
                0
            }
            11 => {
                sel.trim_selection(sr(a));
                0
            }
            12 => {
                sel.trim_other_selections(a[4] as usize, sr(a));
                0
            }
            13 => {
                sel.clear();
                0
            }
            14 => {
                sel.remove_duplicates();
                0
            }
            15 => {
                sel.truncate(a[0] as Position);
                0
            }
            16 => {
                sel.set_move_extends(a[0] != 0);
                0
            }
            17 => {
                sel.sel_type = sel_type_from(a[0]);
                0
            }
            18 => {
                *sel.rectangular() = sr(a);
                0
            }
            19 => {
                *sel.range_mut(a[4] as usize) = sr(a);
                0
            }
            20 => sel.character_in_selection(a[0] as Position) as i64,
            21 => sel.in_selection_for_eol(a[0] as Position) as i64,
            22 => sel.virtual_space_for(a[0] as Position) as i64,
            23 => sel.range_type(a[0] as usize) as i64,
            25 => {
                let mut ranges = sel.ranges_copy();
                ranges.reverse();
                sel.set_ranges(&ranges);
                0
            }
            26 => {
                range_operations(&mut values, a);
                0
            }
            27 => {
                position_operations(&mut values, a);
                0
            }
            _ => panic!("unknown operation {op}"),
        };
        Reply { status: 0, ret, values }
    }
}

fn range_operations(values: &mut Vec<i64>, a: &[i64; 12]) {
    let other = sr(&a[4..]);
    let p = sp(&a[4..]);
    let r = sr(a);
    let pos = a[8] as Position;
    let length = a[9] as Position;
    values.push(i64::from(r.empty()));
    values.push(r.length() as i64);
    values.push(i64::from(r.contains(pos)));
    values.push(i64::from(r.contains_position(p)));
    values.push(i64::from(r.contains_character(pos)));
    values.push(i64::from(r.contains_character_position(p)));
    push_segment(values, &r.intersect(other.as_segment()));
    push_segment(values, &r.as_segment());
    push_position(values, r.start());
    push_position(values, r.end());
    values.push(i64::from(r == other));
    values.push(i64::from(r < other));
    push_string(values, r.to_string().as_bytes());
    let mut started = r;
    started.start_set(p);
    push_range(values, &started);
    let mut ended = r;
    ended.end_set(p);
    push_range(values, &ended);
    let mut trimmed = r;
    values.push(i64::from(trimmed.trim(other)));
    push_range(values, &trimmed);
    let mut moved = r;
    moved.move_for_insert_delete(a[10] != 0, pos, length);
    push_range(values, &moved);
    let mut truncated = r;
    truncated.truncate(length);
    push_range(values, &truncated);
    let mut minimized = r;
    minimized.minimize_virtual_space();
    push_range(values, &minimized);
    let mut backed = r;
    values.push(i64::from(backed.back_space_virtual()));
    push_range(values, &backed);
    let mut swapped = r;
    swapped.swap();
    push_range(values, &swapped);
    let mut cleared = r;
    cleared.clear_virtual_space();
    push_range(values, &cleared);
}

fn position_operations(values: &mut Vec<i64>, a: &[i64; 12]) {
    let p = sp(a);
    let q = sp(&a[2..]);
    values.push(i64::from(p < q));
    values.push(i64::from(p > q));
    values.push(i64::from(p <= q));
    values.push(i64::from(p >= q));
    values.push(i64::from(p == q));
    values.push(i64::from(p != q));
    values.push(i64::from(p.is_valid()));
    push_string(values, p.to_string().as_bytes());
    let mut moved = p;
    moved.move_for_insert_delete(a[4] != 0, a[5] as Position, a[6] as Position, a[7] != 0);
    push_position(values, moved);
    let mut added = p;
    added.add(a[8] as Position);
    added.add_virtual_space(a[6] as Position);
    push_position(values, added);
    let mut virtual_set = p;
    virtual_set.set_virtual_space(a[8] as Position);
    push_position(values, virtual_set);
    let mut segment = SelectionSegment::new(p, q);
    push_segment(values, &segment);
    values.push(i64::from(segment.empty()));
    values.push(segment.length() as i64);
    segment.extend(SelectionPosition::new(a[5] as Position, a[6] as Position));
    push_segment(values, &segment);
    push_segment(values, &segment.subtract(a[8] as Position));
}

fn random_serialized(rng: &mut Rng, current: &str) -> Vec<u8> {
    const ALPHABET: &[u8] = b"0123456789-v,#RLTx";
    match rng.below(5) {
        // The current selection, as it is or with one byte changed, removed or added.
        0 => current.as_bytes().to_vec(),
        1 | 2 => {
            let mut text = current.as_bytes().to_vec();
            let at = rng.below(text.len() + 1);
            match rng.below(3) {
                0 if at < text.len() => text[at] = ALPHABET[rng.below(ALPHABET.len())],
                1 if at < text.len() => {
                    text.remove(at);
                }
                _ => text.insert(at, ALPHABET[rng.below(ALPHABET.len())]),
            }
            text
        }
        // A well formed selection.
        3 => {
            let mut text = String::new();
            let kind = rng.below(5);
            text.push_str(["", "", "R", "L", "T"][kind]);
            if rng.chance(40) {
                text.push_str(&format!("#{},", rng.below(6)));
            }
            let count = if kind == 2 || kind == 4 { 1 } else { 1 + rng.below(5) };
            for index in 0..count {
                if index > 0 {
                    text.push(',');
                }
                let position = |rng: &mut Rng| {
                    let mut s = format!("{}", rng.range(0, 40));
                    if rng.chance(25) {
                        s.push_str(&format!("v{}", rng.range(1, 6)));
                    }
                    s
                };
                text.push_str(&position(rng));
                if rng.chance(60) {
                    text.push('-');
                    text.push_str(&position(rng));
                }
            }
            text.into_bytes()
        }
        // Noise, including numbers out of range.
        _ => {
            if rng.chance(10) {
                return ["99999999999999999999", "R#99999999999999999999,1", "-9223372036854775808", "1-9223372036854775807v1", "#18446744073709551616"]
                    [rng.below(5)]
                .as_bytes()
                .to_vec();
            }
            (0..rng.below(14)).map(|_| ALPHABET[rng.below(ALPHABET.len())]).collect()
        }
    }
}

struct SelectionWalk {
    rng: Rng,
    oracle: Oracle,
    port: SelectionPort,
    seed: u64,
    step: usize,
    queries: usize,
    undefined: usize,
}

impl SelectionWalk {
    fn both(&mut self, op: i32, a: [i64; 12]) -> Reply {
        let expected = self.oracle.op(op, &a, None);
        let actual = self.port.op(op, &a);
        self.queries += 1;
        compare(&actual, &expected, || format!("selection operation {op}({a:?}) at step {} of seed {}", self.step, self.seed));
        expected
    }

    fn random_position(&mut self) -> [i64; 2] {
        [self.rng.range(-2, 45), if self.rng.chance(30) { self.rng.range(-2, 6) } else { 0 }]
    }

    fn random_range(&mut self) -> [i64; 4] {
        let caret = self.random_position();
        let anchor = if self.rng.chance(25) { caret } else { self.random_position() };
        [caret[0], caret[1], anchor[0], anchor[1]]
    }

    fn args(&mut self) -> [i64; 12] {
        let mut a = [0; 12];
        let first = self.random_range();
        let second = self.random_range();
        a[..4].copy_from_slice(&first);
        a[4..8].copy_from_slice(&second);
        a[8] = self.rng.range(-2, 45);
        a[9] = self.rng.range(-2, 20);
        a[10] = self.rng.range(0, 1);
        a[11] = self.rng.range(-3, 8);
        a
    }

    fn step(&mut self) {
        let count = self.port.sel.count();
        let mut a = self.args();
        let op = match self.rng.below(100) {
            0..=7 => 1,
            8..=27 => 2,
            28..=33 => 3,
            34..=38 => 4,
            39..=40 => 5,
            41..=45 => 6,
            46..=47 => 7,
            48..=50 => 8,
            51..=52 => 9,
            53..=62 => 10,
            63..=65 => 11,
            66..=67 => 12,
            68 => 13,
            69..=70 => 14,
            71..=72 => 15,
            73 => 16,
            74..=75 => 17,
            76..=77 => 18,
            78..=79 => 19,
            80..=82 => 20,
            83..=84 => 21,
            85..=86 => 22,
            87 => 23,
            88..=93 => 24,
            94 => 25,
            95..=97 => 26,
            _ => 27,
        };
        match op {
            // Indexes the original reads without a bounds check stay in range.
            9 | 19 => {
                a[0] = self.rng.below(count) as i64;
                a[4] = self.rng.below(count) as i64;
            }
            4 | 23 => a[0] = self.rng.range(0, count as i64 + 1),
            12 => a[4] = self.rng.range(0, count as i64 + 1),
            10 => {
                a[0] = self.rng.range(0, 1);
                a[1] = self.rng.range(0, 40);
                a[2] = self.rng.range(0, 12);
            }
            17 => a[0] = self.rng.range(0, 4),
            _ => {}
        }
        if op == 24 {
            let text = random_serialized(&mut self.rng, &self.port.sel.to_string());
            let expected = self.oracle.op(24, &a, Some(&text));
            assert_eq!(expected.status, 0, "deserializing {:?}", String::from_utf8_lossy(&text));
            let parsed = Selection::from_serialized(&text);
            match expected.ret {
                0 => self.port.sel = parsed.expect("a selection the original allocates for"),
                1 => {
                    // The original keeps no range here; the port keeps one at 0.
                    let sel = parsed.expect("no allocation needed");
                    assert_eq!((sel.count(), sel.main(), *sel.range(0)), (1, 0, SelectionRange::at(0)), "{:?}", String::from_utf8_lossy(&text));
                    self.undefined += 1;
                }
                _ => {}
            }
            self.queries += 1;
        } else {
            self.both(op, a);
        }
        self.both(0, [0; 12]);
    }
}

#[test]
fn selection_random_walks_match_original() {
    const SEEDS: u64 = 32;
    const STEPS: usize = 3000;
    let mut queries = 0;
    let mut undefined = 0;
    for seed in 0..SEEDS {
        let mut walk = SelectionWalk {
            rng: Rng::new(seed),
            oracle: Oracle::selection(),
            port: SelectionPort { sel: Selection::new() },
            seed,
            step: 0,
            queries: 0,
            undefined: 0,
        };
        walk.both(0, [0; 12]);
        for step in 0..STEPS {
            walk.step = step;
            walk.step();
        }
        queries += walk.queries;
        undefined += walk.undefined;
    }
    eprintln!(
        "selection: {SEEDS} seeds x {STEPS} steps = {} steps, {queries} compared operations, {undefined} serialized forms the original leaves undefined",
        SEEDS as usize * STEPS
    );
}

#[test]
fn selection_serialization_edge_cases_match_original() {
    let mut oracle = Oracle::selection();
    let cases: &[&str] = &[
        "0", "5", "5-9", "9-5", "5v2", "5v2-5v3", "#1,1,2", "#5,1,2", "#0,3", "R1-5", "R#3,1-5", "T#1,2v1-8v4", "L1-4,9-12", "L#1,1-4,9-12",
        "1,,2", "1,x", "1-", "1v", "-1", "--1", "1--1", "R1-5,junk", "#1", "#1,", "L", "R", "T", "", ",", "x", "#x", "R#1", "007-010", "1v-3",
        "99999999999999999999", "1-99999999999999999999", "R#99999999999999999999,1", "-9223372036854775808", "1-9223372036854775807",
    ];
    let mut compared = 0;
    for case in cases {
        let a = [0; 12];
        let expected = oracle.op(24, &a, Some(case.as_bytes()));
        assert_eq!(expected.status, 0, "{case}");
        let parsed = Selection::from_serialized(case.as_bytes()).expect("allocation");
        if expected.ret == 0 {
            let mut values = Vec::new();
            snapshot_selection(&mut values, &parsed);
            let original = oracle.op(0, &a, None);
            if values != original.values {
                first_difference(&values, &original.values, &format!("deserializing {case:?}"));
            }
            compared += 1;
        } else {
            assert_eq!((parsed.count(), parsed.main(), *parsed.range(0)), (1, 0, SelectionRange::at(0)), "{case:?}");
        }
    }
    eprintln!("selection serialization: {} forms, {compared} defined in the original and compared", cases.len());
}

// ---- KeyMap ----

fn dump_key_map(map: *const c_void) -> Vec<i64> {
    let count = unsafe { notex_key_map_oracle_dump(map, std::ptr::null_mut(), 0) };
    let mut out = vec![0; count * 3];
    unsafe { notex_key_map_oracle_dump(map, out.as_mut_ptr(), out.len()) };
    out
}

fn port_key_map(map: &KeyMap) -> Vec<i64> {
    map.get_key_map().iter().flat_map(|(km, &msg)| [i64::from(km.key), i64::from(km.modifiers), i64::from(msg)]).collect()
}

#[test]
fn key_map_matches_original() {
    const SEEDS: u64 = 8;
    const STEPS: usize = 4000;
    let mut finds = 0;
    for seed in 0..SEEDS {
        let mut rng = Rng::new(seed + 1000);
        let oracle = unsafe { notex_key_map_oracle_new() };
        let mut port = KeyMap::new();
        assert_eq!(port_key_map(&port), dump_key_map(oracle), "default table");
        let random_key = |rng: &mut Rng| match rng.below(4) {
            0 => {
                let entry = MAP_DEFAULT[rng.below(MAP_DEFAULT.len())];
                (entry.key, entry.modifiers)
            }
            1 => (rng.range(0, 400) as i32, rng.range(0, 31) as i32),
            2 => (rng.range(-5, 5) as i32, rng.range(-3, 40) as i32),
            _ => (i32::from(b'A') + rng.below(26) as i32, [0, 1, 2, 3, 4, 6, 8, 16][rng.below(8)]),
        };
        for step in 0..STEPS {
            match rng.below(100) {
                0 => {
                    port.clear();
                    unsafe { notex_key_map_oracle_clear(oracle) };
                }
                1..=40 => {
                    let (key, modifiers) = random_key(&mut rng);
                    let msg = if rng.chance(10) { 0 } else { rng.range(-1, 3000) as i32 };
                    port.assign_cmd_key(key, modifiers, msg);
                    unsafe { notex_key_map_oracle_assign(oracle, key, modifiers, msg) };
                }
                _ => {
                    let (key, modifiers) = random_key(&mut rng);
                    assert_eq!(port.find(key, modifiers), unsafe { notex_key_map_oracle_find(oracle, key, modifiers) }, "find({key}, {modifiers}) at step {step} of seed {seed}");
                    finds += 1;
                }
            }
            assert_eq!(port_key_map(&port), dump_key_map(oracle), "map at step {step} of seed {seed}");
        }
        unsafe { notex_key_map_oracle_free(oracle) };
    }
    eprintln!("key map: {SEEDS} seeds x {STEPS} steps = {} steps, {finds} finds compared", SEEDS as usize * STEPS);
}

// ---- CaseConvert ----

const CONVERSIONS: [CaseConversion; 3] = [CaseConversion::Fold, CaseConversion::Upper, CaseConversion::Lower];

fn original_convert(character: i32, conversion: CaseConversion) -> Option<Vec<u8>> {
    let mut out = [0u8; 16];
    let length = unsafe { notex_case_oracle_convert(character, conversion as i32, out.as_mut_ptr(), out.len()) };
    usize::try_from(length).ok().map(|length| out[..length].to_vec())
}

/// Converts with an output of `size` bytes on both sides and compares the result.
fn compare_string(mixed: &[u8], size: usize, conversion: CaseConversion) {
    // The original writes one byte beyond a zero sized output, so give it room.
    let mut original = vec![0xA5u8; size + 1];
    let expected = unsafe { notex_case_oracle_convert_string(original.as_mut_ptr(), size, mixed.as_ptr(), mixed.len(), conversion as i32) };
    let mut port = vec![0xA5u8; size];
    let actual = case_convert_string(&mut port, mixed, conversion);
    assert_eq!(actual, expected, "{conversion:?} of {mixed:02x?} into {size} bytes");
    if size > 0 {
        assert_eq!(port, original[..size], "{conversion:?} of {mixed:02x?} into {size} bytes");
    }
}

fn original_owned(mixed: &[u8], conversion: CaseConversion) -> Vec<u8> {
    let mut out = vec![0u8; mixed.len() * 3 + 8];
    let length = unsafe { notex_case_oracle_convert_std_string(mixed.as_ptr(), mixed.len(), conversion as i32, out.as_mut_ptr(), out.len()) };
    assert_ne!(length, usize::MAX, "std::string conversion threw");
    out.truncate(length);
    out
}

#[test]
fn case_convert_every_code_point_matches_original() {
    let mut characters = 0;
    let mut strings = 0;
    for conversion in CONVERSIONS {
        for character in -1..=0x11_0000 {
            assert_eq!(case_convert(character, conversion).map(<[u8]>::to_vec), original_convert(character, conversion), "{conversion:?} of {character:#x}");
            characters += 1;
            // The character's UTF-8 form (surrogates included, as the original's
            // encoder writes them) through the string conversion.
            if let Ok(value) = u32::try_from(character)
                && value < 0x11_0000
            {
                let mut utf8 = Vec::with_capacity(4);
                match value {
                    0..=0x7F => utf8.push(value as u8),
                    0x80..=0x7FF => utf8.extend([0xC0 | (value >> 6) as u8, 0x80 | (value & 0x3F) as u8]),
                    0x800..=0xFFFF => utf8.extend([0xE0 | (value >> 12) as u8, 0x80 | ((value >> 6) & 0x3F) as u8, 0x80 | (value & 0x3F) as u8]),
                    _ => utf8.extend([
                        0xF0 | (value >> 18) as u8,
                        0x80 | ((value >> 12) & 0x3F) as u8,
                        0x80 | ((value >> 6) & 0x3F) as u8,
                        0x80 | (value & 0x3F) as u8,
                    ]),
                }
                compare_string(&utf8, 16, conversion);
                strings += 1;
            }
        }
    }
    eprintln!("case conversion: {characters} characters and {strings} one character strings compared");
}

#[test]
fn case_convert_random_strings_match_original() {
    const SAMPLES: usize = 20000;
    // Pieces with expansions (ß, ΐ, ﬃ, İ), Greek final sigma, invalid and truncated
    // sequences, surrogates and noncharacters.
    let pieces: &[&[u8]] = &[
        b"a", b"Z", b" ", b"\0", "\u{df}".as_bytes(), "\u{390}".as_bytes(), "\u{fb03}".as_bytes(), "\u{130}".as_bytes(), "\u{3a3}".as_bytes(),
        "\u{3c2}".as_bytes(), "\u{1e9e}".as_bytes(), "\u{10400}".as_bytes(), "\u{212a}".as_bytes(), "\u{1f88}".as_bytes(), b"\xc3", b"\xe1\xba",
        b"\xed\xa0\x80", b"\xef\xbf\xbe", b"\xf4\x90\x80\x80", b"\xf0\x90", b"\x80", b"\xff", b"\xc0\xaf",
    ];
    let mut compared = 0;
    let mut rng = Rng::new(77);
    for sample in 0..SAMPLES {
        let mut text = Vec::new();
        for _ in 0..rng.below(12) {
            if rng.chance(20) {
                text.push(rng.next() as u8);
            } else {
                text.extend_from_slice(pieces[rng.below(pieces.len())]);
            }
        }
        for conversion in CONVERSIONS {
            let mut full = vec![0u8; text.len() * 3 + 8];
            let converted = case_convert_string(&mut full, &text, conversion);
            for size in [0, 1, text.len(), text.len() + 1, text.len() * 3, text.len() * 3 + 1, converted, converted + 1, rng.below(text.len() * 3 + 2)] {
                compare_string(&text, size, conversion);
                compared += 1;
            }
            assert_eq!(case_convert_string_owned(&text, conversion), original_owned(&text, conversion), "{conversion:?} of {text:02x?} (sample {sample})");
            compared += 1;
        }
    }
    eprintln!("case conversion: {SAMPLES} random strings, {compared} conversions compared");
}

// ---- EditModel ----

fn move_position_for_insertion(position: Position, start_insertion: Position, length: Position) -> Position {
    if position > start_insertion {
        return position + length;
    }
    position
}

fn move_position_for_deletion(position: Position, start_deletion: Position, length: Position) -> Position {
    if position > start_deletion {
        let end_deletion = start_deletion + length;
        if position > end_deletion {
            return position - length;
        }
        return start_deletion;
    }
    position
}

/// The model-related part of `Editor::NotifyModified`, the same as `ModelWatcher` in
/// the oracle.
struct ModelWatcher {
    model: *mut EditModel,
    top_line: Cell<Line>,
}

impl DocWatcher for ModelWatcher {
    fn notify_modify_attempt(&self, _doc: &mut Document, _user_data: usize) {}
    fn notify_save_point(&self, _doc: &mut Document, _user_data: usize, _at_save_point: bool) {}
    fn notify_modified(&self, doc: &mut Document, mh: &DocModification, _user_data: usize) {
        // SAFETY: the model outlives the watcher's registration, and the walk calls the
        // document through a raw pointer, so no reference to the model is live here.
        let m = unsafe { &mut *self.model };
        let flags = mh.modification_type;
        if m.undo_selection_history_option & undo_selection_history_option::ENABLED != 0
            && flags & modification::USER != 0
            && let Some(state) = &m.model_state
        {
            if flags & (modification::BEFORE_INSERT | modification::BEFORE_DELETE) != 0 {
                state.remember_selection_for_undo(doc.undo_current(), &m.sel);
                m.need_redo_remembered = true;
            }
            if flags & (modification::INSERT_TEXT | modification::DELETE_TEXT) != 0 && !doc.after_undo_sequence_start() {
                state.remember_selection_onto_stack(doc.undo_current(), self.top_line.get());
            }
        }
        if flags & modification::INSERT_TEXT != 0 {
            m.sel.move_positions(true, mh.position, mh.length);
            m.braces[0] = move_position_for_insertion(m.braces[0], mh.position, mh.length);
            m.braces[1] = move_position_for_insertion(m.braces[1], mh.position, mh.length);
        } else if flags & modification::DELETE_TEXT != 0 {
            m.sel.move_positions(false, mh.position, mh.length);
            m.braces[0] = move_position_for_deletion(m.braces[0], mh.position, mh.length);
            m.braces[1] = move_position_for_deletion(m.braces[1], mh.position, mh.length);
        }
        if mh.lines_added != 0 {
            let mut line_of_pos = doc.sci_line_from_position(mh.position);
            if mh.position > doc.line_start(line_of_pos) {
                line_of_pos += 1; // Affecting subsequent lines
            }
            if mh.lines_added > 0 {
                m.pcs.insert_lines(line_of_pos, mh.lines_added);
            } else {
                m.pcs.delete_lines(line_of_pos, -mh.lines_added);
            }
        }
    }
    fn notify_deleted(&self, _doc: &mut Document, _user_data: usize) {}
    fn notify_style_needed(&self, _doc: &mut Document, _user_data: usize, _end_pos: Position) {}
    fn notify_error_occurred(&self, _doc: &mut Document, _user_data: usize, _status: Status) {}
    fn notify_group_completed(&self, _doc: &mut Document, _user_data: usize) {}
}

struct OtherViewState;

impl ViewState for OtherViewState {
    fn truncate_undo(&self, _index: i32) {}
}

fn push_history(values: &mut Vec<i64>, history: &SelectionHistory) {
    values.push(i64::from(history.index_current));
    push_string(values, history.ss_current.as_bytes());
    values.push(history.stack.len() as i64);
    for (index, entry) in &history.stack {
        values.push(i64::from(*index));
        push_string(values, entry.selection.as_bytes());
        values.push(entry.top_line as i64);
    }
}

/// The Rust side of the model oracle.
struct ModelPort {
    model: Box<EditModel>,
    watcher: Rc<ModelWatcher>,
}

impl ModelPort {
    fn new() -> Self {
        let mut model = EditModel::new();
        let watcher = Rc::new(ModelWatcher { model: std::ptr::from_mut(&mut *model), top_line: Cell::new(0) });
        let doc = model.pdoc_ptr();
        unsafe { (*doc).add_watcher(watcher.clone(), 0) };
        Self { model, watcher }
    }

    /// The document, reached without borrowing the model so the watcher can change it.
    fn doc(&self) -> *mut Document {
        self.model.pdoc_ptr()
    }

    fn snapshot(&self, values: &mut Vec<i64>) {
        let m = &*self.model;
        let d = m.pdoc();
        values.push(i64::from(m.in_overstrike));
        values.push(i64::from(m.x_offset));
        values.push(i64::from(m.track_line_width));
        values.push(i64::from(m.caret.active));
        values.push(i64::from(m.caret.on));
        values.push(i64::from(m.caret.period));
        push_position(values, m.pos_drag);
        values.push(m.braces[0] as i64);
        values.push(m.braces[1] as i64);
        values.push(i64::from(m.braces_match_style));
        values.push(i64::from(m.highlight_guide_column));
        values.push(i64::from(m.has_focus));
        values.push(i64::from(m.primary_selection));
        push_string(values, &m.copy_separator);
        values.push(i64::from(m.ime_interaction));
        values.push(i64::from(m.bidirectional));
        values.push(i64::from(m.fold_flags));
        values.push(i64::from(m.fold_display_text_style));
        values.push(m.hotspot.first() as i64);
        values.push(m.hotspot.last() as i64);
        values.push(i64::from(m.hotspot_single_line));
        values.push(m.hover_indicator_pos as i64);
        values.push(i64::from(m.change_history_option));
        values.push(i64::from(m.wrap_width));
        values.push(i64::from(m.undo_selection_history_option));
        values.push(i64::from(m.need_redo_remembered));
        values.push(i64::from(m.bidirectional_enabled()));
        values.push(i64::from(m.bidirectional_r2l()));
        let mode = m.current_surface_mode();
        values.push(i64::from(mode.code_page));
        values.push(i64::from(mode.bidi_r2l));
        push_text(values, m.get_default_fold_display_text());
        snapshot_selection(values, &m.sel);
        let lines = d.lines_total();
        values.push(d.length() as i64);
        values.push(lines as i64);
        values.push(i64::from(d.undo_current()));
        values.push(m.pcs.lines_in_doc() as i64);
        values.push(m.pcs.lines_displayed() as i64);
        for line in 0..lines {
            values.push(i64::from(m.pcs.expanded(line)));
            values.push(i64::from(m.pcs.visible(line)));
            push_text(values, m.get_fold_display_text(line));
        }
        for line in 0..=lines {
            values.push(m.line_end_in_selection(line) as i64);
            values.push(m.virtual_space_for_line(line) as i64);
            values.push(i64::from(m.get_mark(line)));
        }
        let vss = d.get_view_state(m.view_key());
        let kind = match &vss {
            None => 0,
            Some(vss) => {
                let any: Rc<dyn std::any::Any> = vss.clone();
                if any.downcast::<ModelState>().is_ok() { 1 } else { 2 }
            }
        };
        values.push(kind);
        values.push(i64::from(m.model_state.is_some()));
        if let Some(state) = &m.model_state {
            let same = vss.as_ref().is_some_and(|vss| std::ptr::addr_eq(Rc::as_ptr(vss), Rc::as_ptr(state)));
            values.push(i64::from(same));
            push_history(values, &state.history_for_undo.borrow());
            push_history(values, &state.history_for_redo.borrow());
        }
    }

    fn op(&mut self, op: i32, a: &[i64; 12], text: Option<&[u8]>) -> Reply {
        let mut values = Vec::new();
        let doc = self.doc();
        let text_bytes = text.unwrap_or_default();
        let result: Result<i64, DocumentError> = (|| {
            Ok(match op {
                0 => {
                    self.snapshot(&mut values);
                    0
                }
                1 => {
                    self.model.ensure_model_state();
                    unsafe { (*doc).insert_string(a[0] as Position, text_bytes) }? as i64
                }
                2 => {
                    self.model.ensure_model_state();
                    i64::from(unsafe { (*doc).delete_chars(a[0] as Position, a[1] as Position) })
                }
                3 => {
                    self.model.ensure_model_state();
                    unsafe { (*doc).undo() }? as i64
                }
                4 => {
                    self.model.ensure_model_state();
                    unsafe { (*doc).redo() as i64 }
                }
                5 => {
                    unsafe { (*doc).begin_undo_action(a[0] != 0) };
                    0
                }
                6 => {
                    unsafe { (*doc).end_undo_action() };
                    0
                }
                7 => i64::from(unsafe { (*doc).set_dbcs_code_page(a[0] as i32) }),
                8 => i64::from(unsafe { (*doc).add_mark(a[0] as Line, a[1] as i32) }),
                9 => {
                    unsafe { (*doc).change_history_set(a[0] != 0) };
                    0
                }
                10 => i64::from(self.model.pcs.set_expanded(a[0] as Line, a[1] != 0)),
                11 => i64::from(self.model.pcs.set_fold_display_text(a[0] as Line, text)),
                12 => i64::from(self.model.pcs.set_visible(a[0] as Line, a[1] as Line, a[2] != 0)),
                13 => {
                    self.model.set_default_fold_display_text(text);
                    0
                }
                14 => {
                    self.model.fold_display_text_style = a[0] as i32;
                    0
                }
                15 => {
                    self.model.bidirectional = a[0] as i32;
                    0
                }
                16 => {
                    self.model.change_history_option = a[0] as i32;
                    0
                }
                17 => {
                    self.model.change_undo_selection_history(a[0] as i32);
                    0
                }
                18 => {
                    self.model.ensure_model_state();
                    i64::from(self.model.model_state.is_some())
                }
                19 => {
                    self.model.sel.set_selection(sr(a));
                    0
                }
                20 => {
                    self.model.sel.add_selection(sr(a));
                    0
                }
                21 => {
                    self.model.braces = [a[0] as Position, a[1] as Position];
                    0
                }
                22 => {
                    // RememberCurrentSelectionForRedoOntoStack
                    if self.model.need_redo_remembered && self.model.pdoc().undo_sequence_depth() == 0 {
                        self.model.ensure_model_state();
                        if let Some(state) = &self.model.model_state {
                            state.remember_selection_for_redo_onto_stack(self.model.pdoc().undo_current(), &self.model.sel, self.watcher.top_line.get());
                            self.model.need_redo_remembered = false;
                        }
                    }
                    0
                }
                23 => match &self.model.model_state {
                    None => -1,
                    Some(state) => {
                        let sws = state.selection_from_stack(a[0] as i32, if a[1] != 0 { UndoRedo::Redo } else { UndoRedo::Undo });
                        push_string(&mut values, sws.selection.as_bytes());
                        values.push(sws.top_line as i64);
                        0
                    }
                },
                24 => {
                    self.watcher.top_line.set(a[0] as Line);
                    0
                }
                25 => {
                    let key = self.model.view_key();
                    self.model.pdoc_mut().set_view_state(key, Some(Rc::new(OtherViewState)));
                    0
                }
                26 => {
                    let key = self.model.view_key();
                    self.model.pdoc_mut().set_view_state(key, None);
                    self.model.model_state = None;
                    0
                }
                27 => {
                    unsafe { (*doc).set_read_only(a[0] != 0) };
                    0
                }
                28 => {
                    let lines = self.model.pdoc().lines_total();
                    self.model.pcs.clear();
                    self.model.pcs.insert_lines(0, lines - 1);
                    0
                }
                29 => {
                    self.model.fold_flags = a[0] as i32;
                    self.model.ime_interaction = a[1] as i32;
                    0
                }
                _ => panic!("unknown operation {op}"),
            })
        })();
        match result {
            Ok(ret) => Reply { status: 0, ret, values },
            Err(DocumentError::Runtime(_)) => Reply { status: 2, ret: 0, values: Vec::new() },
            Err(error) => panic!("operation {op} failed with {error:?}"),
        }
    }
}

impl Drop for ModelPort {
    fn drop(&mut self) {
        let watcher: Rc<dyn DocWatcher> = self.watcher.clone();
        unsafe { (*self.doc()).remove_watcher(&watcher, 0) };
    }
}

struct ModelWalk {
    rng: Rng,
    oracle: Oracle,
    port: ModelPort,
    seed: u64,
    step: usize,
    queries: usize,
    coverage: Coverage,
}

impl ModelWalk {
    fn both(&mut self, op: i32, a: [i64; 12], text: Option<&[u8]>) -> Reply {
        let expected = self.oracle.op(op, &a, text);
        let actual = self.port.op(op, &a, text);
        self.queries += 1;
        compare(&actual, &expected, || {
            format!("model operation {op}({a:?}, {:?}) at step {} of seed {}", text.map(String::from_utf8_lossy), self.step, self.seed)
        });
        expected
    }

    fn random_text(&mut self) -> Vec<u8> {
        const PIECES: &[&str] = &["a", "bc", "\n", "\r\n", "xyz", "\t", "\u{e9}", "\u{4e00}", "\r", "  ", "{", "}"];
        (0..1 + self.rng.below(5)).flat_map(|_| PIECES[self.rng.below(PIECES.len())].bytes()).collect()
    }

    fn step(&mut self) {
        let length = self.port.model.pdoc().length() as i64;
        let lines = self.port.model.pdoc().lines_total() as i64;
        let mut a = [0i64; 12];
        let op = match self.rng.below(100) {
            0..=24 => 1,
            25..=36 => 2,
            37..=42 => 3,
            43..=46 => 4,
            47..=48 => 5,
            49..=50 => 6,
            51 => 7,
            52..=54 => 8,
            55 => 9,
            56..=60 => 10,
            61..=63 => 11,
            64..=65 => 12,
            66..=67 => 13,
            68 => 14,
            69 => 15,
            70 => 16,
            71..=72 => 17,
            73 => 18,
            74..=78 => 19,
            79..=82 => 20,
            83 => 21,
            84..=86 => 22,
            87..=89 => 23,
            90 => 24,
            91 => 25,
            92 => 26,
            93 => 27,
            94 => 28,
            95 => 29,
            _ => 0,
        };
        let mut text: Option<Vec<u8>> = None;
        match op {
            1 => {
                a[0] = self.rng.range(0, length);
                text = Some(self.random_text());
            }
            2 => {
                a[0] = self.rng.range(0, length);
                a[1] = self.rng.range(if length > 300 { 20 } else { 1 }, if length > 300 { 120 } else { 8 });
            }
            5 => a[0] = self.rng.range(0, 1),
            7 => a[0] = [0, 932, 1252, 65001][self.rng.below(4)],
            8 => {
                a[0] = self.rng.range(-1, lines);
                a[1] = self.rng.range(0, 24);
            }
            9 => a[0] = self.rng.range(0, 1),
            10 => {
                a[0] = self.rng.range(0, lines - 1);
                a[1] = self.rng.range(0, 1);
            }
            11 => {
                a[0] = self.rng.range(0, lines - 1);
                if self.rng.chance(80) {
                    text = Some(match self.rng.below(4) {
                        0 => Vec::new(),
                        1 => b"...".to_vec(),
                        2 => b"{x}\0hidden".to_vec(),
                        _ => self.random_text(),
                    });
                }
            }
            12 => {
                a[0] = self.rng.range(-1, lines);
                a[1] = self.rng.range(a[0], lines);
                a[2] = self.rng.range(0, 1);
            }
            13 => {
                if self.rng.chance(80) {
                    text = Some(match self.rng.below(3) {
                        0 => Vec::new(),
                        1 => b"[...]".to_vec(),
                        _ => self.random_text(),
                    });
                }
            }
            14 => a[0] = self.rng.range(0, 3),
            15 => a[0] = self.rng.range(0, 3),
            16 => a[0] = self.rng.range(0, 7),
            17 => a[0] = [0, 1, 3, 2][self.rng.below(4)],
            19 | 20 => {
                for index in [0, 2] {
                    a[index] = self.rng.range(0, length + 2);
                    a[index + 1] = if self.rng.chance(20) { self.rng.range(0, 4) } else { 0 };
                }
            }
            21 => {
                a[0] = self.rng.range(-1, length);
                a[1] = self.rng.range(-1, length);
            }
            23 => {
                a[0] = self.rng.range(-1, 40);
                a[1] = self.rng.range(0, 1);
            }
            24 => a[0] = self.rng.range(0, 100),
            27 => a[0] = i64::from(self.rng.chance(30)),
            29 => {
                a[0] = self.rng.range(0, 0xFF);
                a[1] = self.rng.range(0, 1);
            }
            _ => {}
        }
        let undo_before = self.undo_entries();
        self.both(op, a, text.as_deref());
        self.both(0, a, None);
        let undo_after = self.undo_entries();
        if undo_after < undo_before {
            self.coverage.truncations += 1;
        }
        self.coverage.max_undo_entries = self.coverage.max_undo_entries.max(undo_after);
        let m = &*self.port.model;
        let lines = m.pdoc().lines_total();
        if (0..lines).any(|line| m.get_fold_display_text(line).is_some()) {
            self.coverage.fold_text_steps += 1;
        }
        if m.sel.count() > 1 {
            self.coverage.multiple_selection_steps += 1;
        }
    }

    fn undo_entries(&self) -> usize {
        self.port.model.model_state.as_ref().map_or(0, |state| state.history_for_undo.borrow().stack.len() + state.history_for_redo.borrow().stack.len())
    }
}

/// How much of the model the walks reached.
#[derive(Debug, Default)]
struct Coverage {
    truncations: usize,
    max_undo_entries: usize,
    fold_text_steps: usize,
    multiple_selection_steps: usize,
}

#[test]
fn edit_model_construction_matches_original() {
    let mut oracle = Oracle::model();
    let mut port = ModelPort::new();
    let a = [0; 12];
    let expected = oracle.op(0, &a, None);
    let actual = port.op(0, &a, None);
    compare(&actual, &expected, || "construction state".to_owned());
    eprintln!("edit model construction: {} values compared", expected.values.len());
}

#[test]
fn edit_model_random_walks_match_original() {
    const SEEDS: u64 = 24;
    const STEPS: usize = 2000;
    let mut queries = 0;
    let mut total = Coverage::default();
    for seed in 0..SEEDS {
        let mut walk =
            ModelWalk { rng: Rng::new(seed + 500), oracle: Oracle::model(), port: ModelPort::new(), seed, step: 0, queries: 0, coverage: Coverage::default() };
        // Half of the walks record change history from the start.
        if seed % 2 == 0 {
            let mut a = [0; 12];
            a[0] = 1;
            walk.both(9, a, None);
        }
        // Most walks keep undo selection history on.
        if seed % 4 != 3 {
            let mut a = [0; 12];
            a[0] = 1;
            walk.both(17, a, None);
        }
        for step in 0..STEPS {
            walk.step = step;
            walk.step();
        }
        queries += walk.queries;
        total.truncations += walk.coverage.truncations;
        total.max_undo_entries = total.max_undo_entries.max(walk.coverage.max_undo_entries);
        total.fold_text_steps += walk.coverage.fold_text_steps;
        total.multiple_selection_steps += walk.coverage.multiple_selection_steps;
    }
    eprintln!("edit model: {SEEDS} seeds x {STEPS} steps = {} steps, {queries} compared operations, {total:?}", SEEDS as usize * STEPS);
    assert!(total.truncations > 0 && total.max_undo_entries > 0 && total.fold_text_steps > 0 && total.multiple_selection_steps > 0, "{total:?}");
}
