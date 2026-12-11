// Differential test of the Rust document layer (src/sci) against the original Scintilla
// classes compiled by the reference build (tests/native_sci_document_reference.cxx).
// Long seeded random operation sequences are applied to both and every observable result
// is compared after each step. Operations stay inside the domain the document uses, where
// the original is defined (for example no removal of line 0 from fold levels and no
// marker merge before markers exist).

use std::ffi::{CString, c_char, c_int, c_void};

#[path = "../src/sci/case_folder.rs"]
mod case_folder;
#[path = "../src/sci/char_classify.rs"]
mod char_classify;
#[path = "../src/sci/contraction_state.rs"]
mod contraction_state;
#[path = "../src/sci/dbcs.rs"]
mod dbcs;
#[path = "../src/sci/decoration.rs"]
mod decoration;
#[path = "../src/sci/interim_vectors.rs"]
mod interim_vectors;
#[path = "../src/sci/per_line.rs"]
mod per_line;

use case_folder::{CaseFolder, CaseFolderTable, CaseFolderUnicode};
use char_classify::{CharClassify, CharacterClass};
use contraction_state::ContractionState;
use decoration::{Decoration, DecorationList};
use per_line::{LineAnnotation, LineLevels, LineMarkers, LineState, LineTabstops, PerLine};

unsafe extern "C" {
    fn notex_sci_ref_markers_new() -> *mut c_void;
    fn notex_sci_ref_markers_free(object: *mut c_void);
    fn notex_sci_ref_markers(object: *mut c_void, op: c_int, a: i64, b: i64, c: i64) -> i64;
    fn notex_sci_ref_levels_new() -> *mut c_void;
    fn notex_sci_ref_levels_free(object: *mut c_void);
    fn notex_sci_ref_levels(object: *mut c_void, op: c_int, a: i64, b: i64, c: i64) -> i64;
    fn notex_sci_ref_states_new() -> *mut c_void;
    fn notex_sci_ref_states_free(object: *mut c_void);
    fn notex_sci_ref_states(object: *mut c_void, op: c_int, a: i64, b: i64, c: i64) -> i64;
    fn notex_sci_ref_annotations_new() -> *mut c_void;
    fn notex_sci_ref_annotations_free(object: *mut c_void);
    fn notex_sci_ref_annotations(object: *mut c_void, op: c_int, a: i64, b: i64) -> i64;
    fn notex_sci_ref_annotation_text(object: *mut c_void, line: i64) -> *const u8;
    fn notex_sci_ref_annotation_styles(object: *mut c_void, line: i64) -> *const u8;
    fn notex_sci_ref_annotation_set_text(object: *mut c_void, line: i64, text: *const c_char);
    fn notex_sci_ref_annotation_set_styles(object: *mut c_void, line: i64, styles: *const u8);
    fn notex_sci_ref_tabstops_new() -> *mut c_void;
    fn notex_sci_ref_tabstops_free(object: *mut c_void);
    fn notex_sci_ref_tabstops(object: *mut c_void, op: c_int, a: i64, b: i64) -> i64;
    fn notex_sci_ref_decorations_new(large: c_int) -> *mut c_void;
    fn notex_sci_ref_decorations_free(object: *mut c_void);
    fn notex_sci_ref_decorations(object: *mut c_void, op: c_int, a: i64, b: i64) -> i64;
    fn notex_sci_ref_decorations_fill(
        object: *mut c_void,
        position: i64,
        value: c_int,
        length: i64,
        changed_position: *mut i64,
        changed_length: *mut i64,
    ) -> c_int;
    fn notex_sci_ref_decorations_view(object: *mut c_void, index: i64, op: c_int, a: i64) -> i64;
    fn notex_sci_ref_decoration_new(large: c_int, indicator: c_int) -> *mut c_void;
    fn notex_sci_ref_decoration_free(object: *mut c_void);
    fn notex_sci_ref_decoration(object: *mut c_void, op: c_int, a: i64, b: i64) -> i64;
    fn notex_sci_ref_contraction_new(large: c_int) -> *mut c_void;
    fn notex_sci_ref_contraction_free(object: *mut c_void);
    fn notex_sci_ref_contraction(object: *mut c_void, op: c_int, a: i64, b: i64, c: i64) -> i64;
    fn notex_sci_ref_contraction_fold_text(object: *mut c_void, line: i64) -> *const c_char;
    fn notex_sci_ref_contraction_set_fold_text(object: *mut c_void, line: i64, text: *const c_char) -> c_int;
    fn notex_sci_ref_char_classify_new() -> *mut c_void;
    fn notex_sci_ref_char_classify_free(object: *mut c_void);
    fn notex_sci_ref_char_classify_set_default(object: *mut c_void, include_word_class: c_int);
    fn notex_sci_ref_char_classify_set(object: *mut c_void, chars: *const u8, character_class: c_int);
    fn notex_sci_ref_char_classify_chars(object: *mut c_void, character_class: c_int, buffer: *mut u8) -> c_int;
    fn notex_sci_ref_char_classify_class(object: *mut c_void, ch: c_int) -> c_int;
    fn notex_sci_ref_char_classify_is_word(object: *mut c_void, ch: c_int) -> c_int;
    fn notex_sci_ref_case_folder_new(unicode: c_int) -> *mut c_void;
    fn notex_sci_ref_case_folder_free(object: *mut c_void);
    fn notex_sci_ref_case_folder_set_translation(object: *mut c_void, ch: c_int, translation: c_int);
    fn notex_sci_ref_case_folder_standard_ascii(object: *mut c_void);
    fn notex_sci_ref_case_folder_fold(
        object: *mut c_void,
        folded: *mut u8,
        size_folded: usize,
        mixed: *const u8,
        len_mixed: usize,
    ) -> usize;
    fn notex_sci_ref_dbcs(op: c_int, code_page: c_int, ch: c_int) -> c_int;
    fn notex_sci_ref_dbcs_create_fold_map(code_page: c_int, seed: c_int);
    fn notex_sci_ref_dbcs_fold_map_entry(code_page: c_int, index: c_int) -> c_int;
}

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

