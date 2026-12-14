//! The per-line data, decorations, fold state, character classes, case folders and DBCS
//! tables (`src/sci`) against what the original answered (see `recorded.rs`). Seeded random
//! operation sequences run on them, and every observable result is looked at after each
//! step. Operations stay inside the domain the document uses, where the original was
//! defined (for example no removal of line 0 from fold levels and no marker merge before
//! markers exist).

use super::recorded::{Digest, Recorded};
use crate::sci::case_folder::{CaseFolder, CaseFolderTable, CaseFolderUnicode};
use crate::sci::cell_buffer::PerLine;
use crate::sci::char_classify::{CharClassify, CharacterClass};
use crate::sci::contraction_state::ContractionState;
use crate::sci::dbcs;
use crate::sci::decoration::{Decoration, DecorationList};
use crate::sci::per_line::{LineAnnotation, LineLevels, LineMarkers, LineState, LineTabstops};

const SEEDS: u64 = 24;
const STEPS: usize = 2500;

/// splitmix64: small, seedable and good enough for operation sequences.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }

    /// Uniform in `low..=high`.
    fn range(&mut self, low: isize, high: isize) -> isize {
        assert!(low <= high);
        low + self.below((high - low + 1) as u64) as isize
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }

    fn pick<T: Copy>(&mut self, values: &[T]) -> T {
        values[self.below(values.len() as u64) as usize]
    }

    fn bytes(&mut self, length: usize, alphabet: &[u8]) -> Vec<u8> {
        (0..length).map(|_| self.pick(alphabet)).collect()
    }
}

fn compare_markers(log: &mut Digest, port: &LineMarkers, lines: isize, max_handle: i32, mask: i32) {
    for line in -1..=lines {
        log.add(port.mark_value(line));
        for which in -1..5 {
            log.add(port.handle_from_line(line, which as i32));
            log.add(port.number_from_line(line, which as i32));
        }
    }
    for handle in 0..=max_handle + 1 {
        log.add(port.line_from_handle(handle));
    }
    for start in [0, lines / 2] {
        for mask in [mask, -1] {
            log.add(port.marker_next(start, mask));
        }
    }
}

fn markers_run(seed: u64) -> Digest {
    let mut log = Digest::default();
    let mut rng = Rng::new(seed);
    let mut port = LineMarkers::new();
    let mut lines = rng.range(1, 12);
    let mut allocated = false;
    let mut max_handle = 0;
    for _ in 0..STEPS {
        let grow = lines < 40;
        match rng.below(16) {
            0 if rng.chance(10) => {
                port.init();
                allocated = false;
            }
            1 | 2 if grow => {
                let line = rng.range(0, lines);
                port.insert_line(line);
                lines += 1;
            }
            3 if grow => {
                let line = rng.range(0, lines);
                let count = rng.range(0, 4);
                port.insert_lines(line, count);
                lines += count;
            }
            4 | 5 if lines > 1 => {
                let line = rng.range(0, lines - 1);
                port.remove_line(line);
                lines -= 1;
            }
            6..=8 => {
                let line = if rng.chance(10) { lines } else { rng.range(0, lines - 1) };
                let number = rng.range(0, 31) as i32;
                log.add(port.add_mark(line, number, lines));
                max_handle += 1;
                allocated = true;
            }
            9 if allocated && lines >= 2 => {
                let line = rng.range(0, lines - 2);
                port.merge_markers(line);
            }
            10 | 11 => {
                let line = rng.range(-1, lines);
                let number = if rng.chance(15) { -1 } else { rng.range(0, 31) as i32 };
                let all = rng.chance(50);
                log.add(port.delete_mark(line, number, all));
            }
            12 | 13 => {
                let handle = rng.range(-1, max_handle as isize + 1) as i32;
                port.delete_mark_from_handle(handle);
            }
            _ => {}
        }
        let mask = rng.next() as i32;
        compare_markers(&mut log, &port, lines, max_handle, mask);
    }
    log
}

