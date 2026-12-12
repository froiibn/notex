//! Differential tests of the Rust port of Scintilla's completion list and call tip
//! (`src/sci`: auto_complete, call_tip, platform_window) against the originals compiled
//! unchanged (`tests/native_sci_popup_oracle.cxx`). Seeded random scripts of integers,
//! reals and text drive both sides. Each side has the same fake list box and window and
//! the recording surface of `sci_view_oracle_reference.rs`, and returns a log of doubles:
//! every call with its arguments, every result, and the state after every operation. The
//! logs must agree bit for bit.
//!
//! Not compared here, because the original leaves it undefined or unspecified: sorting
//! with a NUL separator, a list box holding more items than the last list, the order of
//! equal words in sorted lists of more than 16 items (checked by words alone in
//! `sorting_many_equal_words_matches_original`), and pixel counts that overflow an `int`.
//!
//! Scintilla is Copyright 1998-2024 by Neil Hodgson <neilh@scintilla.org>; its
//! License.txt describes the conditions under which it may be distributed.

use std::collections::HashSet;
use std::ptr;
use std::rc::{Rc, Weak};

use super::*;
use crate::sci::auto_complete::AutoComplete;
use crate::sci::call_tip::CallTip;
use crate::sci::platform_window::{Cursor, IListBoxDelegate, ListBox, ListOptions, Window};
use crate::sci::scintilla_types::{AutoCompleteOption, CaseInsensitiveBehaviour, Ordering};
use crate::sci::xpm::Xpm;

unsafe extern "C" {
    fn notex_popup_oracle_run(kind: i32, ints: *const i64, n_ints: usize, reals: *const f64, n_reals: usize, text: *const u8, n_text: usize, length: *mut usize) -> *const f64;
}

fn window_id(id: i64) -> WindowId {
    ptr::without_provenance_mut(id as usize)
}

fn lwindow(window: &dyn Window) {
    li(window.get_id().addr() as i64);
}

fn loptional(colour: Option<ColourRGBA>) {
    lb(colour.is_some());
    if let Some(colour) = colour {
        lcolour(colour);
    }
}

/// A window and list box in memory that log every call.
struct RecordingList {
    wid: Cell<WindowId>,
    /// The last handle given to a window of this run.
    last_window: Cell<i64>,
    client_position: Cell<PRectangle>,
    /// The number of items the list box accepts.
    limit: Cell<usize>,
    items: RefCell<Vec<Vec<u8>>>,
    selection: Cell<i32>,
}

impl RecordingList {
    fn new() -> Rc<Self> {
        Rc::new(Self {
            wid: Cell::new(ptr::null_mut()),
            last_window: Cell::new(0),
            client_position: Cell::new(PRectangle::default()),
            limit: Cell::new(usize::MAX),
            items: RefCell::default(),
            selection: Cell::new(-1),
        })
    }
    fn next_window(&self) -> WindowId {
        self.last_window.set(self.last_window.get() + 1);
        window_id(self.last_window.get())
    }
}

impl Window for RecordingList {
    fn get_id(&self) -> WindowId {
        self.wid.get()
    }
    fn assign(&self, wid: WindowId) {
        self.wid.set(wid);
    }
    fn destroy(&self) {
        l(300.0);
        lwindow(self);
        self.wid.set(ptr::null_mut());
    }
    fn get_client_position(&self) -> PRectangle {
        l(301.0);
        lwindow(self);
        self.client_position.get()
    }
    fn set_position_relative(&self, _rc: PRectangle, _relative_to: &dyn Window) {
        unreachable!("the owner of the popup places it");
    }
    fn show(&self, show: bool) {
        l(302.0);
        lwindow(self);
        lb(show);
    }
    fn invalidate_all(&self) {
        l(303.0);
        lwindow(self);
    }
    fn get_position(&self) -> PRectangle {
        unreachable!("a popup is not asked where it is");
    }
    fn set_position(&self, _rc: PRectangle) {
        unreachable!("the owner of the popup places it");
    }
    fn invalidate_rectangle(&self, _rc: PRectangle) {
        unreachable!("a popup is drawn as a whole");
    }
    fn set_cursor(&self, _curs: Cursor) {
        unreachable!("the owner of the popup sets the cursor");
    }
    fn get_monitor_rect(&self, _pt: Point) -> PRectangle {
        unreachable!("the owner of the popup places it");
    }
}

