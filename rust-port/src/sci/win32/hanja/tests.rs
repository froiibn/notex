//! Unit tests of the Hanja dictionary with one of the test's, which
//! `tests/sci_hanja_oracle_reference.rs` also compares with the original.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;

use windows_core::implement;
use windows_sys::Win32::Foundation::{E_FAIL, E_NOTIMPL, S_OK};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

use super::*;
use crate::sci::win32::scintilla_win::test_support::{end_session, start_session};

/// Convert "漢a字" with what the dictionary answers instead of succeeding.
fn convert(answers: &[(&'static str, i64)]) -> (String, bool, Vec<String>) {
    let session = start_session();
    session.answers.replace(answers.to_vec());
    let mut text: Vec<u16> = "漢a字".encode_utf16().collect();
    let changed = ImeHanjaDictionary.get_hangul_of_hanja(&mut text);
    assert_eq!(session.live_dictionaries.get(), 0);
    let log = session.take_log();
    end_session();
    (String::from_utf16(&text).unwrap(), changed, log)
}

const FIRST: &str = "CLSIDFromProgID imkrhjd.hanjadic";
const SECOND: &str = "CLSIDFromProgID mshjdic.hanjadic";
const OPEN: [&str; 2] = ["CoCreateInstance 1", "OpenMainDic"];
const REST: [&str; 6] = ["GetHanjaType 28450", "HanjaToHangul 28450", "GetHanjaType 97", "GetHanjaType 23383", "HanjaToHangul 23383", "CloseMainDic"];

#[test]
fn every_hanja_becomes_its_reading() {
    let (text, changed, log) = convert(&[]);
    assert_eq!((text.as_str(), changed), ("한a자", true));
    assert_eq!(log, [&[FIRST], &OPEN[..], &REST].concat());
    // Text without any
    start_session();
    let mut text = vec![u16::from(b'x')];
    assert!(!ImeHanjaDictionary.get_hangul_of_hanja(&mut text));
    assert_eq!(text, [u16::from(b'x')]);
    end_session();
}

#[test]
fn the_other_dictionary_is_tried() {
    let failed = i64::from(E_FAIL);
    for (answers, before) in [
        (vec![(FIRST, failed)], vec![FIRST]),
        (vec![("CoCreateInstance", failed)], vec![FIRST, OPEN[0]]),
        // A success without an object
        (vec![("CoCreateInstance", 1)], vec![FIRST, OPEN[0]]),
        (vec![("OpenMainDic", failed)], vec![FIRST, OPEN[0], OPEN[1]]),
    ] {
        let (text, _, log) = convert(&answers);
        assert_eq!(text, "한a자");
        assert_eq!(log, [&before, &[SECOND][..], &OPEN, &REST].concat());
        // And there may be none, which is not closed then
        let twice: Vec<_> = answers.iter().flat_map(|&(call, answer)| [(call, answer), (if call == FIRST { SECOND } else { call }, answer)]).collect();
        let (text, changed, log) = convert(&twice);
        assert_eq!((text.as_str(), changed), ("漢a字", false));
        assert!(!log.contains(&"CloseMainDic".to_owned()) && log.len() == 2 * before.len());
    }
}

/// The original makes a NUL of empty text and reads a null address.
#[test]
fn hanja_without_a_reading_stay() {
    const EMPTY: i64 = 2;
    const NONE: i64 = 3;
    for answer in [EMPTY, NONE, E_FAIL.into()] {
        let (text, changed, _) = convert(&[("HanjaToHangul", answer)]);
        assert_eq!((text.as_str(), changed), ("漢a자", true));
        let (text, changed, _) = convert(&[("HanjaToHangul", answer), ("HanjaToHangul", answer)]);
        assert_eq!((text.as_str(), changed), ("漢a字", false));
    }
    // Nor is the reading asked for when the kind is not known
    let (text, _, log) = convert(&[("GetHanjaType", E_FAIL.into())]);
    assert_eq!(text, "漢a자");
    assert!(!log.contains(&REST[1].to_owned()));
}

/// Gives large readings, and remembers where the text it got was.
#[implement(IHanjaDic)]
struct LargeDictionary(Rc<LargeReadings>);

#[derive(Default)]
struct LargeReadings {
    places: RefCell<BTreeSet<usize>>,
    result: Cell<i32>,
}

impl IHanjaDic_Impl for LargeDictionary_Impl {
    unsafe fn OpenMainDic(&self) -> HRESULT {
        HRESULT(S_OK)
    }
    unsafe fn CloseMainDic(&self) -> HRESULT {
        HRESULT(S_OK)
    }
    unsafe fn GetHanjaWords(&self, _hangul: *const u16, _hanja: *mut c_void, _found: *mut i16) -> HRESULT {
        HRESULT(E_NOTIMPL)
    }
    unsafe fn GetHanjaChars(&self, _hangul: u16, _hanja: *mut BSTR, _found: *mut i16) -> HRESULT {
        HRESULT(E_NOTIMPL)
    }
    unsafe fn HanjaToHangul(&self, hanja: *const u16, hangul: *mut BSTR) -> HRESULT {
        self.0.places.borrow_mut().insert(hanja.addr());
        unsafe { hangul.write(BSTR::from_wide(&vec![0xAC00; LARGE])) };
        HRESULT(self.0.result.get())
    }
    unsafe fn GetHanjaType(&self, _hanja: u16, kind: *mut i32) -> HRESULT {
        unsafe { kind.write(1) };
        HRESULT(S_OK)
    }
}

const LARGE: usize = 1 << 19;

impl system::System for LargeReadings {
    unsafe fn clsid_from_prog_id(&self, _name: PCWSTR, _class: *mut GUID) -> i32 {
        S_OK
    }
    unsafe fn co_create_instance(&self, _class: *const GUID, _outer: *mut c_void, _context: u32, _interface: *const GUID, object: *mut *mut c_void) -> i32 {
        unsafe { object.write(LARGE_READINGS.with_borrow(|readings| IHanjaDic::from(LargeDictionary(Rc::clone(readings))).into_raw())) };
        S_OK
    }
}

thread_local! {
    static LARGE_READINGS: RefCell<Rc<LargeReadings>> = RefCell::default();
}

/// The address space of this process that is not in use.
fn free_addresses() -> u64 {
    let mut status = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    assert_ne!(unsafe { GlobalMemoryStatusEx(&mut status) }, 0);
    status.ullAvailVirtual
}

/// Both the text that is passed and the text that comes back, also with an error.
#[test]
fn all_text_is_freed() {
    const CALLS: usize = 400;
    let readings = LARGE_READINGS.with_borrow(Rc::clone);
    system::replace_system(Some(Rc::clone(&readings) as Rc<dyn system::System>));
    let before = free_addresses();
    for result in [S_OK, E_FAIL] {
        readings.result.set(result);
        let mut text = vec![0x6F22; CALLS];
        assert_eq!(ImeHanjaDictionary.get_hangul_of_hanja(&mut text), result == S_OK);
    }
    system::replace_system(None);
    let used = before.saturating_sub(free_addresses());
    assert!(used < (CALLS * LARGE) as u64, "{used} bytes are still used");
    let places = readings.places.borrow().len();
    assert!(places < CALLS / 4, "{places} places for one character");
    assert_eq!(Rc::strong_count(&readings), 2);
}