fn random_level(rng: &mut Rng) -> i32 {
    if rng.chance(5) {
        return rng.next() as i32;
    }
    let mut level = 0x400 + rng.range(0, 5) as i32;
    if rng.chance(35) {
        level |= 0x2000;
    }
    if rng.chance(10) {
        level |= 0x1000;
    }
    level
}

fn levels_run(seed: u64) -> Digest {
    let mut log = Digest::default();
    let mut rng = Rng::new(seed);
    let mut port = LineLevels::new();
    let mut lines = rng.range(1, 12);
    for _ in 0..STEPS {
        let grow = lines < 40;
        match rng.below(14) {
            0 if rng.chance(10) => {
                port.init();
            }
            1 if rng.chance(20) => {
                port.clear_levels();
            }
            2 | 3 if grow => {
                let line = rng.range(0, lines);
                port.insert_line(line);
                lines += 1;
            }
            4 if grow => {
                let line = rng.range(0, lines);
                let count = rng.range(0, 4);
                port.insert_lines(line, count);
                lines += count;
            }
            5 | 6 if lines > 2 => {
                let line = rng.range(0, lines - 1);
                port.remove_line(line);
                lines -= 1;
            }
            7 => {
                let size = rng.range(lines + 1, lines + 4);
                port.expand_levels(size);
            }
            _ => {
                let line = rng.range(-1, lines);
                let level = random_level(&mut rng);
                log.add(port.set_level(line, level, lines));
            }
        }
        for line in -1..=lines + 1 {
            log.add(port.level(line));
            log.add(port.fold_level(line));
            log.add(port.fold_parent(line));
        }
    }
    log
}

fn states_run(seed: u64) -> Digest {
    let mut log = Digest::default();
    let mut rng = Rng::new(seed);
    let mut port = LineState::new();
    let mut lines = rng.range(1, 12);
    for _ in 0..STEPS {
        let grow = lines < 40;
        match rng.below(12) {
            0 if rng.chance(10) => {
                port.init();
            }
            1 | 2 if grow => {
                let line = rng.range(0, lines);
                port.insert_line(line);
                lines += 1;
            }
            3 if grow => {
                let line = rng.range(0, lines);
                let count = rng.range(0, 4);
                port.insert_lines(line, count);
                lines += count;
            }
            4 | 5 if lines > 1 => {
                let line = rng.range(0, lines - 1);
                port.remove_line(line);
                lines -= 1;
            }
            6 => {
                let line = rng.range(-1, lines + 3);
                log.add(port.line_state(line));
            }
            _ => {
                let line = rng.range(-1, lines);
                let state = if rng.chance(20) { rng.next() as i32 } else { rng.range(0, 9) as i32 };
                log.add(port.set_line_state(line, state, lines));
            }
        }
        let max = port.max_line_state();
        log.add(max);
        for line in 0..max {
            log.add(port.line_state(line));
        }
    }
    log
}

const TEXT_ALPHABET: &[u8] = b"ab \n\nxyz\t\x80\xFF";

fn compare_annotations(log: &mut Digest, port: &LineAnnotation, lines: isize) {
    log.add(port.is_empty());
    for line in -1..=lines + 1 {
        log.add(port.multiple_styles(line));
        log.add(port.style(line));
        log.add(port.length(line));
        log.add(port.lines(line));
        log.add(port.text(line));
        log.add(port.styles(line));
    }
}