impl ListBox for RecordingList {
    fn set_font(&self, _font: Option<&dyn Font>) {
        l(200.0);
    }
    fn create(&self, parent: &dyn Window, ctrl_id: i32, location: Point, line_height: i32, unicode_mode: bool, technology: Technology) {
        l(201.0);
        lwindow(parent);
        li(i64::from(ctrl_id));
        l(location.x);
        l(location.y);
        li(i64::from(line_height));
        lb(unicode_mode);
        li(i64::from(technology.0));
        self.wid.set(self.next_window());
    }
    fn set_average_char_width(&self, _width: i32) {
        l(202.0);
    }
    fn set_visible_rows(&self, _rows: i32) {
        l(203.0);
    }
    fn get_visible_rows(&self) -> i32 {
        l(204.0);
        9
    }
    fn get_desired_rect(&self) -> PRectangle {
        l(205.0);
        PRectangle::default()
    }
    fn caret_from_edge(&self) -> i32 {
        l(206.0);
        0
    }
    fn clear(&self) {
        l(207.0);
        self.items.borrow_mut().clear();
        self.selection.set(-1);
    }
    fn length(&self) -> i32 {
        l(208.0);
        self.items.borrow().len() as i32
    }
    fn select(&self, n: i32) {
        l(209.0);
        li(i64::from(n));
        self.selection.set(n);
    }
    fn get_selection(&self) -> i32 {
        l(210.0);
        self.selection.get()
    }
    fn get_value(&self, n: i32) -> Vec<u8> {
        l(211.0);
        li(i64::from(n));
        usize::try_from(n).ok().and_then(|n| self.items.borrow().get(n).cloned()).unwrap_or_default()
    }
    fn register_image(&self, _image_type: i32, _image: &Xpm) {
        l(212.0);
    }
    fn register_rgba_image(&self, _image_type: i32, _width: i32, _height: i32, _pixels_image: &[u8]) {
        l(213.0);
    }
    fn clear_registered_images(&self) {
        l(214.0);
    }
    fn set_delegate(&self, _delegate: Option<Weak<dyn IListBoxDelegate>>) {
        l(215.0);
    }
    fn set_list(&self, list: &[u8], separator: u8, typesep: u8) {
        l(216.0);
        ltext(list);
        li(i64::from(separator));
        li(i64::from(typesep));
        // As in ListBoxX::SetList, the text ends at the last type separator.
        *self.items.borrow_mut() = list
            .split(|&ch| ch == separator)
            .map(|item| item[..item.iter().rposition(|&ch| ch == typesep).unwrap_or(item.len())].to_vec())
            .take(self.limit.get())
            .collect();
        self.selection.set(-1);
    }
    fn set_options(&self, options: ListOptions) {
        l(217.0);
        loptional(options.fore);
        loptional(options.back);
        loptional(options.fore_selected);
        loptional(options.back_selected);
        li(i64::from(options.options.0));
        l(f64::from(options.image_scale));
    }
}

fn run_oracle(kind: i32, s: &Script) -> Vec<f64> {
    let mut length = 0;
    let data = unsafe { notex_popup_oracle_run(kind, s.ints.as_ptr(), s.ints.len(), s.reals.as_ptr(), s.reals.len(), s.text.as_ptr(), s.text.len(), &mut length) };
    if length == 0 { Vec::new() } else { unsafe { std::slice::from_raw_parts(data, length) }.to_vec() }
}

fn run_port(kind: i32, s: &Script) -> Vec<f64> {
    LOG.with(|log| log.borrow_mut().clear());
    let mut r = Reader::new(s);
    match kind {
        1 => run_auto_complete(&mut r),
        2 => run_call_tip(&mut r),
        _ => run_sort(&mut r),
    }
    LOG.with(|log| log.take())
}

/// Runs a script on both sides and compares; returns the log.
fn compare_popup(kind: i32, s: &Script, what: &str) -> Vec<f64> {
    let expected = run_oracle(kind, s);
    let actual = run_port(kind, s);
    if let Some(index) = (0..expected.len().max(actual.len())).find(|&i| expected.get(i).map(|v| v.to_bits()) != actual.get(i).map(|v| v.to_bits())) {
        let around = |log: &[f64]| log[index.saturating_sub(16).min(log.len())..(index + 12).min(log.len())].to_vec();
        panic!("{what}: logs differ at {index} (lengths {} and {})\n original: {:?}\n port:     {:?}", expected.len(), actual.len(), around(&expected), around(&actual));
    }
    expected
}

