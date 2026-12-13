//! Whole editor windows painted through GDI: the original window, editor and SurfaceGDI.cxx
//! against the ported ones (`src/sci/win32/surface_gdi.rs`). Random settings, text, styles,
//! markers, indicators, margins and selections, then every pixel of the window, of its call
//! tip and its completion list, and of printed pages.
//!
//! The windows are on the private desktop of `sci_scintilla_win_oracle_reference.rs`, whose
//! bench this uses, and are painted into bitmaps. Pages are printed into a bitmap and into
//! an enhanced metafile. A printer is asked at most about its resolution.
//!
//! NOTEX_GDI_ORACLE_ROUNDS and NOTEX_GDI_ORACLE_SEED do the same as for the surface alone.

use windows_sys::Win32::Graphics::Gdi::{EMR_EXTCREATEPEN, EMR_EXTTEXTOUTA, EMR_EXTTEXTOUTW};
use windows_sys::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};

use super::super::sci_surface_gdi_oracle_reference::{metafile_records, record, seeds, Canvas, Pixels, PrinterInfo};
use super::scripts::encode;
use super::*;
use crate::sci::edit_view::{CharacterRangeFull, Rectangle};
use crate::sci::editor::RangeToFormatFull;

/// An indicator, see `Scene::indicators`.
const DOT_BOX: isize = 12;

const WIDTH: i32 = 320;
const HEIGHT: i32 = 200;

const CODE_PAGES: [u32; 6] = [65001, 0, 949, 932, 936, 950];
const FACES: [&str; 9] = ["Consolas", "Malgun Gothic", "Arial", "Courier New", "MS Gothic", "Segoe UI Emoji", "Batang", "Times New Roman", "No such font"];
const WORDS: [&str; 20] = [
    "one", "Two three", "    ", "\t", "\r\n", "\r\n", "\n", "identifier_with_underscores", "fi() => {[x]}", "éÈß", "Привет мир", "한글 漢字", "대한민국", "日本語テキスト",
    "😀👍🏽", "a𝒳b", "שלום 123 abc", "\u{1}\u{7F}", "0123456789", "العربية",
];

/// Messages with their parameters; text is passed with its end.
enum Step {
    Send(Message, usize, isize),
    Text(Message, usize, Vec<u8>),
}

struct Scene {
    rng: Rng,
    steps: Vec<Step>,
    length: i64,
}

impl Scene {
    fn send(&mut self, message: Message, w_param: usize, l_param: isize) {
        self.steps.push(Step::Send(message, w_param, l_param));
    }

    fn text(&mut self, message: Message, w_param: usize, text: &[u8]) {
        self.steps.push(Step::Text(message, w_param, [text, &[0]].concat()));
    }

    fn pick<T: Clone>(&mut self, items: &[T]) -> T {
        items[self.rng.below(items.len())].clone()
    }

    fn below(&mut self, limit: usize) -> isize {
        self.rng.below(limit) as isize
    }

    fn colour(&mut self) -> isize {
        (self.rng.next() & 0xFF_FFFF) as isize
    }

    fn colour_alpha(&mut self) -> isize {
        let alpha = self.pick(&[0xFF, 0xFF, 0x40, 0x80, 0]);
        self.colour() | alpha << 24
    }

    /// Set something with a chance, so that most windows have only some of it.
    fn maybe(&mut self, chance: usize, message: Message, w_param: usize, l_param: isize) {
        if self.rng.chance(chance) {
            self.send(message, w_param, l_param);
        }
    }

    fn new(seed: u64) -> Self {
        let mut scene = Self { rng: Rng::new(seed), steps: Vec::new(), length: 0 };
        scene.build();
        scene
    }

    fn build(&mut self) {
        let code_page = if self.rng.chance(50) { 65001 } else { self.pick(&CODE_PAGES) };
        self.send(Message::SetCodePage, code_page as usize, 0);
        let quality = self.below(4) as usize;
        self.send(Message::SetFontQuality, quality, 0);
        self.maybe(50, Message::SetBufferedDraw, 0, 0);
        let phases = self.below(3) as usize;
        self.send(Message::SetPhasesDraw, phases, 0);
        self.styles();
        self.document(code_page);
        self.margins();
        self.markers();
        self.indicators();
        self.view();
        self.selections();
    }

