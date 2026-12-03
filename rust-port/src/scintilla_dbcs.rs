// Scintilla's double-byte code-page rules and fold-map registry.
// Copyright 2017 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::{c_int, c_void};
use std::ptr::{self, NonNull};
use std::sync::Mutex;

const SHIFT_JIS: c_int = 932;
const GBK: c_int = 936;
const WANSUNG: c_int = 949;
const BIG5: c_int = 950;
const JOHAB: c_int = 1361;

#[unsafe(no_mangle)]
extern "C" fn notex_scintilla_dbcs_lead(page: c_int, byte: u8) -> bool {
    match page {
        SHIFT_JIS => matches!(byte, 0x81..=0x9f | 0xe0..=0xfc),
        GBK | WANSUNG | BIG5 => matches!(byte, 0x81..=0xfe),
        JOHAB => matches!(byte, 0x84..=0xd3 | 0xd8..=0xde | 0xe0..=0xf9),
        _ => false,
    }
}

#[unsafe(no_mangle)]
extern "C" fn notex_scintilla_dbcs_trail(page: c_int, byte: u8) -> bool {
    match page {
        SHIFT_JIS => matches!(byte, 0x40..=0x7e | 0x80..=0xfc),
        GBK => matches!(byte, 0x40..=0x7e | 0x80..=0xfe),
        WANSUNG => matches!(byte, b'A'..=b'Z' | b'a'..=b'z' | 0x81..=0xfe),
        BIG5 => matches!(byte, 0x40..=0x7e | 0xa1..=0xfe),
        JOHAB => matches!(byte, 0x31..=0x7e | 0x81..=0xfe),
        _ => false,
    }
}

#[unsafe(no_mangle)]
extern "C" fn notex_scintilla_dbcs_single(page: c_int, byte: c_int) -> bool {
    match page {
        SHIFT_JIS => matches!(byte, 0x80 | 0xa0..=0xdf | 0xfd..),
        GBK => byte == 0x80,
        _ => false,
    }
}

struct Entry {
    page: c_int,
    native_map: NonNull<c_void>,
}

// The registry transfers native ownership without dereferencing the map.
unsafe impl Send for Entry {}

type Registry = Mutex<Vec<Entry>>;

#[unsafe(no_mangle)]
extern "C" fn notex_scintilla_dbcs_registry() -> *mut Registry {
    Box::into_raw(Box::new(Mutex::new(Vec::new())))
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scintilla_dbcs_release(
    registry: *mut Registry,
    release: unsafe extern "C" fn(*mut c_void),
) {
    let registry = unsafe { Box::from_raw(registry) };
    for entry in registry
        .into_inner()
        .unwrap_or_else(|error| error.into_inner())
    {
        unsafe { release(entry.native_map.as_ptr()) };
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scintilla_dbcs_register(
    registry: *const Registry,
    page: c_int,
    map: *mut c_void,
) -> bool {
    let Some(native_map) = NonNull::new(map) else {
        return false;
    };
    let registry = unsafe { &*registry };
    let mut maps = registry.lock().unwrap_or_else(|error| error.into_inner());
    if maps.try_reserve(1).is_err() {
        return false;
    }
    maps.push(Entry { page, native_map });
    true
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scintilla_dbcs_lookup(
    registry: *const Registry,
    page: c_int,
) -> *const c_void {
    let registry = unsafe { &*registry };
    let maps = registry.lock().unwrap_or_else(|error| error.into_inner());
    maps.iter()
        .find(|entry| entry.page == page)
        .map_or(ptr::null(), |entry| entry.native_map.as_ptr())
}