fn annotations_run(seed: u64) -> Digest {
    let mut log = Digest::default();
    let mut rng = Rng::new(seed);
    let mut port = LineAnnotation::new();
    let mut lines = rng.range(1, 12);
    for _ in 0..STEPS {
        let grow = lines < 30;
        match rng.below(14) {
            0 if rng.chance(10) => {
                if rng.chance(50) {
                    port.init();
                } else {
                    port.clear_all();
                }
            }
            1 | 2 if grow => {
                let line = rng.range(0, lines);
                port.insert_line(line);
                lines += 1;
            }
            3 if grow => {
                let line = rng.range(0, lines);
                let count = rng.range(0, 4);
                port.insert_lines(line, count);
                lines += count;
            }
            4 | 5 if lines > 1 => {
                let line = rng.range(0, lines);
                port.remove_line(line);
                lines -= 1;
            }
            6..=8 => {
                let line = rng.range(-1, lines);
                let text = (!rng.chance(15)).then(|| {
                    let length = rng.below(12) as usize;
                    let mut text = rng.bytes(length, TEXT_ALPHABET);
                    if rng.chance(10) {
                        text.push(0);
                        text.extend_from_slice(b"hidden");
                    }
                    text
                });
                port.set_text(line, text.as_deref());
            }
            9 | 10 => {
                let line = rng.range(0, lines);
                let style = rng.pick(&[0, 1, 5, 255, 256, 257, 300, -1, 32767, 32768, -32768, 65792, 70000]);
                // A style that reads as individual styles on text allocated without them
                // makes the original read and write past its allocation; skip it there.
                if style as i16 == 256 && port.length(line) > 0 && !port.multiple_styles(line) {
                    continue;
                }
                port.set_style(line, style);
            }
            11 | 12 => {
                let line = rng.range(-1, lines);
                let length = port.length(line).max(0) as usize;
                let styles = rng.bytes(length + 1, &[0, 1, 2, 3, 7, 200]);
                port.set_styles(line, &styles);
            }
            _ => {}
        }
        compare_annotations(&mut log, &port, lines);
    }
    log
}

fn tabstops_run(seed: u64) -> Digest {
    let mut log = Digest::default();
    let mut rng = Rng::new(seed);
    let mut port = LineTabstops::new();
    let mut lines = rng.range(1, 12);
    for _ in 0..STEPS {
        let grow = lines < 40;
        match rng.below(12) {
            0 if rng.chance(10) => {
                port.init();
            }
            1 | 2 if grow => {
                let line = rng.range(0, lines);
                port.insert_line(line);
                lines += 1;
            }
            3 if grow => {
                let line = rng.range(0, lines);
                let count = rng.range(0, 4);
                port.insert_lines(line, count);
                lines += count;
            }
            4 if lines > 1 => {
                let line = rng.range(0, lines);
                port.remove_line(line);
                lines -= 1;
            }
            5 => {
                let line = rng.range(0, lines + 1);
                log.add(port.clear_tabstops(line));
            }
            _ => {
                let line = rng.range(0, lines);
                let x = rng.range(1, 60) as i32;
                log.add(port.add_tabstop(line, x));
            }
        }
        for line in 0..=lines + 1 {
            let mut x = 0;
            loop {
                let next = port.next_tabstop(line, x);
                log.add(next);
                if next == 0 {
                    break;
                }
                x = next;
            }
        }
    }
    log
}

fn compare_decorations(log: &mut Digest, port: &DecorationList, length: isize) {
    log.add(port.current_indicator());
    log.add(port.current_value());
    log.add(port.click_notified());
    log.add(port.view().len());
    for deco in port.view() {
        log.add(deco.indicator());
        log.add(deco.length());
        log.add(deco.runs());
        log.add(deco.is_empty());
        for position in -1..=length + 1 {
            log.add(deco.value_at(position));
            log.add(deco.start_run(position));
            log.add(deco.end_run(position));
        }
        for position in [-1, 0, length / 2, length] {
            log.add(port.value_at(deco.indicator(), position));
            log.add(port.start(deco.indicator(), position));
            log.add(port.end(deco.indicator(), position));
        }
    }
    for position in -1..=length + 1 {
        log.add(port.all_on_for(position));
    }
}