    fn styles(&mut self) {
        let face_name = self.pick(&FACES);
        self.text(Message::StyleSetFont, 32, face_name.as_bytes());
        let size = self.rng.range(600, 1800) as isize;
        self.send(Message::StyleSetSizeFractional, 32, size);
        let back = self.pick(&[0xFF_FFFF, 0xFF_FFFF, 0x20_2020, 0xE0_F0FF]);
        self.send(Message::StyleSetBack, 32, back);
        self.send(Message::StyleClearAll, 0, 0);
        for style in 1..8 {
            let fore = self.colour();
            self.send(Message::StyleSetFore, style, fore);
            let back = self.colour();
            self.maybe(30, Message::StyleSetBack, style, back);
            self.maybe(30, Message::StyleSetItalic, style, 1);
            let weight = self.pick(&[700, 600, 100]);
            self.maybe(30, Message::StyleSetWeight, style, weight);
            self.maybe(20, Message::StyleSetUnderline, style, 1);
            self.maybe(15, Message::StyleSetEOLFilled, style, 1);
            let size = self.rng.range(600, 2200) as isize;
            self.maybe(25, Message::StyleSetSizeFractional, style, size);
            let case = self.below(4);
            self.maybe(10, Message::StyleSetCase, style, case);
            self.maybe(5, Message::StyleSetVisible, style, 0);
            let character_set = self.pick(&[0, 2, 129, 128, 204, 162]);
            self.maybe(10, Message::StyleSetCharacterSet, style, character_set);
            if self.rng.chance(35) {
                let face_name = self.pick(&FACES);
                self.text(Message::StyleSetFont, style, face_name.as_bytes());
            }
        }
    }

    fn document(&mut self, code_page: u32) {
        let mut text = Vec::new();
        for _ in 0..self.rng.range(20, 90) {
            let word = self.pick(&WORDS);
            text.extend(encode(code_page, word));
            if self.rng.chance(2) {
                // Not a character of any code page
                text.extend([0xFE, 0xFF, b' ']);
            }
        }
        self.length = text.len() as i64;
        self.text(Message::SetText, 0, &text);
        self.send(Message::StartStyling, 0, 0);
        let mut styled = 0;
        while styled < self.length {
            let run = self.rng.range(1, 25).min(self.length - styled);
            let style = self.below(8);
            self.send(Message::SetStyling, run as usize, style);
            styled += run;
        }
    }

    fn margins(&mut self) {
        for margin in 0..4 {
            let kind = self.below(7);
            self.send(Message::SetMarginTypeN, margin, kind);
            let width = self.pick(&[0, 8, 16, 24, 40]);
            self.send(Message::SetMarginWidthN, margin, width);
            let mask = self.pick(&[0x1FF_FFFF, -1, 0xFE00_0000_u32 as i32 as isize]);
            self.send(Message::SetMarginMaskN, margin, mask);
            let back = self.colour();
            self.send(Message::SetMarginBackN, margin, back);
        }
        for line in 0..6 {
            if self.rng.chance(40) {
                let style = self.below(8);
                self.text(Message::MarginSetText, line, "m 여백".as_bytes());
                self.send(Message::MarginSetStyle, line, style);
            }
        }
    }