/// Owns one original C++ object.
struct Native {
    object: *mut c_void,
    free: unsafe extern "C" fn(*mut c_void),
}

impl Native {
    fn new(object: *mut c_void, free: unsafe extern "C" fn(*mut c_void)) -> Self {
        assert!(!object.is_null());
        Self { object, free }
    }
}

impl Drop for Native {
    fn drop(&mut self) {
        unsafe { (self.free)(self.object) };
    }
}

/// Bytes of a C++ result pointer, `None` for null.
fn native_bytes<'a>(pointer: *const u8, length: usize) -> Option<&'a [u8]> {
    (!pointer.is_null()).then(|| unsafe { std::slice::from_raw_parts(pointer, length) })
}

fn c_text(text: &Option<Vec<u8>>) -> Option<CString> {
    text.as_ref().map(|bytes| {
        let end = bytes.iter().position(|&byte| byte == 0).unwrap_or(bytes.len());
        CString::new(&bytes[..end]).unwrap()
    })
}

fn c_pointer(text: &Option<CString>) -> *const c_char {
    text.as_ref().map_or(std::ptr::null(), |text| text.as_ptr())
}

fn compare_markers(native: &Native, port: &LineMarkers, lines: isize, max_handle: i32, mask: i32, context: &str) {
    let call = |op, a: isize, b: i64| unsafe { notex_sci_ref_markers(native.object, op, a as i64, b, 0) };
    for line in -1..=lines {
        assert_eq!(call(4, line, 0), i64::from(port.mark_value(line)), "{context}: mark value of {line}");
        for which in -1..5 {
            assert_eq!(call(11, line, which), i64::from(port.handle_from_line(line, which as i32)), "{context}: handle {line}/{which}");
            assert_eq!(call(12, line, which), i64::from(port.number_from_line(line, which as i32)), "{context}: number {line}/{which}");
        }
    }
    for handle in 0..=max_handle + 1 {
        assert_eq!(call(10, handle as isize, 0), port.line_from_handle(handle) as i64, "{context}: line of handle {handle}");
    }
    for start in [0, lines / 2] {
        for mask in [mask, -1] {
            assert_eq!(call(5, start, i64::from(mask)), port.marker_next(start, mask) as i64, "{context}: next {start}/{mask}");
        }
    }
}