fn decorations_run(seed: u64) -> Digest {
    let mut log = Digest::default();
    let mut rng = Rng::new(seed);
    let mut port = DecorationList::new();
    let mut length = rng.range(0, 30);
    port.insert_space(0, length);
    for _ in 0..STEPS {
        match rng.below(16) {
            0 | 1 => {
                let indicator = rng.range(0, 36) as i32;
                port.set_current_indicator(indicator);
            }
            2 => {
                let value = rng.pick(&[0, 1, 2, 3, -5, 100]);
                port.set_current_value(value);
            }
            3 if length < 120 => {
                let position = rng.range(0, length);
                let count = rng.range(1, 6);
                port.insert_space(position, count);
                length += count;
            }
            4 => {
                let position = rng.range(0, length);
                let count = rng.range(0, (length - position).min(8));
                port.delete_range(position, count);
                length -= count;
            }
            5 if rng.chance(15) => {
                port.delete_lexer_decorations();
            }
            6 if rng.chance(20) => {
                let notified = rng.chance(50);
                port.set_click_notified(notified);
            }
            _ => {
                let position = rng.range(0, length);
                let fill = rng.range(-1, length - position + 2);
                let value = if rng.chance(30) { 0 } else { rng.pick(&[port.current_value(), 1, 2, 3]) };
                let result = port.fill_range(position, value, fill);
                log.add((result.changed, result.position as i64, result.fill_length as i64));
            }
        }
        compare_decorations(&mut log, &port, length);
    }
    log
}

fn decoration_run(seed: u64) -> Digest {
    let mut log = Digest::default();
    let mut rng = Rng::new(seed);
    let indicator = rng.range(0, 35) as i32;
    let mut port = Decoration::new(indicator);
    let mut length = 0;
    for _ in 0..STEPS / 5 {
        if length < 60 && rng.chance(25) {
            let position = rng.range(0, length);
            let count = rng.range(1, 5);
            port.insert_space(position, count);
            length += count;
        } else {
            let position = rng.range(-1, length);
            let value = rng.range(0, 3) as i32;
            port.set_value_at(position, value);
        }
        log.add(port.indicator());
        log.add(port.length());
        log.add(port.runs());
        log.add(port.is_empty());
        for position in -1..=length + 1 {
            log.add(port.value_at(position));
            log.add(port.start_run(position));
            log.add(port.end_run(position));
        }
    }
    log
}

fn compare_contraction(log: &mut Digest, port: &ContractionState, lines: isize, materialized: bool) {
    assert_eq!(port.lines_in_doc(), lines);
    let displayed = port.lines_displayed();
    log.add(displayed);
    log.add(port.hidden_lines());
    for line in -1..=lines {
        log.add(port.visible(line));
        log.add(port.expanded(line));
        log.add(port.height(line));
        log.add(port.contracted_next(line));
        log.add(port.display_from_doc(line));
        log.add(port.display_last_from_doc(line));
        for sub in [0, 1, 5] {
            log.add(port.display_from_doc_sub(line, sub));
        }
    }
    log.add(port.display_from_doc(lines + 3));
    for display in -2..=displayed + 2 {
        log.add(port.doc_from_display(display));
    }
    for line in 0..=lines {
        log.add(port.fold_display_text(line).filter(|_| materialized));
    }
}

fn contraction_run(seed: u64) -> Digest {
    let mut log = Digest::default();
    let mut rng = Rng::new(seed);
    let mut port = ContractionState::new();
    let mut lines = 1;
    let mut materialized = false;
    let initial = rng.range(0, 20);
    port.insert_lines(0, initial);
    lines += initial;
    for _ in 0..STEPS {
        match rng.below(18) {
            0 if rng.chance(10) => {
                if rng.chance(50) {
                    port.clear();
                    lines = 1;
                } else {
                    port.show_all();
                }
                materialized = false;
            }
            1 | 2 if lines < 40 => {
                let line = rng.range(0, lines);
                let count = rng.range(1, 4);
                port.insert_lines(line, count);
                lines += count;
            }
            3 | 4 if lines > 1 => {
                let line = rng.range(0, lines - 1);
                let count = rng.range(1, (lines - line).min(4).min(lines - 1));
                port.delete_lines(line, count);
                lines -= count;
            }
            5..=7 => {
                let start = rng.range(-1, lines);
                let end = rng.range(start - 1, lines);
                let visible = rng.chance(45);
                log.add(port.set_visible(start, end, visible));
                materialized |= !visible;
            }
            8 | 9 => {
                let line = rng.range(-1, lines);
                let expanded = rng.chance(50);
                log.add(port.set_expanded(line, expanded));
                materialized |= !expanded;
            }
            10 => {
                log.add(port.expand_all());
            }
            11 | 12 => {
                let line = rng.range(0, lines);
                let height = rng.range(1, 4) as i32;
                log.add(port.set_height(line, height));
                materialized |= height != 1 && line < lines;
            }
            13 | 14 => {
                let line = rng.range(0, lines - 1);
                let text = match rng.below(5) {
                    0 => None,
                    1 => Some(Vec::new()),
                    _ => {
                        let length = rng.range(1, 3) as usize;
                        Some(rng.bytes(length, b"ab.\xE2"))
                    }
                };
                log.add(port.set_fold_display_text(line, text.as_deref()));
                materialized = true;
            }
            _ => {}
        }
        compare_contraction(&mut log, &port, lines, materialized);
    }
    log
}