    fn markers(&mut self) {
        for marker in 0..32 {
            let symbol = if self.rng.chance(92) { self.below(34) } else { 10_000 + isize::from(b'K') };
            // The symbols for images need an image.
            let symbol = if symbol == 25 { 30 } else { symbol };
            if symbol == 30 {
                let (width, height) = (self.rng.range(1, 18) as usize, self.rng.range(1, 18) as usize);
                self.send(Message::RGBAImageSetWidth, width, 0);
                self.send(Message::RGBAImageSetHeight, height, 0);
                let pixels: Vec<u8> = (0..width * height).flat_map(|_| (self.rng.next() as u32).to_le_bytes()).collect();
                self.text(Message::MarkerDefineRGBAImage, marker, &pixels);
            } else {
                self.send(Message::MarkerDefine, marker, symbol);
            }
            let (fore, back) = (self.colour_alpha(), self.colour_alpha());
            self.send(Message::MarkerSetForeTranslucent, marker, fore);
            self.send(Message::MarkerSetBackTranslucent, marker, back);
            let width = self.pick(&[50, 100, 100, 150, 200, 330]);
            self.send(Message::MarkerSetStrokeWidth, marker, width);
            let layer = self.below(3);
            self.maybe(40, Message::MarkerSetLayer, marker, layer);
        }
        for _ in 0..14 {
            let (line, marker) = (self.below(12) as usize, self.below(32));
            self.send(Message::MarkerAdd, line, marker);
        }
        self.maybe(40, Message::MarkerEnableHighlight, 1, 0);
        for line in 0..10 {
            let level = self.pick(&[0x400, 0x401 | 0x2000, 0x401, 0x402]);
            self.maybe(40, Message::SetFoldLevel, line, level);
        }
        let flags = self.pick(&[2, 4, 8, 16, 0x1E]);
        self.maybe(40, Message::SetFoldFlags, flags, 0);
    }

    fn indicators(&mut self) {
        // Without the dotted box and strokes of half a pixel: the original does not come back
        // from drawing the first around a single column of pixels, and from some indicators
        // with the second.
        for indicator in 0..24 {
            let style = self.below(23);
            self.send(Message::IndicSetStyle, indicator, if style < DOT_BOX { style } else { style + 1 });
            let fore = self.colour();
            self.send(Message::IndicSetFore, indicator, fore);
            let alpha = self.below(256);
            self.send(Message::IndicSetAlpha, indicator, alpha);
            let alpha = self.below(256);
            self.send(Message::IndicSetOutlineAlpha, indicator, alpha);
            let width = self.pick(&[100, 100, 60, 150, 300]);
            self.send(Message::IndicSetStrokeWidth, indicator, width);
            let under = self.below(2);
            self.send(Message::IndicSetUnder, indicator, under);
        }
        for _ in 0..14 {
            let indicator = self.below(24) as usize;
            self.send(Message::SetIndicatorCurrent, indicator, 0);
            let (from, length) = (self.rng.below(self.length as usize), self.rng.range(1, 20) as isize);
            self.send(Message::IndicatorFillRange, from, length.min(self.length as isize - from as isize));
        }
    }

    fn view(&mut self) {
        let wrap = self.pick(&[1, 2, 3]);
        self.maybe(30, Message::SetWrapMode, wrap, 0);
        self.maybe(40, Message::SetWrapVisualFlags, 7, 0);
        let white_space = self.pick(&[1, 2, 3]);
        self.maybe(40, Message::SetViewWS, white_space, 0);
        self.maybe(40, Message::SetWhitespaceSize, 3, 0);
        self.maybe(30, Message::SetViewEOL, 1, 0);
        self.maybe(40, Message::SetIndentationGuides, 3, 0);
        let edge = self.pick(&[1, 2]);
        self.maybe(30, Message::SetEdgeMode, edge, 0);
        self.maybe(60, Message::SetEdgeColumn, 14, 0);
        let frame = self.below(4) as usize;
        self.maybe(40, Message::SetCaretLineFrame, frame, 0);
        let layer = self.below(3) as usize;
        self.maybe(40, Message::SetCaretLineLayer, layer, 0);
        self.maybe(50, Message::SetCaretLineVisibleAlways, 1, 0);
        // The line and the selection
        for element in [50, 10, 11, 16, 17, 60] {
            let colour = self.colour_alpha();
            self.maybe(50, Message::SetElementColour, element, colour);
        }
        let layer = self.below(3) as usize;
        self.maybe(50, Message::SetSelectionLayer, layer, 0);
        self.maybe(40, Message::SetSelEOLFilled, 1, 0);
        let zoom = self.pick(&[-4, 3, 8]) as usize;
        self.maybe(25, Message::SetZoom, zoom, 0);
        let extra = self.below(6) as usize;
        self.maybe(30, Message::SetExtraAscent, extra, 0);
        let offset = self.below(40) as usize;
        self.maybe(25, Message::SetXOffset, offset, 0);
        if self.rng.chance(40) {
            for (message_text, message_style, visible) in [
                (Message::AnnotationSetText, Message::AnnotationSetStyle, Message::AnnotationSetVisible),
                (Message::EOLAnnotationSetText, Message::EOLAnnotationSetStyle, Message::EOLAnnotationSetVisible),
            ] {
                let line = self.below(4) as usize;
                self.text(message_text, line, b"a note\nof two lines");
                let style = self.below(8);
                self.send(message_style, line, style);
                let shape = if visible == Message::AnnotationSetVisible {
                    self.below(4)
                } else {
                    // How the text ends on both sides
                    self.pick(&[0, 1, 2, 0x100, 0x101, 0x102, 0x110, 0x111, 0x112, 0x120, 0x121, 0x122])
                };
                self.send(visible, shape as usize, 0);
            }
        }
    }

