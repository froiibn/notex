//! The objects that OLE gets (`src/sci/win32/ole.rs`) against those of the original
//! ScintillaWin.cxx. Random calls from a seed go straight to the methods in the tables of
//! both, while something is dragged and after that: what they return, what they write and
//! what they leave alone, and the document. The calls of a window in the order that OLE
//! makes them are among the scripts of `sci_scintilla_win_oracle_reference.rs`.
//!
//! Nothing real is dragged: `DoDragDrop` is that of `scintilla_win::test_support::Session`.
//!
//! Not compared, as the original crashes, reads freed memory or differs on purpose (see
//! `ole.rs`): null addresses that it does not look at, any call after the end of the window,
//! text in a drop without its NUL, the counts of references to the window's objects, the
//! identifiers that the windows crate adds, and other media than memory.
//!
//! NOTEX_OLE_ORACLE_ROUNDS changes the number of seeds.

use windows::Win32::Foundation::POINTL;
use windows::Win32::System::Com::{IDataObject, IEnumFORMATETC, FORMATETC, STGMEDIUM};
use windows::Win32::System::Ole::{IDropSource, IDropTarget, DROPEFFECT};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows_core::{ComObject, IUnknown, Interface};
use windows_sys::Win32::Foundation::{GlobalFree, DV_E_TYMED, E_FAIL, E_NOINTERFACE, S_FALSE, S_OK};
use windows_sys::Win32::System::Com::{TYMED_ISTREAM, TYMED_NULL};
use windows_sys::Win32::System::Ole::CF_UNICODETEXT;

use super::scripts::encode;
use super::*;
use crate::sci::win32::ole::tests::{is_free, other_data, references, Counted, TestData};

/// Call a method in the table of an interface.
macro_rules! call {
    ($object:expr, $method:ident($($argument:expr),*)) => {{
        let object = &$object;
        (object.vtable().$method)(object.as_raw(), $($argument),*).0
    }};
}

/// What nothing may write over.
const UNTOUCHED: usize = 0x5555_5555_5555_5550;

const IDENTIFIERS: [(&str, u128); 14] = [
    ("IUnknown", 0x00000000_0000_0000_c000_000000000046),
    ("IClassFactory", 0x00000001_0000_0000_c000_000000000046),
    ("IMarshal", 0x00000003_0000_0000_c000_000000000046),
    ("IStream", 0x0000000c_0000_0000_c000_000000000046),
    ("IEnumFORMATETC", 0x00000103_0000_0000_c000_000000000046),
    ("IDataObject", 0x0000010e_0000_0000_c000_000000000046),
    ("IDropSource", 0x00000121_0000_0000_c000_000000000046),
    ("IDropTarget", 0x00000122_0000_0000_c000_000000000046),
    ("IDropSourceNotify", 0x0000012b_0000_0000_c000_000000000046),
    ("IDispatch", 0x00020400_0000_0000_c000_000000000046),
    ("IAgileObject", 0x94ea2b94_e9cc_49e0_c0ff_ee64ca8f5b90),
    ("almost IDropTarget", 0x00000122_0000_0000_c000_000000000047),
    ("almost IDataObject", 0x8000010e_0000_0000_c000_000000000046),
    ("nothing", 0),
];
const IINSPECTABLE: u128 = 0xaf86e2e0_b12d_4c6a_9c5a_d7aa65101e90;

const WORDS: [&str; 12] = ["one", " ", "\r\n", "\n", "\t", "two three", "éß", "Привет", "한글 漢字", "日本語", "😀", "\u{1}"];

struct Script {
    rng: Rng,
    session: Rc<Session>,
    hwnd: HWND,
    target: IDropTarget,
    data: IDataObject,
    source: IDropSource,
    formats: Vec<IEnumFORMATETC>,
}

impl Script {
    fn say(&self, name: &str, result: i32, more: &dyn Debug) {
        self.session.say(format!("{name} = {result:#x} {more:?}"));
    }