/// Code pages: UTF-8, Shift-JIS and a single byte one.
const ENCODINGS: [i64; 3] = [65001, 932, 0];

/// Parts of words in UTF-8, Shift-JIS and Windows-1252. Trail bytes of the Shift-JIS
/// characters include letters, `\`, `|` and `@`.
fn word_parts(encoding: i64) -> &'static [&'static [u8]] {
    const UTF_8: &[&[u8]] = &["é".as_bytes(), "É".as_bytes(), "한".as_bytes(), "글".as_bytes(), "日本".as_bytes(), "😀".as_bytes(), "ß".as_bytes()];
    const SHIFT_JIS: &[&[u8]] = &[b"\x83\x5c", b"\x83\x41", b"\x83\x61", b"\x81\x7c", b"\x81\x40", b"\x93\xfa", b"\xb1"];
    const LATIN: &[&[u8]] = &[b"\xe9", b"\xc9", b"\xff", b"\x80", b"\xdf", b"\xa0", b"\x7f"];
    match encoding {
        65001 => UTF_8,
        932 => SHIFT_JIS,
        _ => LATIN,
    }
}

fn word(rng: &mut Rng, encoding: i64) -> Vec<u8> {
    const ASCII: [&[u8]; 16] = [b"a", b"A", b"b", b"B", b"ab", b"foo", b"Foo", b"FOO", b"bar", b"Bar", b"_", b"9", b"z", b"Z", b"[", b"get"];
    let mut word = Vec::new();
    for _ in 0..rng.range(0, 4) {
        let other = word_parts(encoding);
        word.extend_from_slice(if rng.chance(30) { other[rng.below(other.len())] } else { ASCII[rng.below(ASCII.len())] });
    }
    word
}

fn swap_case(word: &mut [u8], rng: &mut Rng) {
    for ch in word {
        if rng.chance(40) && ch.is_ascii_alphabetic() {
            *ch ^= 0x20;
        }
    }
}

// ---------------------------------------------------------------- 1: completion list

fn log_auto_complete(ac: &AutoComplete, list: &RecordingList) {
    lb(ac.active());
    li(i64::from(ac.get_separator()));
    li(i64::from(ac.get_typesep()));
    li(ac.sort_matrix.borrow().len() as i64);
    for &index in &*ac.sort_matrix.borrow() {
        li(i64::from(index));
    }
    lb(ac.ignore_case.get());
    lb(ac.choose_single.get());
    li(i64::from(ac.options.get().0));
    l(f64::from(ac.image_scale.get()));
    li(ac.pos_start.get() as i64);
    li(ac.start_len.get() as i64);
    lb(ac.cancel_at_start_pos.get());
    lb(ac.auto_hide.get());
    lb(ac.drop_rest_of_word.get());
    li(i64::from(ac.ignore_case_behaviour.get().0));
    li(i64::from(ac.width_lb_default.get()));
    li(i64::from(ac.height_lb_default.get()));
    li(i64::from(ac.auto_sort.get().0));
    lwindow(list);
    li(list.items.borrow().len() as i64);
    li(i64::from(list.selection.get()));
}