    fn selections(&mut self) {
        let style = self.pick(&[0, 1, 2, 0x101]);
        self.send(Message::SetCaretStyle, style, 0);
        let width = self.below(4) as usize;
        self.send(Message::SetCaretWidth, width, 0);
        let mut position = || self.rng.below(self.length as usize + 1);
        let (a, b, c, d) = (position(), position(), position(), position());
        self.send(Message::SetMultipleSelection, 1, 0);
        self.send(Message::SetSelection, a, b as isize);
        self.maybe(50, Message::AddSelection, c, d as isize);
        if self.rng.chance(20) {
            self.send(Message::SetRectangularSelectionAnchor, a, 0);
            self.send(Message::SetRectangularSelectionCaret, b, 0);
        }
        let line = self.below(4) as usize;
        self.maybe(30, Message::SetFirstVisibleLine, line, 0);
    }

    fn set_up(&self, bench: &Bench) {
        for step in &self.steps {
            match step {
                Step::Send(message, w_param, l_param) => bench.send(m(*message), *w_param, *l_param),
                Step::Text(message, w_param, text) => bench.send(m(*message), *w_param, text.as_ptr().expose_provenance() as isize),
            };
        }
    }
}

/// The same on both sides, and the results.
fn both<T>(seed: u64, with: impl Fn(&Bench) -> T) -> [T; 2] {
    [Side::Original, Side::Port].map(|side| {
        if std::env::var_os("NOTEX_GDI_ORACLE_TRACE").is_some() {
            eprintln!("{side:?} {seed}");
        }
        unsafe { notex_win_oracle_prepare_again() };
        let bench = Bench::drawing(side, true);
        Scene::new(seed).set_up(&bench);
        let result = with(&bench);
        bench.finish();
        result
    })
}

/// How many different pixels there are, and where the first is.
fn difference(a: &[u8], b: &[u8], width: i32) -> String {
    let mut differing = a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0).enumerate().filter(|(_, (a, b))| a != b);
    let Some((first, (a, b))) = differing.next() else {
        return String::new();
    };
    let count = differing.count() + 1;
    format!("{count} pixels differ, the first at {} {}: {a:?} and {b:?}", first as i32 % width, first as i32 / width)
}

fn colours(pixels: &[u8]) -> usize {
    let mut pixels = pixels.as_chunks::<4>().0.to_vec();
    pixels.sort_unstable();
    pixels.dedup();
    pixels.len()
}