    fn pick<T: Clone>(&mut self, items: &[T]) -> T {
        items[self.rng.below(items.len())].clone()
    }

    fn keys(&mut self) -> MODIFIERKEYS_FLAGS {
        MODIFIERKEYS_FLAGS(if self.rng.chance(90) { self.rng.next() as u32 & 0x3F } else { self.rng.next() as u32 })
    }

    /// Mostly over the text.
    fn point(&mut self) -> POINTL {
        let mut pt = POINT { x: self.rng.range(-10, 150) as i32, y: self.rng.range(-5, 100) as i32 };
        unsafe { ClientToScreen(self.hwnd, &mut pt) };
        POINTL { x: pt.x, y: pt.y }
    }

    fn format(&mut self) -> FORMATETC {
        let rectangle = self.session.format("MSDEVColumnSelect") as u16;
        FORMATETC {
            cfFormat: self.pick(&[CF_UNICODETEXT, CF_UNICODETEXT, CF_UNICODETEXT, rectangle, rectangle, 1, 0]),
            ptd: self.pick(&[0, 0, 0, 0, 0, UNTOUCHED]) as *mut _,
            dwAspect: self.pick(&[1, 1, 1, 1, 2, 3, 0, u32::MAX]),
            lindex: self.pick(&[-1, -1, -1, -1, 0, 1]),
            tymed: self.pick(&[1, 1, 1, 1, 3, 2, 0, u32::MAX]),
        }
    }

    fn text(&mut self, words: usize) -> Vec<u16> {
        (0..words).flat_map(|_| self.pick(&WORDS).encode_utf16().collect::<Vec<_>>()).collect()
    }

    fn test_data(&mut self) -> TestData {
        let mut text = match self.rng.below(12) {
            0 => Vec::new(),
            1 => self.text(4000),
            2 => vec![0xD83D, 0x61, 0xDC00],
            _ => {
                let words = 1 + self.rng.below(4);
                self.text(words)
            }
        };
        text.push(0);
        if self.rng.chance(25) {
            // Memory may be larger than its text
            let more = 1 + self.rng.below(3);
            text.extend(self.text(more));
            text.push(0);
        }
        TestData {
            has_text: self.pick(&[S_OK, S_OK, S_OK, S_FALSE, E_FAIL]),
            rectangular: self.rng.chance(25),
            result: self.pick(&[S_OK, S_OK, S_OK, S_OK, S_FALSE, E_FAIL, 0x8004_0064_u32 as i32]),
            kind: if self.rng.chance(10) { TYMED_NULL } else { 1 },
            owner: self.rng.chance(30).then(|| Counted.into()),
            ..TestData::new(self.rng.chance(90).then(|| text.iter().flat_map(|unit| unit.to_le_bytes()).collect()))
        }
    }

    /// Ask one of the objects for an interface. Whether it is there, and whether the rules
    /// of COM hold: the same again for the same identifier, and one identity for all.
    unsafe fn query_interface(&mut self) {
        let objects: [IUnknown; 3] = [self.target.clone().into(), self.data.clone().into(), self.source.clone().into()];
        let which = self.rng.below(objects.len() + self.formats.len());
        let object = objects.get(which).cloned().unwrap_or_else(|| self.formats[which - 3].clone().into());
        let (name, identifier) = self.pick(&IDENTIFIERS);
        let iid = windows_core::GUID::from_u128(identifier);
        let query = |object: &IUnknown, iid: &windows_core::GUID| {
            let mut found = ptr::with_exposed_provenance_mut(UNTOUCHED);
            let result = unsafe { call!(*object, QueryInterface(iid, &mut found)) };
            (result, (result == S_OK).then(|| unsafe { IUnknown::from_raw(found) }), found.is_null())
        };
        let (result, found, null) = query(&object, &iid);
        let sane = found.map(|found| {
            let identity = |object: &IUnknown| query(object, &IUnknown::IID).1.unwrap().as_raw();
            (query(&object, &iid).1.unwrap().as_raw() == found.as_raw(), identity(&object) == identity(&found))
        });
        self.say(&format!("QueryInterface {} {name}", which.min(3)), result, &(null, sane));
    }