fn run_auto_complete(s: &mut Reader<'_>) {
    let list = RecordingList::new();
    let ac = AutoComplete::new(list.clone());
    log_auto_complete(&ac, &list);
    let ops = s.int();
    for _ in 0..ops {
        match s.int() {
            0 => {
                let parent = RecordingList::new();
                parent.assign(window_id(s.i()));
                let ctrl_id = s.int();
                let position = s.i() as Position;
                let location = Point::new(s.r(), s.r());
                let start_len = s.i() as Position;
                let line_height = s.int();
                let unicode_mode = s.b();
                let technology = Technology(s.int());
                let mut colour = || if s.b() { Some(s.colour()) } else { None };
                let options =
                    ListOptions { fore: colour(), back: colour(), fore_selected: colour(), back_selected: colour(), options: ac.options.get(), image_scale: ac.image_scale.get() };
                ac.start(&*parent, ctrl_id, position, location, start_len, line_height, unicode_mode, technology, options);
            }
            1 => ac.set_list(s.t()),
            2 => ac.select(s.t()),
            3 => ac.move_by(s.int()),
            4 => ac.show(s.b()),
            5 => ac.cancel(),
            6 => ac.set_stop_chars(s.t()),
            7 => ac.set_fill_up_chars(s.t()),
            8 => ac.set_separator(s.i() as u8),
            9 => ac.set_typesep(s.i() as u8),
            10 => ac.auto_sort.set(Ordering(s.int())),
            11 => {
                ac.ignore_case.set(s.b());
                ac.ignore_case_behaviour.set(CaseInsensitiveBehaviour(s.int()));
            }
            12 => {
                ac.choose_single.set(s.b());
                ac.options.set(AutoCompleteOption(s.int()));
                ac.image_scale.set(s.int() as f32 / 100.0);
                ac.cancel_at_start_pos.set(s.b());
                ac.auto_hide.set(s.b());
                ac.drop_rest_of_word.set(s.b());
                ac.width_lb_default.set(s.int());
                ac.height_lb_default.set(s.int());
            }
            13 => {
                li(i64::from(ac.get_selection()));
                ltext(&ac.get_value(s.int()));
            }
            14 => {
                for ch in 0..=255 {
                    lb(ac.is_stop_char(ch));
                    lb(ac.is_fill_up_char(ch));
                }
            }
            15 => list.limit.set(s.i() as usize),
            _ => {}
        }
        log_auto_complete(&ac, &list);
    }
}

/// The word of an item as the sorting compares it, folded.
fn folded_key(item: &[u8], typesep: u8) -> Vec<u8> {
    item.split(|&ch| ch == typesep).next().unwrap_or_default().to_ascii_uppercase()
}

const SEPARATORS: [u8; 7] = [b' ', b'\n', b'|', b'\t', b'a', b'?', 0xb1];
const TYPE_SEPARATORS: [u8; 6] = [b'?', b'#', b'@', 0, b' ', 0xe9];

/// A list for the settings in force, and some words to look for in it.
fn random_list(rng: &mut Rng, encoding: i64, separator: u8, typesep: u8, presorted: bool) -> (Vec<u8>, Vec<Vec<u8>>) {
    let count = match rng.below(10) {
        0 => 0,
        1 => 1,
        2..=6 => rng.range(2, 16),
        _ => rng.range(17, 80),
    };
    let mut items: Vec<Vec<u8>> = Vec::new();
    for _ in 0..count {
        let mut item = word(rng, encoding);
        if rng.chance(30) {
            item.push(typesep);
            item.extend_from_slice([&b"1"[..], b"12", b"", b"x"][rng.below(4)]);
            if rng.chance(5) {
                item.extend_from_slice(&[typesep, b'3']);
            }
        }
        // A byte of the word may be the separator and make two items, but not NUL.
        item.retain(|&ch| ch != 0);
        items.push(item);
    }
    if presorted && rng.chance(90) {
        if rng.chance(50) {
            items.sort_by_key(|item| folded_key(item, typesep));
        } else {
            items.sort();
        }
    }
    let mut list = items.join(&separator);
    if rng.chance(15) {
        list.push(separator);
    }
    let mut split: Vec<Vec<u8>> = list.split(|&ch| ch == separator).map(<[u8]>::to_vec).collect();
    if !presorted && split.len() > 16 {
        // std::sort leaves the order of equal words to the library.
        let mut seen = HashSet::new();
        split.retain(|item| seen.insert(folded_key(item, typesep)));
        list = split.join(&separator);
    }
    (list, split)
}