#[test]
fn painted_windows_match_original() {
    on_bench(|| {
        let mut most_colours = Vec::new();
        for seed in seeds(250) {
            let [original, port] = both(seed, |bench| {
                let canvas = Canvas::new(Pixels::Section(32, true), WIDTH, HEIGHT);
                // Twice, as the second time the layouts are in the cache
                let mut painted = Vec::new();
                for focus in [false, true] {
                    bench.session.quietly(|| bench.send(m(Message::SetFocus), focus.into(), 0));
                    canvas.fill_randomly(1);
                    bench.send(WM_PRINTCLIENT, canvas.hdc.expose_provenance(), PRF_CLIENT as isize);
                    painted.push(canvas.read());
                }
                // Part of the window through WM_PAINT
                bench.run(&Op::Paint(Some([20, 10, 200, 90])));
                let line_heights: Vec<isize> = (0..4).map(|line| bench.send(m(Message::TextHeight), line, 0)).collect();
                let positions: Vec<isize> = (0..200).map(|position| bench.send(m(Message::PointXFromPosition), 0, position)).collect();
                (painted, line_heights, positions)
            });
            for (a, b) in original.0.iter().zip(&port.0) {
                assert!(a == b, "seed {seed}: {}", difference(a, b, WIDTH));
                most_colours.push(colours(a));
            }
            assert_eq!(original.1, port.1, "seed {seed}");
            assert_eq!(original.2, port.2, "seed {seed}");
        }
        most_colours.sort_unstable();
        eprintln!("{} windows, {} colours in half of them", most_colours.len(), most_colours[most_colours.len() / 2]);
        assert!(most_colours[most_colours.len() / 2] > 50);
    });
}

/// The indicator that is left out of the random windows, around whole words.
#[test]
fn dotted_boxes_match_original() {
    on_bench(|| {
        let [original, port] = [Side::Original, Side::Port].map(|side| {
            unsafe { notex_win_oracle_prepare_again() };
            let bench = Bench::drawing(side, true);
            let canvas = Canvas::new(Pixels::Section(32, true), WIDTH, HEIGHT);
            canvas.fill_randomly(1);
            bench.send(m(Message::SetText), 0, c"several words in a line\r\nand another line".as_ptr().expose_provenance() as isize);
            for (indicator, from, length) in [(8, 0, 13), (9, 14, 4), (10, 25, 11)] {
                bench.send(m(Message::IndicSetStyle), indicator, DOT_BOX);
                bench.send(m(Message::IndicSetFore), indicator, 0x40_80C0);
                bench.send(m(Message::IndicSetAlpha), indicator, 20 * indicator as isize);
                bench.send(m(Message::IndicSetOutlineAlpha), indicator, 25 * indicator as isize);
                bench.send(m(Message::SetIndicatorCurrent), indicator, 0);
                bench.send(m(Message::IndicatorFillRange), from, length);
            }
            bench.send(WM_PRINTCLIENT, canvas.hdc.expose_provenance(), PRF_CLIENT as isize);
            bench.finish();
            canvas.read()
        });
        assert!(original == port, "{}", difference(&original, &port, WIDTH));
        assert!(colours(&original) > 20);
    });
}

/// What a popup paints when it is asked for all of it, with its width.
fn print_popup(hwnd: HWND, what: &str) -> (i32, Vec<u8>) {
    const PW_CLIENTONLY: PRINT_WINDOW_FLAGS = 1;
    assert!(!hwnd.is_null(), "{what}");
    unsafe {
        let mut rc = RECT::default();
        GetClientRect(hwnd, &mut rc);
        let canvas = Canvas::new(Pixels::Section(32, true), rc.right, rc.bottom);
        assert_ne!(PrintWindow(hwnd, canvas.hdc, PW_CLIENTONLY), 0);
        (rc.right, canvas.read())
    }
}

fn show_call_tip(bench: &Bench, rng: &mut Rng) -> HWND {
    bench.send(m(Message::CallTipSetFore), rng.next() as usize & 0xFF_FFFF, 0);
    let tip = c"\x01one \x02of two\ncall(int \xED\x95\x9C\xEA\xB8\x80, char)";
    bench.send(m(Message::CallTipShow), 0, tip.as_ptr().expose_provenance() as isize);
    bench.send(m(Message::CallTipSetHlt), 5, 9);
    bench.find_popups()[1]
}