    /// One call to an enumerator.
    unsafe fn enumerate(&mut self) {
        let Some(formats) = (!self.formats.is_empty()).then(|| self.pick(&self.formats.clone())) else {
            return;
        };
        match self.rng.below(7) {
            0..=2 => {
                let count = self.rng.below(5);
                let mut room = [FORMATETC { cfFormat: 0x5555, ..Default::default() }; 5];
                let mut fetched = 0x5555_u32;
                let address = if self.rng.chance(90) { room.as_mut_ptr() } else { ptr::null_mut() };
                let wants_number = self.rng.chance(80);
                let result = unsafe { call!(formats, Next(count as u32, address, if wants_number { &mut fetched } else { ptr::null_mut() })) };
                self.say(&format!("Next {count} {}", address.is_null()), result, &(fetched, room));
            }
            3 => {
                let count = self.pick(&[0, 1, 2, 1 << 31, u32::MAX, u32::MAX - 1]);
                self.say(&format!("Skip {count}"), unsafe { call!(formats, Skip(count)) }, &());
            }
            4 => self.say("Reset", unsafe { call!(formats, Reset()) }, &()),
            _ => {
                let mut copy = ptr::with_exposed_provenance_mut(UNTOUCHED);
                let result = unsafe { call!(formats, Clone(&mut copy)) };
                let copy = unsafe { IEnumFORMATETC::from_raw(copy) };
                self.say("Clone", result, &references(&copy));
                self.formats.push(copy);
            }
        }
    }

    /// One call to the data that is dragged.
    unsafe fn ask_data(&mut self) {
        let format = self.format();
        let shown = (self.session.window_name(self.hwnd), format.cfFormat, format.ptd.is_null(), format.dwAspect, format.lindex, format.tymed);
        let data = self.data.clone();
        match self.rng.below(12) {
            0..=2 => self.say(&format!("QueryGetData {shown:?}"), unsafe { call!(data, QueryGetData(&format)) }, &()),
            3..=6 => {
                let nothing: STGMEDIUM = unsafe { std::mem::transmute([UNTOUCHED; 3]) };
                let mut medium = nothing;
                let result = unsafe { call!(data, GetData(&format, &mut medium)) };
                let parts = unsafe { std::mem::transmute::<STGMEDIUM, [usize; 3]>(medium) };
                if result == S_OK {
                    let memory: HANDLE = ptr::with_exposed_provenance_mut(parts[1]);
                    self.say(&format!("GetData {shown:?}"), result, &(parts[0] as u32, parts[2], test_support::memory_bytes(memory)));
                    assert!(unsafe { GlobalFree(memory) }.is_null(), "memory of the caller's");
                } else {
                    self.say(&format!("GetData {shown:?}"), result, &parts);
                }
            }
            7 => {
                let mut canonical = format;
                let from = if self.rng.chance(50) { ptr::null() } else { &raw const format };
                let result = unsafe { call!(data, GetCanonicalFormatEtc(from, &mut canonical)) };
                self.say("GetCanonicalFormatEtc", result, &canonical);
            }
            8 | 9 => {
                let direction = self.pick(&[1, 1, 1, 2, 0, 3]);
                let mut formats = ptr::with_exposed_provenance_mut(UNTOUCHED);
                let result = unsafe { call!(data, EnumFormatEtc(direction, &mut formats)) };
                if result == S_OK {
                    let formats = unsafe { IEnumFORMATETC::from_raw(formats) };
                    self.say(&format!("EnumFormatEtc {direction}"), result, &references(&formats));
                    self.formats.push(formats);
                } else {
                    self.say(&format!("EnumFormatEtc {direction}"), result, &formats.is_null());
                }
            }
            10 => {
                let mut medium = [UNTOUCHED; 3];
                let address = medium.as_mut_ptr().cast();
                let results = unsafe { [call!(data, GetDataHere(&format, address)), call!(data, SetData(&format, address, true.into()))] };
                self.say("GetDataHere, SetData", results[0], &(results[1], medium));
            }
            _ => {
                let mut connection = 0x5555;
                let mut connections = ptr::with_exposed_provenance_mut(UNTOUCHED);
                let results = unsafe {
                    [call!(data, DAdvise(&format, 0, ptr::null_mut(), &mut connection)), call!(data, DUnadvise(7)), call!(data, EnumDAdvise(&mut connections))]
                };
                self.say("advise", results[0], &(results, connection, connections.addr()));
            }
        }
    }