fn char_classify_run(seed: u64) -> Digest {
    let mut log = Digest::default();
    let mut rng = Rng::new(seed);
    let mut port = CharClassify::new();
    let steps = STEPS / 10;
    for _ in 0..steps {
        if rng.chance(15) {
            let include = rng.chance(50);
            port.set_default_char_classes(include);
        } else {
            let value = rng.range(0, 3) as i32;
            let length = rng.below(20) as usize;
            let mut chars: Vec<u8> = (0..length).map(|_| rng.next() as u8).collect();
            chars.push(0);
            port.set_char_classes(&chars, CharacterClass::from_value(value).unwrap());
        }
        for ch in 0..=255u8 {
            log.add(port.class(ch) as i32);
            log.add(port.is_word(ch));
        }
        for value in 0..4 {
            let class = CharacterClass::from_value(value).unwrap();
            log.add(port.count_of_class(class));
            log.add(&port.chars_of_class(class)[..]);
        }
    }
    log
}

const CASE_SAMPLES: &[&str] = &[
    "A", "z", "Q", "ÀÉÖ", "ß", "ẞ", "İ", "ı", "Σς", "ΩЖ", "ǅ", "ﬃ", "Ⓐ", "𐐀", "😀", "\u{1E9E}", "K", "Å",
];

fn random_mixed(rng: &mut Rng) -> Vec<u8> {
    let mut mixed = Vec::new();
    for _ in 0..rng.below(8) {
        match rng.below(5) {
            0 => mixed.push(rng.range(0x20, 0x7E) as u8),
            1 => mixed.push(rng.range(0x80, 0xFF) as u8),
            2 => {
                // A truncated multi-byte sequence.
                let sample = rng.pick(CASE_SAMPLES).as_bytes();
                mixed.extend_from_slice(&sample[..sample.len().saturating_sub(1).max(1)]);
            }
            _ => mixed.extend_from_slice(rng.pick(CASE_SAMPLES).as_bytes()),
        }
    }
    mixed
}

fn case_folder_run(seed: u64) -> Digest {
    let mut log = Digest::default();
    let mut rng = Rng::new(seed);
    let unicode = seed % 2 == 1;
    let mut table = CaseFolderTable::new();
    let mut folder = CaseFolderUnicode::new();
    let steps = STEPS / 5;
    for _ in 0..steps {
        if rng.chance(10) {
            let (ch, translation) = (rng.next() as u8, rng.next() as u8);
            table.set_translation(ch, translation);
            folder.set_translation(ch, translation);
        } else if rng.chance(3) {
            table.standard_ascii();
            folder.standard_ascii();
        }
        let mixed = random_mixed(&mut rng);
        let port: &dyn CaseFolder = if unicode { &folder } else { &table };
        for size in [mixed.len() * 3 + 4, mixed.len(), mixed.len() / 2 + 1, 1] {
            let size = size.max(1);
            let mut actual = vec![0xAAu8; size];
            log.add(port.fold(&mut actual, &mixed));
            log.add(&actual[..]);
        }
    }
    log
}