#[test]
fn auto_complete_matches_original() {
    let mut steps = 0;
    let mut values = 0;
    let mut lists = [0; 3];
    let mut longest = 0;
    let mut selections = 0;
    for seed in 0..6000u64 {
        let mut rng = Rng::new(seed);
        let mut s = Script::default();
        let encoding = ENCODINGS[rng.below(3)];
        let ops = rng.range(1, 80);
        s.i(ops);
        let (mut separator, mut typesep, mut order) = (b' ', b'?', 0);
        let mut words: Vec<Vec<u8>> = Vec::new();
        for _ in 0..ops {
            let op = match rng.below(100) {
                0..=7 => 0,
                8..=24 => 1,
                25..=54 => 2,
                55..=62 => 3,
                63..=66 => 4,
                67..=68 => 5,
                69..=70 => 6,
                71..=72 => 7,
                73..=74 => 8,
                75..=76 => 9,
                77..=81 => 10,
                82..=86 => 11,
                87..=90 => 12,
                91..=95 => 13,
                96 => 14,
                _ => 15,
            };
            s.i(op);
            match op {
                0 => {
                    s.i(rng.range(0, 500)).i(rng.range(0, 99)).i(rng.range(0, 100_000)).r(rng.fine(-50.0, 900.0)).r(rng.real(-50.0, 900.0)).i(rng.range(0, 20));
                    s.i(rng.range(0, 40)).i(i64::from(encoding == 65001)).i(rng.range(0, 4));
                    for _ in 0..4 {
                        let set = rng.chance(50);
                        s.i(i64::from(set));
                        if set {
                            s.i(rng.colour());
                        }
                    }
                }
                1 => {
                    let (list, split) = random_list(&mut rng, encoding, separator, typesep, order == 0);
                    lists[match order {
                        0 => 0,
                        2 => 2,
                        _ => 1,
                    }] += 1;
                    longest = longest.max(split.len());
                    words = split;
                    s.t(&list);
                }
                2 => {
                    let mut text = if words.is_empty() || rng.chance(15) { word(&mut rng, encoding) } else { words[rng.below(words.len())].clone() };
                    let length = text.len();
                    text.truncate(rng.range(0, length as i64 + 3) as usize);
                    if rng.chance(40) {
                        swap_case(&mut text, &mut rng);
                    }
                    selections += 1;
                    s.t(&text);
                }
                3 => {
                    s.i(if rng.chance(5) { rng.range(-100_000, 100_000) } else { rng.range(-12, 12) });
                }
                4 => {
                    s.i(rng.range(0, 1));
                }
                6 | 7 => {
                    let characters: Vec<u8> = (0..rng.range(0, 12)).map(|_| rng.range(1, 255) as u8).collect();
                    s.t(&characters);
                }
                8 => {
                    separator = SEPARATORS[rng.below(SEPARATORS.len())];
                    s.i(i64::from(separator));
                }
                9 => {
                    typesep = TYPE_SEPARATORS[rng.below(TYPE_SEPARATORS.len())];
                    s.i(i64::from(typesep));
                }
                10 => {
                    // Applications can set any number; those the original does not name sort.
                    order = [0, 1, 2, 2, 1, 3, -1][rng.below(7)];
                    s.i(order);
                }
                11 => {
                    s.i(rng.range(0, 1)).i([0, 0, 1, 2][rng.below(4)]);
                }
                12 => {
                    s.i(rng.range(0, 1)).i(rng.range(0, 3)).i(rng.range(0, 400)).i(rng.range(0, 1)).i(rng.range(0, 1)).i(rng.range(0, 1)).i(rng.range(0, 999)).i(rng.range(0, 999));
                }
                13 => {
                    s.i(rng.range(-2, 20));
                }
                15 => {
                    // Fewer items than the list has, which the search has to respect.
                    s.i(if rng.chance(30) { rng.range(0, 20) } else { i64::MAX });
                }
                _ => {}
            }
            steps += 1;
        }
        values += compare_popup(1, &s, &format!("completion list seed {seed} encoding {encoding}")).len();
    }
    assert!(lists.iter().all(|&count| count > 1000) && longest > 32);
    eprintln!("completion list: {steps} operations, {selections} searches, lists presorted/sorted/custom {lists:?}, {values} logged values");
}

// ---------------------------------------------------------------- 2: call tip

fn log_call_tip(ct: &CallTip) {
    l(ct.highlight.start as f64);
    l(ct.highlight.end as f64);
    ltext(&ct.val);
    lrect(ct.rect_up);
    lrect(ct.rect_down);
    li(i64::from(ct.line_height));
    li(i64::from(ct.offset_main));
    li(i64::from(ct.tab_size));
    lb(ct.above);
    lb(ct.use_style_call_tip());
    lwindow(&*ct.w_call_tip);
    lb(ct.in_call_tip_mode);
    li(ct.pos_start_call_tip as i64);
    for colour in [ct.colour_bg, ct.colour_un_sel, ct.colour_sel, ct.colour_shade, ct.colour_light] {
        lcolour(colour);
    }
    for value in [ct.code_page, ct.click_place, ct.inset_x, ct.width_arrow, ct.border_height, ct.vertical_offset] {
        li(i64::from(value));
    }
}

