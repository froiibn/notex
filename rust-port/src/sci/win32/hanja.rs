// Rust port of Scintilla's HanjaDic.cxx and HanjaDic.h: Korean Hanja Dictionary.
// Copyright 2015 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

//! Convert Korean Hanja to Hangul with the dictionary that the Korean input method installs
//! as a COM class, for `scintilla_win::seam::HanjaDictionary`.
//!
//! Differences from the original:
//!
//! - A Hanja for which the dictionary succeeds without any text stays. The original makes
//!   it a NUL when the text is empty and reads a null address when there is none.
//! - A dictionary that cannot be opened is released before the next one is created, not
//!   after that.

#![allow(non_snake_case, reason = "the names of COM methods")]

#[cfg(test)]
mod tests;

use std::ffi::c_void;
use std::ptr;

use windows_core::{interface, IUnknown, IUnknown_Vtbl, Interface, BSTR, HRESULT};
use windows_sys::core::{w, GUID, PCWSTR};
use windows_sys::Win32::System::Com::CLSCTX_INPROC_SERVER;

use super::scintilla_win::seam::HanjaDictionary;
use super::scintilla_win::system;

/// `HANJA_UNKNOWN` of `HANJA_TYPE`: not a Hanja.
pub const HANJA_UNKNOWN: i32 = 0;

/// The dictionary, up to the last method that is called here. Twenty more follow, among
/// them two pairs with one name each, which not every compiler puts in the same order.
#[interface("ad75f3ac-18cd-48c6-a27d-f1e9a7dce432")]
pub unsafe trait IHanjaDic: IUnknown {
    pub fn OpenMainDic(&self) -> HRESULT;
    pub fn CloseMainDic(&self) -> HRESULT;
    pub fn GetHanjaWords(&self, hangul: *const u16, hanja: *mut c_void, found: *mut i16) -> HRESULT;
    pub fn GetHanjaChars(&self, hangul: u16, hanja: *mut BSTR, found: *mut i16) -> HRESULT;
    /// `hanja` is a BSTR of the caller's, and so is the result.
    pub fn HanjaToHangul(&self, hanja: *const u16, hangul: *mut BSTR) -> HRESULT;
    /// `kind` is a `HANJA_TYPE`.
    pub fn GetHanjaType(&self, hanja: u16, kind: *mut i32) -> HRESULT;
}

/// `HanjaDic`: a dictionary that is open until it is dropped.
struct OpenDictionary(IHanjaDic);

impl OpenDictionary {
    /// `OpenHanjaDic`.
    fn open(prog_id: PCWSTR) -> Option<Self> {
        let mut class = GUID::from_u128(0);
        let mut instance = ptr::null_mut();
        // SAFETY: the instance is null or has the interface that was asked for, and is ours.
        unsafe {
            if system::clsid_from_prog_id(prog_id, &mut class) < 0
                || system::co_create_instance(&class, ptr::null_mut(), CLSCTX_INPROC_SERVER, ptr::from_ref(&IHanjaDic::IID).cast(), &mut instance) < 0
                || instance.is_null()
            {
                return None;
            }
            let dictionary = IHanjaDic::from_raw(instance);
            dictionary.OpenMainDic().is_ok().then(|| Self(dictionary))
        }
    }

    /// `IsHanja`.
    fn is_hanja(&self, character: u16) -> bool {
        let mut kind = HANJA_UNKNOWN;
        unsafe { self.0.GetHanjaType(character, &mut kind) }.is_ok() && kind > HANJA_UNKNOWN
    }

    /// `HanjaToHangul`: the reading of a Hanja.
    fn hangul_of(&self, hanja: u16) -> Option<u16> {
        let hanja = BSTR::from_wide(&[hanja]);
        let mut hangul = BSTR::new();
        // Also after a failure there may be a result to free
        let result = unsafe { self.0.HanjaToHangul(hanja.as_ptr(), &mut hangul) };
        if result.is_ok() { hangul.first().copied() } else { None }
    }
}

impl Drop for OpenDictionary {
    fn drop(&mut self) {
        let _ = unsafe { self.0.CloseMainDic() };
    }
}

/// The dictionary of whichever Korean input method is installed.
pub struct ImeHanjaDictionary;

impl HanjaDictionary for ImeHanjaDictionary {
    fn get_hangul_of_hanja(&self, text: &mut Vec<u16>) -> bool {
        // Hanja linked to different notes in Hangul have different codes,
        // so current character based conversion is enough.
        // great thanks for BLUEnLIVE.
        let Some(dictionary) = [w!("imkrhjd.hanjadic"), w!("mshjdic.hanjadic")].into_iter().find_map(OpenDictionary::open) else {
            return false;
        };
        let mut changed = false;
        for character in text {
            // Pass hanja only!
            if dictionary.is_hanja(*character) && let Some(hangul) = dictionary.hangul_of(*character) {
                *character = hangul;
                changed = true;
            }
        }
        changed
    }
}