/// A list with images.
fn show_list(bench: &Bench, rng: &mut Rng) -> HWND {
    let (width, height) = (rng.range(4, 16) as usize, rng.range(4, 16) as usize);
    bench.send(m(Message::RGBAImageSetWidth), width, 0);
    bench.send(m(Message::RGBAImageSetHeight), height, 0);
    let pixels: Vec<u8> = (0..width * height).flat_map(|_| (rng.next() as u32).to_le_bytes()).collect();
    bench.send(m(Message::RegisterRGBAImage), 1, pixels.as_ptr().expose_provenance() as isize);
    let list = c"alpha?1 beta gamma?1 \xED\x95\x9C\xEA\xB8\x80 zeta";
    bench.send(m(Message::UserListShow), 1, list.as_ptr().expose_provenance() as isize);
    bench.find_popups()[0]
}

/// The popups, which paint themselves: the call tip and the completion list with images.
#[test]
fn painted_popups_match_original() {
    on_bench(|| {
        for seed in seeds(30) {
            let [original, port] = both(seed + 10_000, |bench| {
                let mut rng = Rng::new(seed);
                bench.run(&Op::Focus(true));
                let tip = print_popup(show_call_tip(bench, &mut rng), "a call tip");
                bench.send(m(Message::CallTipCancel), 0, 0);
                let list = print_popup(show_list(bench, &mut rng), "a list");
                bench.send(m(Message::AutoCCancel), 0, 0);
                [tip, list]
            });
            for (popup, (a, b)) in original.iter().zip(&port).enumerate() {
                assert_eq!((a.0, a.1.len()), (b.0, b.1.len()), "seed {seed}: the size of popup {popup}");
                assert!(a.1 == b.1, "seed {seed}: popup {popup}: {}", difference(&a.1, &b.1, a.0));
                assert!(colours(&a.1) > 3, "seed {seed}: popup {popup} is empty");
            }
        }
    });
}

/// Print the document page by page. Returns where each page ended.
fn print_pages(bench: &Bench, hdc: *mut c_void, target: *mut c_void, page: Rectangle) -> Vec<isize> {
    let length = bench.send(m(Message::GetLength), 0, 0);
    let mut ends = Vec::new();
    let mut from = 0;
    while from < length && ends.len() < 8 {
        let range = RangeToFormatFull { hdc, hdc_target: target, rc: page, rc_page: page, chrg: CharacterRangeFull { cp_min: from, cp_max: length } };
        let next = bench.send(m(Message::FormatRangeFull), 1, (&raw const range).expose_provenance() as isize);
        // Measuring alone gives the same.
        assert_eq!(next, bench.send(m(Message::FormatRangeFull), 0, (&raw const range).expose_provenance() as isize));
        ends.push(next);
        if next <= from {
            break;
        }
        from = next;
    }
    bench.send(m(Message::FormatRangeFull), 0, 0);
    ends
}

fn print_settings(bench: &Bench, seed: u64) {
    let mut rng = Rng::new(seed);
    bench.send(m(Message::SetPrintColourMode), rng.below(6), 0);
    bench.send(m(Message::SetPrintMagnification), rng.range(-3, 3) as usize, 0);
    bench.send(m(Message::SetPrintWrapMode), rng.below(4), 0);
}

#[test]
fn printed_pages_match_original() {
    on_bench(|| {
        let mut pages = 0;
        for seed in seeds(80) {
            let [original, port] = both(seed + 20_000, |bench| {
                print_settings(bench, seed);
                let canvas = Canvas::new(Pixels::Section(32, true), 360, 260);
                let page = Rectangle { left: 10, top: 12, right: 340, bottom: 250 };
                canvas.fill_randomly(1);
                let ends = print_pages(bench, canvas.hdc, canvas.hdc, page);
                (ends, canvas.read())
            });
            assert_eq!(original.0, port.0, "seed {seed}");
            assert!(original.1 == port.1, "seed {seed}: {}", difference(&original.1, &port.1, 360));
            assert!(colours(&original.1) > 3, "seed {seed}");
            pages += original.0.len();
        }
        eprintln!("{pages} pages");
    });
}