fn run_call_tip(s: &mut Reader<'_>) {
    let window = RecordingList::new();
    let mut ct = CallTip::new(window.clone());
    log_call_tip(&ct);
    let mut surface = RecordingSurface;
    let ops = s.int();
    for _ in 0..ops {
        match s.int() {
            0 => {
                let pos = s.i() as Position;
                let pt = Point::new(s.r(), s.r());
                let text_height = s.int();
                let defn = s.t();
                let code_page = s.int();
                let font = if s.b() { Some(font_from_script(s)) } else { None };
                lrect(ct.call_tip_start(pos, pt, text_height, defn, code_page, &mut surface, font));
            }
            1 => ct.paint_ct(&mut surface),
            2 => {
                let base = s.int();
                let right = s.b();
                let bottom = s.b();
                let mut pt = Point::new(s.r(), s.r());
                if base != 0 {
                    let rc = if base == 1 { ct.rect_up } else { ct.rect_down };
                    pt = pt + Point::new(if right { rc.right } else { rc.left }, if bottom { rc.bottom } else { rc.top });
                }
                ct.mouse_click(pt);
            }
            3 => {
                if let Some(window) = ct.call_tip_cancel() {
                    window.destroy();
                }
            }
            4 => {
                let start = s.i() as usize;
                ct.set_highlight(start, s.i() as usize);
            }
            5 => ct.set_tab_size(s.int()),
            6 => ct.set_position(s.b()),
            7 => {
                let fore = s.colour();
                ct.set_fore_back(fore, s.colour());
            }
            8 => {
                ct.colour_sel = s.colour();
                ct.colour_shade = s.colour();
                ct.colour_light = s.colour();
            }
            9 => {
                ct.inset_x = s.int();
                ct.width_arrow = s.int();
                ct.border_height = s.int();
                ct.vertical_offset = s.int();
            }
            10 => ct.w_call_tip.assign(window.next_window()),
            11 => window.client_position.set(s.rect()),
            _ => {}
        }
        log_call_tip(&ct);
    }
}

#[test]
fn call_tip_matches_original() {
    let mut steps = 0;
    let mut values = 0;
    let mut paints = 0;
    let mut clicks = [0; 3];
    for seed in 0..6000u64 {
        let mut rng = Rng::new(seed);
        let mut s = Script::default();
        let encoding = ENCODINGS[rng.below(3)];
        let ops = rng.range(1, 60);
        s.i(ops);
        let mut length = 0;
        for index in 0..ops {
            let op = match rng.below(100) {
                _ if index == 0 && rng.chance(90) => 0,
                0..=19 => 0,
                20..=44 => 1,
                45..=59 => 2,
                60..=62 => 3,
                63..=74 => 4,
                75..=78 => 5,
                79..=82 => 6,
                83..=86 => 7,
                87..=89 => 8,
                90..=92 => 9,
                93..=95 => 10,
                _ => 11,
            };
            s.i(op);
            match op {
                0 => {
                    let mut text = Vec::new();
                    for _ in 0..rng.range(0, 12) {
                        match rng.below(12) {
                            0 => text.push(b'\n'),
                            1 => text.push(1),
                            2 => text.push(2),
                            3 => text.push(b'\t'),
                            4 => text.extend_from_slice(b", "),
                            _ => text.extend(word(&mut rng, encoding)),
                        }
                    }
                    length = text.len();
                    s.i(rng.range(0, 100_000)).r(rng.fine(-50.0, 900.0)).r(rng.real(-50.0, 900.0)).i(rng.range(0, 40)).t(&text).i(encoding);
                    let font = rng.chance(90);
                    s.i(i64::from(font));
                    if font {
                        let face: &[u8] = [&b"Mono"[..], b"Verdana", b"Segoe UI"][rng.below(3)];
                        let size = match rng.below(10) {
                            0 => 0.0,
                            1 => rng.real(0.0, 3.0),
                            2 => rng.fine(1.0, 60.0),
                            _ => rng.real(5.0, 20.0),
                        };
                        s.t(face).r(size).i([400, 700, 300][rng.below(3)]).i(rng.range(0, 1)).t(b"en-us").i(rng.range(1, 9));
                    }
                }
                1 => paints += 1,
                2 => {
                    let base = rng.below(3);
                    clicks[base] += 1;
                    s.i(base as i64).i(rng.range(0, 1)).i(rng.range(0, 1));
                    let spread = if base == 0 { 60.0 } else { 2.0 };
                    s.r(rng.real(-spread, spread)).r(rng.real(-spread, spread));
                }
                4 => {
                    let mut place = || match rng.below(20) {
                        0 => -1,
                        1 => i64::MAX,
                        _ => rng.range(0, length as i64 + 3),
                    };
                    s.i(place()).i(place());
                }
                5 => {
                    s.i([0, -3, 1, 8, 25, 40, 100][rng.below(7)]);
                }
                6 => {
                    s.i(rng.range(0, 1));
                }
                7 => {
                    s.i(rng.colour()).i(rng.colour());
                }
                8 => {
                    s.i(rng.colour()).i(rng.colour()).i(rng.colour());
                }
                9 => {
                    s.i(rng.range(-5, 20)).i(rng.range(-2, 30)).i(rng.range(0, 6)).i(rng.range(-3, 6));
                }
                11 => {
                    let (left, top) = (rng.real(-20.0, 20.0), rng.real(-20.0, 20.0));
                    s.r(left).r(top).r(left + rng.real(0.0, 500.0)).r(top + rng.real(0.0, 200.0));
                }
                _ => {}
            }
            steps += 1;
        }
        values += compare_popup(2, &s, &format!("call tip seed {seed} encoding {encoding}")).len();
    }
    eprintln!("call tip: {steps} operations, {paints} paints, clicks anywhere/up/down {clicks:?}, {values} logged values");
}