    /// One call to the source or the target.
    unsafe fn drag(&mut self) {
        let (keys, pt) = (self.keys(), self.point());
        let mut effect = DROPEFFECT(self.rng.below(8) as u32);
        let (target, source) = (self.target.clone(), self.source.clone());
        match self.rng.below(13) {
            0 | 1 => {
                let escape = self.pick(&[0, 0, 1, -1, 2]);
                self.say(&format!("QueryContinueDrag {escape} {}", keys.0), unsafe { call!(source, QueryContinueDrag(windows_core::BOOL(escape), keys)) }, &());
            }
            2 => self.say("GiveFeedback", unsafe { call!(source, GiveFeedback(DROPEFFECT(keys.0))) }, &()),
            3..=5 => {
                let data = self.drop_data();
                let address = data.as_ref().map_or(ptr::null_mut(), |(_, data)| data.as_raw());
                let result = unsafe { call!(target, DragEnter(address, keys, pt, &mut effect)) };
                self.say(&format!("DragEnter {} {}", address.is_null(), keys.0), result, &(effect, data.and_then(|(other, data)| other.map(|_| references(&data)))));
            }
            6..=8 => {
                let result = unsafe { call!(target, DragOver(keys, pt, &mut effect)) };
                self.say(&format!("DragOver {}", keys.0), result, &effect);
            }
            9 => self.say("DragLeave", unsafe { call!(target, DragLeave()) }, &()),
            _ => {
                let data = self.drop_data();
                let address = data.as_ref().map_or(ptr::null_mut(), |(_, data)| data.as_raw());
                let result = unsafe { call!(target, Drop(address, keys, pt, &mut effect)) };
                self.say(&format!("Drop {} {}", address.is_null(), keys.0), result, &effect);
                if let Some((Some(other), data)) = data {
                    let memory = other.given.get();
                    let free = memory.is_null() || is_free(memory);
                    self.say("the medium", 0, &(free, other.owner.as_ref().map(references), references(&data)));
                    if !free {
                        unsafe { GlobalFree(memory) };
                    }
                }
                self.say_document();
            }
        }
    }

    /// Nothing, what is dragged, or text of another program.
    fn drop_data(&mut self) -> Option<(Option<ComObject<TestData>>, IDataObject)> {
        match self.rng.below(10) {
            0 => None,
            1 | 2 => Some((None, self.data.clone())),
            _ => {
                let data = ComObject::new(self.test_data());
                let interface = data.cast().unwrap();
                // The test's own view of it does not count
                Some((Some(data), interface))
            }
        }
    }

    fn say_document(&self) {
        let text = self.session.quietly(|| unsafe {
            let length = SendMessageW(self.hwnd, m(Message::GetLength), 0, 0) as usize;
            let mut text = vec![0_u8; length + 1];
            SendMessageW(self.hwnd, m(Message::GetText), length + 1, text.as_mut_ptr().expose_provenance() as isize);
            text
        });
        let hash = text.iter().fold(0_u64, |hash, &byte| hash.wrapping_mul(31).wrapping_add(byte.into()));
        self.say("document", text.len() as i32, &(hash, text[..text.len().min(80)].escape_ascii().to_string()));
    }