/// Runs every seed and compares each with the recording.
fn check(name: &'static str, seeds: u64, run: impl Fn(u64) -> Digest) {
    let mut recorded = Recorded::new(name);
    for seed in 0..seeds {
        recorded.check(&format!("seed {seed}"), &run(seed));
    }
    recorded.finish();
}

#[test]
fn line_markers_as_recorded() {
    check("line_markers", SEEDS, markers_run);
}

#[test]
fn line_levels_as_recorded() {
    check("line_levels", SEEDS, levels_run);
}

#[test]
fn line_states_as_recorded() {
    check("line_states", SEEDS, states_run);
}

#[test]
fn line_annotations_as_recorded() {
    check("line_annotations", SEEDS, annotations_run);
}

#[test]
fn line_tabstops_as_recorded() {
    check("line_tabstops", SEEDS, tabstops_run);
}

#[test]
fn decorations_as_recorded() {
    check("decorations", SEEDS, decorations_run);
    check("decoration", SEEDS, decoration_run);
}

#[test]
fn contraction_state_as_recorded() {
    check("contraction_state", SEEDS, contraction_run);
}

#[test]
fn char_classify_as_recorded() {
    check("char_classify", SEEDS, char_classify_run);
}

#[test]
fn case_folders_as_recorded() {
    check("case_folders", SEEDS, case_folder_run);
}

#[test]
fn dbcs_as_recorded() {
    let mut recorded = Recorded::new("dbcs");
    let pages = [0, 1252, 931, 932, 933, 935, 936, 937, 948, 949, 950, 951, 1360, 1361, 1362, 65001, i32::MIN, i32::MAX];
    for page in pages {
        let mut log = Digest::default();
        log.add(dbcs::is_dbcs_code_page(page));
        for byte in 0..=255u8 {
            log.add(dbcs::dbcs_is_lead_byte(page, byte));
            log.add(dbcs::dbcs_is_trail_byte(page, byte));
        }
        for ch in -256..512 {
            log.add(dbcs::is_dbcs_valid_single_byte(page, ch));
        }
        recorded.check(&format!("code page {page}"), &log);
    }
    let mut log = Digest::default();
    for lead in 0..=255u8 {
        for trail in 0..=255u8 {
            log.add(i32::from(dbcs::dbcs_index(lead, trail)));
        }
    }
    recorded.check("index", &log);
    recorded.finish();

    // Code page numbers no encoding uses, so other tests sharing the registry are unaffected.
    let fill = |seed: u8| {
        move |map: &mut dbcs::FoldMap| {
            for (index, pair) in map.iter_mut().enumerate() {
                pair.chars = [index as u8, seed];
            }
        }
    };
    let entry = |page| dbcs::dbcs_get_fold_map(page).map(|map| map[0x7FFF].chars);
    assert_eq!((entry(-7771), entry(-7772)), (None, None));
    dbcs::dbcs_create_fold_map(-7771, fill(5));
    assert_eq!((entry(-7771), entry(-7772)), (Some([0xFF, 5]), None));
    dbcs::dbcs_create_fold_map(-7772, fill(9));
    assert_eq!((entry(-7771), entry(-7772)), (Some([0xFF, 5]), Some([0xFF, 9])));
    // A map that is there stays.
    dbcs::dbcs_create_fold_map(-7771, fill(11));
    assert_eq!((entry(-7771), entry(-7772)), (Some([0xFF, 5]), Some([0xFF, 9])));
}

#[test]
fn one_trait_drives_every_kind_of_per_line_data() {
    // The document drives all per-line data through one interface.
    let mut all: Vec<Box<dyn PerLine>> = vec![
        Box::new(LineMarkers::new()),
        Box::new(LineLevels::new()),
        Box::new(LineState::new()),
        Box::new(LineAnnotation::new()),
        Box::new(LineTabstops::new()),
    ];
    for per_line in &mut all {
        per_line.insert_lines(0, 3);
        per_line.insert_line(1);
        per_line.remove_line(1);
        per_line.init();
    }
}
