//! The Hanja dictionary (`src/sci/win32/hanja.rs`) against the original HanjaDic.cxx. Both
//! use the COM class of `scintilla_win::test_support`, which answers each call as a script
//! says, with errors as well, and whose log must be the same. Then both use the dictionary
//! of the Korean input method where Windows has it, which only reads its own files.
//!
//! Not compared: a success without any text, for which the original reads a null address,
//! and a negative kind of character, for which the type of the original's enumeration is up
//! to the compiler.

use windows_core::Interface;
use windows_sys::Win32::Foundation::{E_FAIL, S_OK};

use super::super::sci_view_oracle_reference::Rng;
use super::*;
use crate::sci::win32::hanja::{IHanjaDic, IHanjaDic_Vtbl, ImeHanjaDictionary};
use crate::sci::win32::scintilla_win::seam::HanjaDictionary;

unsafe extern "C" {
    fn notex_win_oracle_get_hangul_of_hanja(text: *mut u16, length: usize) -> i32;
    fn notex_win_oracle_hanja_methods(places: *mut usize, iid: *mut windows_core::GUID) -> usize;
}

fn convert(side: Side, text: &[u16]) -> (Vec<u16>, bool) {
    let mut text = text.to_vec();
    let changed = match side {
        Side::Original => unsafe { notex_win_oracle_get_hangul_of_hanja(text.as_mut_ptr(), text.len()) != 0 },
        Side::Port => ImeHanjaDictionary.get_hangul_of_hanja(&mut text),
    };
    (text, changed)
}

/// The result and the log, with what the dictionary answers.
fn run_script(side: Side, text: &[u16], answers: &[(&'static str, i64)]) -> (Vec<u16>, bool, Vec<String>) {
    let session = start_session();
    session.answers.replace(answers.to_vec());
    let (text, changed) = convert(side, text);
    assert_eq!(session.live_dictionaries.get(), 0, "{side:?}");
    let log = session.take_log();
    end_session();
    (text, changed, log)
}

/// The methods of the port are where the original calls them.
#[test]
fn the_dictionary_has_the_methods_of_the_original() {
    let mut places = [0; 40];
    let mut iid = windows_core::GUID::default();
    let count = unsafe { notex_win_oracle_hanja_methods(places.as_mut_ptr(), &mut iid) };
    assert_eq!(iid, IHanjaDic::IID);
    // After those of IUnknown. Visual C++ turns the two pairs with one name each around.
    let mut expected: [usize; 27] = std::array::from_fn(|i| i + 3);
    if cfg!(target_env = "msvc") {
        expected.swap(23, 24);
        expected.swap(25, 26);
    }
    assert_eq!(places[..count], expected);
    let offsets = [
        std::mem::offset_of!(IHanjaDic_Vtbl, OpenMainDic),
        std::mem::offset_of!(IHanjaDic_Vtbl, CloseMainDic),
        std::mem::offset_of!(IHanjaDic_Vtbl, GetHanjaWords),
        std::mem::offset_of!(IHanjaDic_Vtbl, GetHanjaChars),
        std::mem::offset_of!(IHanjaDic_Vtbl, HanjaToHangul),
        std::mem::offset_of!(IHanjaDic_Vtbl, GetHanjaType),
    ];
    assert_eq!(offsets.map(|offset| offset / size_of::<usize>()), places[..6]);
}

#[test]
fn conversion_matches_original() {
    const ERRORS: [i64; 4] = [E_FAIL as i64, 0x8007_000E_u32 as i32 as i64, 0x8004_0154_u32 as i32 as i64, i32::MIN as i64];
    const CALLS: [&str; 7] = [
        "CLSIDFromProgID imkrhjd.hanjadic",
        "CLSIDFromProgID mshjdic.hanjadic",
        "CoCreateInstance",
        "OpenMainDic",
        "CloseMainDic",
        "GetHanjaType",
        "HanjaToHangul",
    ];
    let mut converted = 0;
    let mut failed = 0;
    for seed in 0..20_000 {
        let mut rng = Rng::new(seed);
        let text: Vec<u16> = (0..rng.below(12)).map(|_| [0x6F22, 0x5B57, 0x6F22, 0xAC00, 0x61, 0xD83D, 0, rng.next() as u16][rng.below(8)]).collect();
        let answers: Vec<_> = (0..rng.below(5))
            .map(|_| {
                let call = CALLS[rng.below(CALLS.len())];
                let success = match call {
                    // Without an object
                    "CoCreateInstance" => 1,
                    // Of another kind, and S_FALSE
                    "GetHanjaType" => rng.range(1, 3),
                    _ => 1,
                };
                (call, if rng.chance(70) { ERRORS[rng.below(ERRORS.len())] } else { success })
            })
            .collect();
        let original = run_script(Side::Original, &text, &answers);
        let port = run_script(Side::Port, &text, &answers);
        assert_eq!(port, original, "{seed}: {text:x?} {answers:?}");
        converted += usize::from(original.1);
        failed += usize::from(!original.2.contains(&"CloseMainDic".to_owned()));
    }
    assert!(converted > 5000 && failed > 300, "{converted} {failed}");
}

/// What `hanja.rs` says about empty text.
#[test]
fn only_the_original_makes_a_nul_of_empty_text() {
    const EMPTY: i64 = 2;
    let run = |side| run_script(side, &[0x6F22, 0x5B57], &[("HanjaToHangul", EMPTY)]);
    let (original, port) = (run(Side::Original), run(Side::Port));
    assert_eq!(original.0, [0, 0xC790]);
    assert_eq!(port.0, [0x6F22, 0xC790]);
    assert_eq!(original.2, port.2);
}

/// The dictionary of Windows, if this PC has it: every UTF-16 unit.
#[test]
fn the_installed_dictionary_gives_the_same() {
    std::thread::spawn(|| {
        system::replace_system(None);
        assert!(unsafe { system::ole_initialize(ptr::null()) } >= S_OK);
        let text: Vec<u16> = (0..=u16::MAX).collect();
        let original = convert(Side::Original, &text);
        let port = convert(Side::Port, &text);
        assert!(original == port);
        let changed = text.iter().zip(&port.0).filter(|(before, after)| before != after).count();
        println!("the installed dictionary reads {changed} characters");
        if port.1 {
            // U+6F22 U+5B57 are read as U+D55C U+C790
            assert_eq!((port.0[0x6F22], port.0[0x5B57]), (0xD55C, 0xC790));
            assert!(changed > 4000);
        }
        unsafe { system::ole_uninitialize() };
    })
    .join()
    .unwrap();
}