    fn step(&mut self) {
        // SAFETY: the interfaces exist, and so does what they are given.
        unsafe {
            match self.rng.below(10) {
                0 | 1 => self.query_interface(),
                2..=4 => self.enumerate(),
                5 | 6 => self.ask_data(),
                7 if self.formats.len() > 3 => {
                    let at = self.rng.below(self.formats.len());
                    let formats = self.formats.swap_remove(at).into_raw();
                    let table = &*formats.cast::<*const windows_core::IUnknown_Vtbl>();
                    let counts = [((**table).AddRef)(formats), ((**table).Release)(formats), ((**table).Release)(formats)];
                    self.say("the end of an enumerator", 0, &counts);
                }
                _ => self.drag(),
            }
        }
    }
}

/// The log of one seed. Returns also whether something was dragged.
fn run_seed(side: Side, seed: u64) -> (Vec<String>, bool) {
    let mut rng = Rng::new(seed);
    let bench = Bench::new(side);
    let (code_page, character_set) = [(65001, 0), (65001, 0), (0, 0), (0, 129), (0, 204), (0, 1), (932, 128), (949, 129), (936, 134)][rng.below(9)];
    let run = |op: Op| bench.run(&op);
    let set = |message: Message, w_param: usize, l_param: isize| run(Op::Send(m(message), w_param, l_param));
    set(Message::SetCodePage, code_page as usize, 0);
    set(Message::StyleSetCharacterSet, 32, character_set);
    run(Op::Text(m(Message::SetText), 0, encode(code_page, "abcdefgh 漢字 가나\r\nabcdefgh é\r\nabcdefgh\r\n\r\nthe end")));
    set(Message::SetVirtualSpaceOptions, rng.below(4), 0);
    set(Message::SetMultipleSelection, rng.below(2), 0);
    if rng.chance(40) {
        set(Message::SetRectangularSelectionAnchor, 0, 0);
        set(Message::SetRectangularSelectionCaret, 8 + set(Message::PositionFromLine, 1 + rng.below(2), 0) as usize, 0);
    } else {
        set(Message::SetSel, rng.below(2), 8 + rng.below(20) as isize);
    }

    // What is dragged outlives the drag, as long as there is the window.
    let kept: Rc<RefCell<Option<Script>>> = Rc::default();
    let keep = Rc::clone(&kept);
    let (session, hwnd, steps) = (Rc::clone(&bench.session), bench.hwnd, rng.below(25));
    bench.session.drag_watch.replace(Some(Box::new(move || {
        let (data, source) = session.dragged.borrow().clone().unwrap();
        let target = session.drop_target.borrow().clone().unwrap();
        let mut script = Script { rng, session, hwnd, target, data, source, formats: Vec::new() };
        (0..steps).for_each(|_| script.step());
        keep.replace(Some(script));
    })));
    bench.session.drag_result.set((0x0004_0100, 1));
    for (message, x) in [(WM_LBUTTONDOWN, 30), (WM_MOUSEMOVE, 70)] {
        run(Op::Mouse { message, keys: 1, x, y: 5, modifiers: Vec::new() });
    }
    bench.session.drag_watch.take();
    bench.log_state();

    let script = kept.take();
    let dragged = script.is_some();
    if let Some(mut script) = script {
        for _ in 0..30 {
            match script.rng.below(16) {
                0 => set(Message::SetReadOnly, script.rng.below(2), 0),
                1 => set(Message::SetDragDropEnabled, script.rng.below(3).min(1), 0),
                2 => set(Message::SetSel, script.rng.below(30), script.rng.below(30) as isize),
                3 => set(Message::SetVirtualSpaceOptions, script.rng.below(4), 0),
                4 => set(Message::SetPasteConvertEndings, script.rng.below(2), 0),
                _ => {
                    script.step();
                    0
                }
            };
            bench.log_state();
        }
        // Its interfaces go before the window does
    }
    (bench.finish(), dragged)
}