/// Printing into a metafile for a printer, when the PC has one that makes files, or for the
/// screen. The port also records how it puts the pen and the brush back after each line, so
/// what is compared is everything but the choice of objects.
///
/// The text is measured on the device and not in the metafile. The original selects the
/// fonts of the styles by the addresses of their names, so which one would be selected last
/// changes from run to run, and Windows refuses to record an opaque rectangle made with
/// `ExtTextOutA` and no text unless the selected font is for symbols or a DBCS code page.
#[test]
fn printed_metafiles_match_original() {
    on_bench(|| {
        let printer = PrinterInfo::find();
        let screen = unsafe { CreateCompatibleDC(ptr::null_mut()) };
        let (mut records, mut texts) = (0, 0);
        for seed in seeds(40) {
            let reference = printer.as_ref().filter(|_| seed % 4 != 0).map_or(screen, |printer| printer.0);
            let [original, port] = both(seed + 30_000, |bench| {
                print_settings(bench, seed);
                let mut ends = Vec::new();
                let (metafile, bytes) = record(reference, |hdc| {
                    let scale = unsafe { windows_sys::Win32::Graphics::Gdi::GetDeviceCaps(hdc, windows_sys::Win32::Graphics::Gdi::LOGPIXELSY as i32) };
                    let page = Rectangle { left: scale / 4, top: scale / 4, right: scale * 4, bottom: scale * 3 };
                    ends = print_pages(bench, hdc, reference, page);
                });
                unsafe { windows_sys::Win32::Graphics::Gdi::DeleteEnhMetaFile(metafile) };
                (ends, bytes)
            });
            assert_eq!(original.0, port.0, "seed {seed}");
            let [a, b] = [&original.1, &port.1].map(|bytes| {
                // Selecting, making and deleting objects, the header and the end, where the
                // numbers of objects and records are
                const OBJECTS: [u32; 8] = [1, 14, 37, 38, 39, 40, 82, EMR_EXTCREATEPEN];
                metafile_records(bytes).into_iter().filter(|(kind, _)| !OBJECTS.contains(kind)).collect::<Vec<_>>()
            });
            if let Some(at) = a.iter().zip(&b).position(|(a, b)| a != b) {
                let around = |records: &[(u32, Vec<u8>)]| {
                    let mut lines = String::new();
                    for (kind, record) in &records[at.saturating_sub(4)..records.len().min(at + 4)] {
                        writeln!(lines, "    {kind} {record:?}").unwrap();
                    }
                    lines
                };
                panic!("seed {seed}: record {at} of {} and {}\n  original\n{}  port\n{}", a.len(), b.len(), around(&a), around(&b));
            }
            assert_eq!(a.len(), b.len(), "seed {seed}");
            records += a.len();
            texts += a.iter().filter(|(kind, _)| [EMR_EXTTEXTOUTA, EMR_EXTTEXTOUTW].contains(kind)).count();
        }
        unsafe { DeleteDC(screen) };
        eprintln!("{} printer, {records} records, {texts} of text", if printer.is_some() { "with a" } else { "no" });
        assert!(texts > 100);
    });
}

/// Painting and printing again and again keeps as many objects of GDI as before. What the
/// original loses when it prints is told, not checked.
#[test]
fn painting_windows_loses_no_objects() {
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetGuiResources, GR_GDIOBJECTS};
    on_bench(|| {
        for side in [Side::Original, Side::Port] {
            let bench = Bench::drawing(side, true);
            Scene::new(3).set_up(&bench);
            let canvas = Canvas::new(Pixels::Section(32, true), WIDTH, HEIGHT);
            let objects = || unsafe { GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS) };
            let mut counts = Vec::new();
            for round in 0..40 {
                bench.send(WM_PRINTCLIENT, canvas.hdc.expose_provenance(), PRF_CLIENT as isize);
                if round >= 20 {
                    print_pages(&bench, canvas.hdc, canvas.hdc, Rectangle { left: 0, top: 0, right: 300, bottom: 180 });
                }
                if round % 10 == 4 {
                    counts.push(objects());
                }
            }
            eprintln!("{side:?}: {counts:?} objects after painting and then printing as well");
            // The system keeps a few for the next time.
            assert!(counts[0].abs_diff(counts[1]) < 5);
            if side == Side::Port {
                assert!(counts[0].abs_diff(counts[3]) < 5);
            }
            bench.finish();
        }
    });
}

#[path = "sci_surface_d2d_window_reference.rs"]
mod direct2d;