fn markers_run(seed: u64) -> usize {
    let mut rng = Rng::new(seed);
    let native = Native::new(unsafe { notex_sci_ref_markers_new() }, notex_sci_ref_markers_free);
    let call = |op, a: isize, b: i64, c: isize| unsafe { notex_sci_ref_markers(native.object, op, a as i64, b, c as i64) };
    let mut port = LineMarkers::new();
    let mut lines = rng.range(1, 12);
    let mut allocated = false;
    let mut max_handle = 0;
    for step in 0..STEPS {
        let context = format!("markers seed {seed} step {step}");
        let grow = lines < 40;
        match rng.below(16) {
            0 if rng.chance(10) => {
                call(0, 0, 0, 0);
                port.init();
                allocated = false;
            }
            1 | 2 if grow => {
                let line = rng.range(0, lines);
                call(1, line, 0, 0);
                port.insert_line(line);
                lines += 1;
            }
            3 if grow => {
                let line = rng.range(0, lines);
                let count = rng.range(0, 4);
                call(2, line, count as i64, 0);
                port.insert_lines(line, count);
                lines += count;
            }
            4 | 5 if lines > 1 => {
                let line = rng.range(0, lines - 1);
                call(3, line, 0, 0);
                port.remove_line(line);
                lines -= 1;
            }
            6..=8 => {
                let line = if rng.chance(10) { lines } else { rng.range(0, lines - 1) };
                let number = rng.range(0, 31) as i32;
                let expected = call(6, line, i64::from(number), lines);
                assert_eq!(expected, i64::from(port.add_mark(line, number, lines)), "{context}: add mark");
                max_handle += 1;
                allocated = true;
            }
            9 if allocated && lines >= 2 => {
                let line = rng.range(0, lines - 2);
                call(7, line, 0, 0);
                port.merge_markers(line);
            }
            10 | 11 => {
                let line = rng.range(-1, lines);
                let number = if rng.chance(15) { -1 } else { rng.range(0, 31) as i32 };
                let all = rng.chance(50);
                let expected = call(8, line, i64::from(number), isize::from(all));
                assert_eq!(expected != 0, port.delete_mark(line, number, all), "{context}: delete mark");
            }
            12 | 13 => {
                let handle = rng.range(-1, max_handle as isize + 1) as i32;
                call(9, handle as isize, 0, 0);
                port.delete_mark_from_handle(handle);
            }
            _ => {}
        }
        let mask = rng.next() as i32;
        compare_markers(&native, &port, lines, max_handle, mask, &context);
    }
    STEPS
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

fn levels_run(seed: u64) -> usize {
    let mut rng = Rng::new(seed);
    let native = Native::new(unsafe { notex_sci_ref_levels_new() }, notex_sci_ref_levels_free);
    let call = |op, a: isize, b: i64, c: isize| unsafe { notex_sci_ref_levels(native.object, op, a as i64, b, c as i64) };
    let mut port = LineLevels::new();
    let mut lines = rng.range(1, 12);
    for step in 0..STEPS {
        let context = format!("levels seed {seed} step {step}");
        let grow = lines < 40;
        match rng.below(14) {
            0 if rng.chance(10) => {
                call(0, 0, 0, 0);
                port.init();
            }
            1 if rng.chance(20) => {
                call(5, 0, 0, 0);
                port.clear_levels();
            }
            2 | 3 if grow => {
                let line = rng.range(0, lines);
                call(1, line, 0, 0);
                port.insert_line(line);
                lines += 1;
            }
            4 if grow => {
                let line = rng.range(0, lines);
                let count = rng.range(0, 4);
                call(2, line, count as i64, 0);
                port.insert_lines(line, count);
                lines += count;
            }
            5 | 6 if lines > 2 => {
                let line = rng.range(0, lines - 1);
                call(3, line, 0, 0);
                port.remove_line(line);
                lines -= 1;
            }
            7 => {
                let size = rng.range(lines + 1, lines + 4);
                call(4, size, 0, 0);
                port.expand_levels(size);
            }
            _ => {
                let line = rng.range(-1, lines);
                let level = random_level(&mut rng);
                let expected = call(6, line, i64::from(level), lines);
                assert_eq!(expected, i64::from(port.set_level(line, level, lines)), "{context}: set level");
            }
        }
        for line in -1..=lines + 1 {
            assert_eq!(call(7, line, 0, 0), i64::from(port.level(line)), "{context}: level {line}");
            assert_eq!(call(8, line, 0, 0), i64::from(port.fold_level(line)), "{context}: fold level {line}");
            assert_eq!(call(9, line, 0, 0), port.fold_parent(line) as i64, "{context}: fold parent {line}");
        }
    }
    STEPS
}

fn states_run(seed: u64) -> usize {
    let mut rng = Rng::new(seed);
    let native = Native::new(unsafe { notex_sci_ref_states_new() }, notex_sci_ref_states_free);
    let call = |op, a: isize, b: i64, c: isize| unsafe { notex_sci_ref_states(native.object, op, a as i64, b, c as i64) };
    let mut port = LineState::new();
    let mut lines = rng.range(1, 12);
    for step in 0..STEPS {
        let context = format!("states seed {seed} step {step}");
        let grow = lines < 40;
        match rng.below(12) {
            0 if rng.chance(10) => {
                call(0, 0, 0, 0);
                port.init();
            }
            1 | 2 if grow => {
                let line = rng.range(0, lines);
                call(1, line, 0, 0);
                port.insert_line(line);
                lines += 1;
            }
            3 if grow => {
                let line = rng.range(0, lines);
                let count = rng.range(0, 4);
                call(2, line, count as i64, 0);
                port.insert_lines(line, count);
                lines += count;
            }
            4 | 5 if lines > 1 => {
                let line = rng.range(0, lines - 1);
                call(3, line, 0, 0);
                port.remove_line(line);
                lines -= 1;
            }
            6 => {
                let line = rng.range(-1, lines + 3);
                assert_eq!(call(5, line, 0, 0), i64::from(port.line_state(line)), "{context}: read state");
            }
            _ => {
                let line = rng.range(-1, lines);
                let state = if rng.chance(20) { rng.next() as i32 } else { rng.range(0, 9) as i32 };
                let expected = call(4, line, i64::from(state), lines);
                assert_eq!(expected, i64::from(port.set_line_state(line, state, lines)), "{context}: set state");
            }
        }
        let max = call(6, 0, 0, 0);
        assert_eq!(max, port.max_line_state() as i64, "{context}: max line state");
        for line in 0..max as isize {
            assert_eq!(call(5, line, 0, 0), i64::from(port.line_state(line)), "{context}: state {line}");
        }
    }
    STEPS
}

const TEXT_ALPHABET: &[u8] = b"ab \n\nxyz\t\x80\xFF";

fn compare_annotations(native: &Native, port: &LineAnnotation, lines: isize, context: &str) {
    let call = |op, a: isize| unsafe { notex_sci_ref_annotations(native.object, op, a as i64, 0) };
    assert_eq!(call(4, 0) != 0, port.is_empty(), "{context}: empty");
    for line in -1..=lines + 1 {
        assert_eq!(call(5, line) != 0, port.multiple_styles(line), "{context}: multiple styles {line}");
        assert_eq!(call(6, line), i64::from(port.style(line)), "{context}: style {line}");
        let length = call(9, line);
        assert_eq!(length, i64::from(port.length(line)), "{context}: length {line}");
        assert_eq!(call(10, line), i64::from(port.lines(line)), "{context}: lines {line}");
        let text = native_bytes(unsafe { notex_sci_ref_annotation_text(native.object, line as i64) }, length as usize);
        assert_eq!(text, port.text(line), "{context}: text {line}");
        let styles = native_bytes(unsafe { notex_sci_ref_annotation_styles(native.object, line as i64) }, length as usize);
        assert_eq!(styles, port.styles(line), "{context}: styles {line}");
    }
}

fn annotations_run(seed: u64) -> usize {
    let mut rng = Rng::new(seed);
    let native = Native::new(unsafe { notex_sci_ref_annotations_new() }, notex_sci_ref_annotations_free);
    let call = |op, a: isize, b: i64| unsafe { notex_sci_ref_annotations(native.object, op, a as i64, b) };
    let mut port = LineAnnotation::new();
    let mut lines = rng.range(1, 12);
    for step in 0..STEPS {
        let context = format!("annotations seed {seed} step {step}");
        let grow = lines < 30;
        match rng.below(14) {
            0 if rng.chance(10) => {
                if rng.chance(50) {
                    call(0, 0, 0);
                    port.init();
                } else {
                    call(8, 0, 0);
                    port.clear_all();
                }
            }
            1 | 2 if grow => {
                let line = rng.range(0, lines);
                call(1, line, 0);
                port.insert_line(line);
                lines += 1;
            }
            3 if grow => {
                let line = rng.range(0, lines);
                let count = rng.range(0, 4);
                call(2, line, count as i64);
                port.insert_lines(line, count);
                lines += count;
            }
            4 | 5 if lines > 1 => {
                let line = rng.range(0, lines);
                call(3, line, 0);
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
                let c_string = c_text(&text);
                unsafe { notex_sci_ref_annotation_set_text(native.object, line as i64, c_pointer(&c_string)) };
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
                call(7, line, i64::from(style));
                port.set_style(line, style);
            }
            11 | 12 => {
                let line = rng.range(-1, lines);
                let length = port.length(line).max(0) as usize;
                let styles = rng.bytes(length + 1, &[0, 1, 2, 3, 7, 200]);
                unsafe { notex_sci_ref_annotation_set_styles(native.object, line as i64, styles.as_ptr()) };
                port.set_styles(line, &styles);
            }
            _ => {}
        }
        compare_annotations(&native, &port, lines, &context);
    }
    STEPS
}

fn tabstops_run(seed: u64) -> usize {
    let mut rng = Rng::new(seed);
    let native = Native::new(unsafe { notex_sci_ref_tabstops_new() }, notex_sci_ref_tabstops_free);
    let call = |op, a: isize, b: i64| unsafe { notex_sci_ref_tabstops(native.object, op, a as i64, b) };
    let mut port = LineTabstops::new();
    let mut lines = rng.range(1, 12);
    for step in 0..STEPS {
        let context = format!("tabstops seed {seed} step {step}");
        let grow = lines < 40;
        match rng.below(12) {
            0 if rng.chance(10) => {
                call(0, 0, 0);
                port.init();
            }
            1 | 2 if grow => {
                let line = rng.range(0, lines);
                call(1, line, 0);
                port.insert_line(line);
                lines += 1;
            }
            3 if grow => {
                let line = rng.range(0, lines);
                let count = rng.range(0, 4);
                call(2, line, count as i64);
                port.insert_lines(line, count);
                lines += count;
            }
            4 if lines > 1 => {
                let line = rng.range(0, lines);
                call(3, line, 0);
                port.remove_line(line);
                lines -= 1;
            }
            5 => {
                let line = rng.range(0, lines + 1);
                assert_eq!(call(4, line, 0) != 0, port.clear_tabstops(line), "{context}: clear");
            }
            _ => {
                let line = rng.range(0, lines);
                let x = rng.range(1, 60) as i32;
                assert_eq!(call(5, line, i64::from(x)) != 0, port.add_tabstop(line, x), "{context}: add");
            }
        }
        for line in 0..=lines + 1 {
            let mut x = 0;
            loop {
                let next = call(6, line, i64::from(x));
                assert_eq!(next, i64::from(port.next_tabstop(line, x)), "{context}: next of {line} after {x}");
                if next == 0 {
                    break;
                }
                x = next as i32;
            }
        }
    }
    STEPS
}

fn compare_decorations(native: &Native, port: &DecorationList, length: isize, context: &str) {
    let call = |op, a: isize, b: isize| unsafe { notex_sci_ref_decorations(native.object, op, a as i64, b as i64) };
    assert_eq!(call(1, 0, 0), i64::from(port.current_indicator()), "{context}: current indicator");
    assert_eq!(call(3, 0, 0), i64::from(port.current_value()), "{context}: current value");
    assert_eq!(call(11, 0, 0) != 0, port.click_notified(), "{context}: click notified");
    assert_eq!(call(13, 0, 0), port.view().len() as i64, "{context}: view size");
    for (index, deco) in port.view().iter().enumerate() {
        let view = |op, a: isize| unsafe { notex_sci_ref_decorations_view(native.object, index as i64, op, a as i64) };
        assert_eq!(view(0, 0), i64::from(deco.indicator()), "{context}: indicator of {index}");
        assert_eq!(view(1, 0), deco.length() as i64, "{context}: length of {index}");
        assert_eq!(view(5, 0), deco.runs() as i64, "{context}: runs of {index}");
        assert_eq!(view(6, 0) != 0, deco.is_empty(), "{context}: empty {index}");
        for position in -1..=length + 1 {
            assert_eq!(view(2, position), i64::from(deco.value_at(position)), "{context}: value {index}@{position}");
            assert_eq!(view(3, position), deco.start_run(position) as i64, "{context}: start {index}@{position}");
            assert_eq!(view(4, position), deco.end_run(position) as i64, "{context}: end {index}@{position}");
        }
        let indicator = deco.indicator() as isize;
        for position in [-1, 0, length / 2, length] {
            assert_eq!(call(8, indicator, position), i64::from(port.value_at(deco.indicator(), position)), "{context}: list value");
            assert_eq!(call(9, indicator, position), port.start(deco.indicator(), position) as i64, "{context}: list start");
            assert_eq!(call(10, indicator, position), port.end(deco.indicator(), position) as i64, "{context}: list end");
        }
    }
    for position in -1..=length + 1 {
        assert_eq!(call(7, position, 0), i64::from(port.all_on_for(position)), "{context}: all on for {position}");
    }
}

fn decorations_run(seed: u64) -> usize {
    let mut rng = Rng::new(seed);
    let large = (seed % 2) as c_int;
    let native = Native::new(unsafe { notex_sci_ref_decorations_new(large) }, notex_sci_ref_decorations_free);
    let call = |op, a: isize, b: isize| unsafe { notex_sci_ref_decorations(native.object, op, a as i64, b as i64) };
    let mut port = DecorationList::new();
    let mut length = rng.range(0, 30);
    call(4, 0, length);
    port.insert_space(0, length);
    for step in 0..STEPS {
        let context = format!("decorations seed {seed} step {step}");
        match rng.below(16) {
            0 | 1 => {
                let indicator = rng.range(0, 36) as i32;
                call(0, indicator as isize, 0);
                port.set_current_indicator(indicator);
            }
            2 => {
                let value = rng.pick(&[0, 1, 2, 3, -5, 100]);
                call(2, value as isize, 0);
                port.set_current_value(value);
            }
            3 if length < 120 => {
                let position = rng.range(0, length);
                let count = rng.range(1, 6);
                call(4, position, count);
                port.insert_space(position, count);
                length += count;
            }
            4 => {
                let position = rng.range(0, length);
                let count = rng.range(0, (length - position).min(8));
                call(5, position, count);
                port.delete_range(position, count);
                length -= count;
            }
            5 if rng.chance(15) => {
                call(6, 0, 0);
                port.delete_lexer_decorations();
            }
            6 if rng.chance(20) => {
                let notified = rng.chance(50);
                call(12, isize::from(notified), 0);
                port.set_click_notified(notified);
            }
            _ => {
                let position = rng.range(0, length);
                let fill = rng.range(-1, length - position + 2);
                let value = if rng.chance(30) { 0 } else { rng.pick(&[port.current_value(), 1, 2, 3]) };
                let (mut changed_position, mut changed_length) = (0i64, 0i64);
                let changed = unsafe {
                    notex_sci_ref_decorations_fill(
                        native.object,
                        position as i64,
                        value,
                        fill as i64,
                        &mut changed_position,
                        &mut changed_length,
                    )
                };
                let result = port.fill_range(position, value, fill);
                assert_eq!(
                    (changed != 0, changed_position, changed_length),
                    (result.changed, result.position as i64, result.fill_length as i64),
                    "{context}: fill {position}+{fill}={value}"
                );
            }
        }
        compare_decorations(&native, &port, length, &context);
    }
    STEPS
}

fn decoration_run(seed: u64) -> usize {
    let mut rng = Rng::new(seed);
    let indicator = rng.range(0, 35) as i32;
    let native = Native::new(unsafe { notex_sci_ref_decoration_new((seed % 2) as c_int, indicator) }, notex_sci_ref_decoration_free);
    let call = |op, a: isize, b: isize| unsafe { notex_sci_ref_decoration(native.object, op, a as i64, b as i64) };
    let mut port = Decoration::new(indicator);
    let mut length = 0;
    for step in 0..STEPS / 5 {
        let context = format!("decoration seed {seed} step {step}");
        if length < 60 && rng.chance(25) {
            let position = rng.range(0, length);
            let count = rng.range(1, 5);
            call(8, position, count);
            port.insert_space(position, count);
            length += count;
        } else {
            let position = rng.range(-1, length);
            let value = rng.range(0, 3) as i32;
            call(7, position, value as isize);
            port.set_value_at(position, value);
        }
        assert_eq!(call(0, 0, 0), i64::from(port.indicator()), "{context}: indicator");
        assert_eq!(call(1, 0, 0), port.length() as i64, "{context}: length");
        assert_eq!(call(5, 0, 0), port.runs() as i64, "{context}: runs");
        assert_eq!(call(6, 0, 0) != 0, port.is_empty(), "{context}: empty");
        for position in -1..=length + 1 {
            assert_eq!(call(2, position, 0), i64::from(port.value_at(position)), "{context}: value {position}");
            assert_eq!(call(3, position, 0), port.start_run(position) as i64, "{context}: start {position}");
            assert_eq!(call(4, position, 0), port.end_run(position) as i64, "{context}: end {position}");
        }
    }
    STEPS / 5
}

fn compare_contraction(native: &Native, port: &ContractionState, lines: isize, materialized: bool, context: &str) {
    let call = |op, a: isize, b: isize| unsafe { notex_sci_ref_contraction(native.object, op, a as i64, b as i64, 0) };
    assert_eq!(call(1, 0, 0), lines as i64, "{context}: native lines in doc");
    assert_eq!(port.lines_in_doc(), lines, "{context}: lines in doc");
    let displayed = call(2, 0, 0);
    assert_eq!(displayed, port.lines_displayed() as i64, "{context}: lines displayed");
    assert_eq!(call(11, 0, 0) != 0, port.hidden_lines(), "{context}: hidden lines");
    for line in -1..=lines {
        assert_eq!(call(9, line, 0) != 0, port.visible(line), "{context}: visible {line}");
        assert_eq!(call(12, line, 0) != 0, port.expanded(line), "{context}: expanded {line}");
        assert_eq!(call(16, line, 0), i64::from(port.height(line)), "{context}: height {line}");
        assert_eq!(call(15, line, 0), port.contracted_next(line) as i64, "{context}: contracted next {line}");
        assert_eq!(call(3, line, 0), port.display_from_doc(line) as i64, "{context}: display from {line}");
        assert_eq!(call(5, line, 0), port.display_last_from_doc(line) as i64, "{context}: display last {line}");
        for sub in [0, 1, 5] {
            assert_eq!(call(4, line, sub), port.display_from_doc_sub(line, sub) as i64, "{context}: display sub {line}/{sub}");
        }
    }
    assert_eq!(call(3, lines + 3, 0), port.display_from_doc(lines + 3) as i64, "{context}: display beyond");
    for display in -2..=displayed as isize + 2 {
        assert_eq!(call(6, display, 0), port.doc_from_display(display) as i64, "{context}: doc from display {display}");
    }
    for line in 0..=lines {
        if materialized {
            let text = unsafe { notex_sci_ref_contraction_fold_text(native.object, line as i64) };
            let text = (!text.is_null()).then(|| unsafe { std::ffi::CStr::from_ptr(text) }.to_bytes());
            assert_eq!(text, port.fold_display_text(line), "{context}: fold text {line}");
        } else {
            assert_eq!(port.fold_display_text(line), None, "{context}: fold text {line} before data");
        }
    }
}

fn contraction_run(seed: u64) -> usize {
    let mut rng = Rng::new(seed);
    let large = (seed % 2) as c_int;
    let native = Native::new(unsafe { notex_sci_ref_contraction_new(large) }, notex_sci_ref_contraction_free);
    let call = |op, a: isize, b: isize, c: isize| unsafe { notex_sci_ref_contraction(native.object, op, a as i64, b as i64, c as i64) };
    let mut port = ContractionState::new();
    let mut lines = 1;
    let mut materialized = false;
    let initial = rng.range(0, 20);
    call(7, 0, initial, 0);
    port.insert_lines(0, initial);
    lines += initial;
    for step in 0..STEPS {
        let context = format!("contraction seed {seed} step {step}");
        match rng.below(18) {
            0 if rng.chance(10) => {
                if rng.chance(50) {
                    call(0, 0, 0, 0);
                    port.clear();
                    lines = 1;
                } else {
                    call(18, 0, 0, 0);
                    port.show_all();
                }
                materialized = false;
            }
            1 | 2 if lines < 40 => {
                let line = rng.range(0, lines);
                let count = rng.range(1, 4);
                call(7, line, count, 0);
                port.insert_lines(line, count);
                lines += count;
            }
            3 | 4 if lines > 1 => {
                let line = rng.range(0, lines - 1);
                let count = rng.range(1, (lines - line).min(4).min(lines - 1));
                call(8, line, count, 0);
                port.delete_lines(line, count);
                lines -= count;
            }
            5..=7 => {
                let start = rng.range(-1, lines);
                let end = rng.range(start - 1, lines);
                let visible = rng.chance(45);
                let expected = call(10, start, end, isize::from(visible));
                assert_eq!(expected != 0, port.set_visible(start, end, visible), "{context}: set visible {start}..{end}");
                materialized |= !visible;
            }
            8 | 9 => {
                let line = rng.range(-1, lines);
                let expanded = rng.chance(50);
                let expected = call(13, line, isize::from(expanded), 0);
                assert_eq!(expected != 0, port.set_expanded(line, expanded), "{context}: set expanded {line}");
                materialized |= !expanded;
            }
            10 => {
                assert_eq!(call(14, 0, 0, 0) != 0, port.expand_all(), "{context}: expand all");
            }
            11 | 12 => {
                let line = rng.range(0, lines);
                let height = rng.range(1, 4) as i32;
                let expected = call(17, line, height as isize, 0);
                assert_eq!(expected != 0, port.set_height(line, height), "{context}: set height {line}");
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
                let c_string = c_text(&text);
                let expected = unsafe { notex_sci_ref_contraction_set_fold_text(native.object, line as i64, c_pointer(&c_string)) };
                assert_eq!(expected != 0, port.set_fold_display_text(line, text.as_deref()), "{context}: set fold text {line}");
                materialized = true;
            }
            _ => {}
        }
        compare_contraction(&native, &port, lines, materialized, &context);
    }
    STEPS
}

fn char_classify_run(seed: u64) -> usize {
    let mut rng = Rng::new(seed);
    let native = Native::new(unsafe { notex_sci_ref_char_classify_new() }, notex_sci_ref_char_classify_free);
    let mut port = CharClassify::new();
    let steps = STEPS / 10;
    for step in 0..steps {
        let context = format!("char classify seed {seed} step {step}");
        if rng.chance(15) {
            let include = rng.chance(50);
            unsafe { notex_sci_ref_char_classify_set_default(native.object, c_int::from(include)) };
            port.set_default_char_classes(include);
        } else {
            let value = rng.range(0, 3) as i32;
            let length = rng.below(20) as usize;
            let mut chars: Vec<u8> = (0..length).map(|_| rng.next() as u8).collect();
            chars.push(0);
            unsafe { notex_sci_ref_char_classify_set(native.object, chars.as_ptr(), value) };
            port.set_char_classes(&chars, CharacterClass::from_value(value).unwrap());
        }
        for ch in 0..=255u8 {
            let class = unsafe { notex_sci_ref_char_classify_class(native.object, c_int::from(ch)) };
            assert_eq!(class, port.class(ch) as c_int, "{context}: class of {ch}");
            let word = unsafe { notex_sci_ref_char_classify_is_word(native.object, c_int::from(ch)) };
            assert_eq!(word != 0, port.is_word(ch), "{context}: word {ch}");
        }
        for value in 0..4 {
            let class = CharacterClass::from_value(value).unwrap();
            let mut buffer = [0u8; 256];
            let count = unsafe { notex_sci_ref_char_classify_chars(native.object, value, buffer.as_mut_ptr()) };
            let counted = unsafe { notex_sci_ref_char_classify_chars(native.object, value, std::ptr::null_mut()) };
            assert_eq!(count, counted, "{context}: count without buffer");
            assert_eq!(count as usize, port.count_of_class(class), "{context}: count of {value}");
            assert_eq!(&buffer[..count as usize], port.chars_of_class(class), "{context}: chars of {value}");
        }
    }
    steps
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

fn case_folder_run(seed: u64) -> usize {
    let mut rng = Rng::new(seed);
    let unicode = seed % 2 == 1;
    let native = Native::new(unsafe { notex_sci_ref_case_folder_new(c_int::from(unicode)) }, notex_sci_ref_case_folder_free);
    let mut table = CaseFolderTable::new();
    let mut folder = CaseFolderUnicode::new();
    let steps = STEPS / 5;
    for step in 0..steps {
        let context = format!("case folder seed {seed} step {step}");
        if rng.chance(10) {
            let (ch, translation) = (rng.next() as u8, rng.next() as u8);
            unsafe { notex_sci_ref_case_folder_set_translation(native.object, c_int::from(ch), c_int::from(translation)) };
            table.set_translation(ch, translation);
            folder.set_translation(ch, translation);
        } else if rng.chance(3) {
            unsafe { notex_sci_ref_case_folder_standard_ascii(native.object) };
            table.standard_ascii();
            folder.standard_ascii();
        }
        let mixed = random_mixed(&mut rng);
        let port: &dyn CaseFolder = if unicode { &folder } else { &table };
        for size in [mixed.len() * 3 + 4, mixed.len(), mixed.len() / 2 + 1, 1] {
            let size = size.max(1);
            let mut expected = vec![0xAAu8; size];
            let mut actual = vec![0xAAu8; size];
            let length = unsafe {
                notex_sci_ref_case_folder_fold(native.object, expected.as_mut_ptr(), size, mixed.as_ptr(), mixed.len())
            };
            assert_eq!(length, port.fold(&mut actual, &mixed), "{context}: folded length of {mixed:?} in {size}");
            assert_eq!(expected, actual, "{context}: folded bytes of {mixed:?} in {size}");
        }
    }
    steps
}

#[test]
fn sci_line_markers_match_original() {
    let steps: usize = (0..SEEDS).map(markers_run).sum();
    assert_eq!(steps, SEEDS as usize * STEPS);
}

#[test]
fn sci_line_levels_match_original() {
    let steps: usize = (0..SEEDS).map(levels_run).sum();
    assert_eq!(steps, SEEDS as usize * STEPS);
}

#[test]
fn sci_line_states_match_original() {
    let steps: usize = (0..SEEDS).map(states_run).sum();
    assert_eq!(steps, SEEDS as usize * STEPS);
}

#[test]
fn sci_line_annotations_match_original() {
    let steps: usize = (0..SEEDS).map(annotations_run).sum();
    assert_eq!(steps, SEEDS as usize * STEPS);
}

#[test]
fn sci_line_tabstops_match_original() {
    let steps: usize = (0..SEEDS).map(tabstops_run).sum();
    assert_eq!(steps, SEEDS as usize * STEPS);
}

#[test]
fn sci_decorations_match_original() {
    let steps: usize = (0..SEEDS).map(decorations_run).sum::<usize>() + (0..SEEDS).map(decoration_run).sum::<usize>();
    assert_eq!(steps, SEEDS as usize * (STEPS + STEPS / 5));
}

#[test]
fn sci_contraction_state_matches_original() {
    let steps: usize = (0..SEEDS).map(contraction_run).sum();
    assert_eq!(steps, SEEDS as usize * STEPS);
}

#[test]
fn sci_char_classify_matches_original() {
    let steps: usize = (0..SEEDS).map(char_classify_run).sum();
    assert_eq!(steps, SEEDS as usize * (STEPS / 10));
}

#[test]
fn sci_case_folders_match_original() {
    let steps: usize = (0..SEEDS).map(case_folder_run).sum();
    assert_eq!(steps, SEEDS as usize * (STEPS / 5));
}

#[test]
fn sci_dbcs_matches_original() {
    let pages = [0, 1252, 931, 932, 933, 935, 936, 937, 948, 949, 950, 951, 1360, 1361, 1362, 65001, i32::MIN, i32::MAX];
    for page in pages {
        assert_eq!(unsafe { notex_sci_ref_dbcs(3, page, 0) } != 0, dbcs::is_dbcs_code_page(page), "code page {page}");
        for byte in 0..=255u8 {
            let ch = c_int::from(byte);
            assert_eq!(unsafe { notex_sci_ref_dbcs(0, page, ch) } != 0, dbcs::dbcs_is_lead_byte(page, byte), "lead {page}/{byte}");
            assert_eq!(unsafe { notex_sci_ref_dbcs(1, page, ch) } != 0, dbcs::dbcs_is_trail_byte(page, byte), "trail {page}/{byte}");
        }
        for ch in -256..512 {
            assert_eq!(unsafe { notex_sci_ref_dbcs(2, page, ch) } != 0, dbcs::is_dbcs_valid_single_byte(page, ch), "single {page}/{ch}");
        }
    }
    for lead in 0..=255u8 {
        for trail in 0..=255u8 {
            let expected = unsafe { notex_sci_ref_dbcs(4, c_int::from(lead), c_int::from(trail)) };
            assert_eq!(expected, c_int::from(dbcs::dbcs_index(lead, trail)), "index {lead}/{trail}");
        }
    }

    // Code page numbers no encoding uses, so other tests sharing the registries are unaffected.
    for page in [-7771, -7772] {
        assert_eq!(unsafe { notex_sci_ref_dbcs_fold_map_entry(page, 0) }, -1);
        assert!(dbcs::dbcs_get_fold_map(page).is_none());
    }
    let fill = |seed: u8| {
        move |map: &mut dbcs::FoldMap| {
            for (index, pair) in map.iter_mut().enumerate() {
                pair.chars = [index as u8, seed];
            }
        }
    };
    for (page, seed) in [(-7771, 5), (-7772, 9), (-7771, 11)] {
        unsafe { notex_sci_ref_dbcs_create_fold_map(page, c_int::from(seed)) };
        dbcs::dbcs_create_fold_map(page, fill(seed));
        for check in [-7771, -7772] {
            for index in [0, 1, 0x140, 0x7FFF] {
                let expected = unsafe { notex_sci_ref_dbcs_fold_map_entry(check, index) };
                let actual = dbcs::dbcs_get_fold_map(check)
                    .map_or(-1, |map| c_int::from(map[index as usize].chars[0]) | (c_int::from(map[index as usize].chars[1]) << 8));
                assert_eq!(expected, actual, "fold map {check} entry {index} after creating {page}");
            }
        }
    }
}

#[test]
fn sci_per_line_trait_drives_every_kind() {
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