#[test]
fn interfaces_match_original() {
    on_bench(|| {
        let rounds = std::env::var("NOTEX_OLE_ORACLE_ROUNDS").map_or(400, |rounds| rounds.parse().unwrap());
        let mut drags = 0;
        let mut lines = 0;
        let mut all = String::new();
        for seed in 0..rounds {
            let (original, dragged) = run_seed(Side::Original, seed);
            let (port, _) = run_seed(Side::Port, seed);
            if let Some(at) = (0..original.len().max(port.len())).find(|&at| original.get(at) != port.get(at)) {
                let before = original[at.saturating_sub(25)..at].join("\n    ");
                panic!("seed {seed}, line {at}:\n    {before}\noriginal {:?}\nport     {:?}", original.get(at), port.get(at));
            }
            drags += u64::from(dragged);
            lines += original.len();
            all.extend(original.into_iter().filter(|line| line.contains(" = ")).map(|line| line + "\n"));
        }
        println!("{drags} drags of {rounds}, {lines} lines");
        assert!(drags * 10 > rounds * 9, "{drags} of {rounds}");
        // That the scripts reach what matters
        for expected in [
            "QueryInterface 0 IDataObject = 0x0 (false, Some((true, true)))",
            "QueryInterface 1 IAgileObject = 0x80004002 (true, None)",
            "QueryInterface 3 IEnumFORMATETC = 0x0",
            "QueryInterface 3 IDataObject = 0x80004002 (true, None)",
            "Next 0 false = 0x1 (0,",
            "Next 2 false = 0x0 (1, ",
            "Next 2 true = 0x80004003",
            "the end of an enumerator = 0x0 [2, 1, 0]",
            "EnumFormatEtc 2 = 0x80004005 true",
            "Drop true",
            "the medium = 0x0 (true, None, 2)",
            "the medium = 0x0 (false, Some(1), 2)",
            "QueryContinueDrag -1",
        ] {
            assert!(all.contains(expected), "{expected}");
        }
    });
}

/// What `ole.rs` says about `IInspectable` and counting.
#[test]
fn only_the_port_counts_and_knows_iinspectable() {
    on_bench(|| {
        let ask = |side| {
            let bench = Bench::new(side);
            let target = bench.session.drop_target.borrow().clone().unwrap();
            let mut found = ptr::null_mut();
            let result = unsafe { call!(IUnknown::from(target.clone()), QueryInterface(&windows_core::GUID::from_u128(IINSPECTABLE), &mut found)) };
            let mut counts = [0; 2];
            unsafe {
                if result == S_OK {
                    drop(IUnknown::from_raw(found));
                }
                counts[0] = (target.vtable().base__.AddRef)(target.as_raw());
                counts[1] = (target.vtable().base__.Release)(target.as_raw());
            }
            drop(target);
            bench.finish();
            (result, counts)
        };
        assert_eq!(ask(Side::Original), (E_NOINTERFACE, [1, 1]));
        assert_eq!(ask(Side::Port), (S_OK, [3, 2]));
    });
}

/// What `ole.rs` says about other media: the original takes the object for text.
#[test]
fn only_the_original_takes_a_stream_for_text() {
    on_bench(|| {
        let drop_stream = |side| {
            let bench = Bench::new(side);
            let target = bench.session.drop_target.borrow().clone().unwrap();
            let stream: IUnknown = Counted.into();
            let data = other_data(TestData { kind: TYMED_ISTREAM, stream: Some(stream.clone()), ..TestData::new(None) });
            let pt = bench.to_screen(30, 5);
            let mut effect = DROPEFFECT(0);
            let result = unsafe { call!(target, Drop(data.as_raw(), MODIFIERKEYS_FLAGS(0), POINTL { x: pt.x, y: pt.y }, &mut effect)) };
            let length = bench.ask(Message::GetLength);
            drop((target, data));
            bench.finish();
            (result, length > 0, references(&stream))
        };
        assert_eq!(drop_stream(Side::Original), (S_OK, true, 1));
        assert_eq!(drop_stream(Side::Port), (DV_E_TYMED, false, 1));
    });
}