// ---------------------------------------------------------------- 3: sorting equal words

fn run_sort(s: &mut Reader<'_>) {
    let ac = AutoComplete::new(RecordingList::new());
    ac.auto_sort.set(Ordering::PerformSort);
    ac.ignore_case.set(s.b());
    ac.set_separator(s.i() as u8);
    ac.set_typesep(s.i() as u8);
    ac.set_list(s.t());
}

/// The list in the first call of a `run_sort` log.
fn logged_list(log: &[f64]) -> Vec<u8> {
    assert_eq!(log[0], 216.0);
    log[2..2 + log[1] as usize].iter().map(|&ch| ch as u8).collect()
}

/// With many equal words the two sides may order those differently. The words have to
/// agree in order, the items as a set, and the port keeps equal words in their order.
#[test]
fn sorting_many_equal_words_matches_original() {
    let mut items_compared = 0;
    let mut different = 0;
    for seed in 0..2000u64 {
        let mut rng = Rng::new(seed);
        let encoding = ENCODINGS[rng.below(3)];
        let ignore_case = rng.chance(60);
        let pool: Vec<Vec<u8>> = (0..rng.range(1, 12)).map(|_| word(&mut rng, encoding)).collect();
        let items: Vec<Vec<u8>> = (0..rng.range(17, 300))
            .map(|index| {
                let mut item = pool[rng.below(pool.len())].clone();
                swap_case(&mut item, &mut rng);
                item.extend_from_slice(format!("?{index}").as_bytes());
                item
            })
            .collect();
        let mut s = Script::default();
        s.i(i64::from(ignore_case)).i(i64::from(b'\n')).i(i64::from(b'?')).t(&items.join(&b'\n'));
        let key = |item: &[u8]| if ignore_case { folded_key(item, b'?') } else { item.split(|&ch| ch == b'?').next().unwrap().to_vec() };
        let split = |log: &[f64]| logged_list(log).split(|&ch| ch == b'\n').map(<[u8]>::to_vec).collect::<Vec<_>>();
        let (mut expected, mut actual) = (split(&run_oracle(3, &s)), split(&run_port(3, &s)));
        assert!(expected.iter().map(|item| key(item)).eq(actual.iter().map(|item| key(item))), "seed {seed}: order of words");
        let mut stable = items.clone();
        let mut rank = HashMap::new();
        for (index, item) in actual.iter().enumerate() {
            rank.entry(key(item)).or_insert(index);
        }
        stable.sort_by_key(|item| rank[&key(item)]);
        assert!(actual == stable, "seed {seed}: equal words keep their order");
        different += usize::from(expected != actual);
        expected.sort();
        actual.sort();
        assert!(expected == actual, "seed {seed}: items");
        items_compared += items.len();
    }
    eprintln!("sorting equal words: {items_compared} items; {different} of 2000 lists in another order than std::sort's");
}
