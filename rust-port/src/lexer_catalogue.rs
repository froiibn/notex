//! Lexilla's catalogue, including its existing external C entry points.
use std::{
    ffi::{CStr, c_char, c_void},
    sync::{Mutex, MutexGuard, OnceLock},
};

type Factory = unsafe extern "C" fn() -> *mut c_void;

#[unsafe(no_mangle)]
extern "C" fn notex_lexer_catalogue_module_present(module: *const c_void) -> bool {
    !module.is_null()
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct Entry {
    identifier: i32,
    name: *const c_char,
    module: *const c_void,
    factory: Option<Factory>,
}

// Descriptors refer to immutable, process-lifetime native module metadata. The
// optional AddStaticLexerModule API retains the same lifetime contract.
unsafe impl Send for Entry {}

unsafe extern "C" {
    fn notex_lexer_catalogue_builtins(count: *mut usize) -> *const Entry;
    fn notex_lexer_catalogue_create(module: *const c_void) -> *mut c_void;
}

fn catalogue() -> MutexGuard<'static, Vec<Entry>> {
    static CATALOGUE: OnceLock<Mutex<Vec<Entry>>> = OnceLock::new();
    CATALOGUE
        .get_or_init(|| {
            let mut count = 0;
            let entries = unsafe { notex_lexer_catalogue_builtins(&mut count) };
            let entries = if count == 0 || entries.is_null() {
                Vec::new()
            } else {
                unsafe { std::slice::from_raw_parts(entries, count) }.to_vec()
            };
            Mutex::new(entries)
        })
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[unsafe(no_mangle)]
extern "system" fn GetLexerCount() -> i32 {
    catalogue().len() as i32
}

#[unsafe(no_mangle)]
unsafe extern "system" fn GetLexerName(index: u32, output: *mut c_char, capacity: i32) {
    if output.is_null() || capacity <= 0 {
        return;
    }
    unsafe {
        *output = 0;
    }
    let entry = catalogue().get(index as usize).copied();
    if let Some(entry) = entry.filter(|entry| !entry.name.is_null()) {
        let bytes = unsafe { CStr::from_ptr(entry.name) }.to_bytes_with_nul();
        // Match the original all-or-empty contract, never return a partial name.
        if bytes.len() <= capacity as usize {
            unsafe {
                std::ptr::copy_nonoverlapping(bytes.as_ptr().cast(), output, bytes.len());
            }
        }
    }
}

#[unsafe(no_mangle)]
extern "system" fn GetLexerFactory(index: u32) -> Option<Factory> {
    catalogue()
        .get(index as usize)
        .and_then(|entry| entry.factory)
}

#[unsafe(no_mangle)]
unsafe extern "system" fn CreateLexer(name: *const c_char) -> *mut c_void {
    if name.is_null() {
        return std::ptr::null_mut();
    }
    let name = unsafe { CStr::from_ptr(name) }.to_bytes();
    let entry = catalogue().iter().copied().find(|entry| {
        !entry.name.is_null() && unsafe { CStr::from_ptr(entry.name) }.to_bytes() == name
    });
    // Drop the catalogue guard before entering native constructors or factories.
    entry.map_or(std::ptr::null_mut(), |entry| unsafe {
        notex_lexer_catalogue_create(entry.module)
    })
}

#[unsafe(no_mangle)]
extern "system" fn LexerNameFromID(identifier: i32) -> *const c_char {
    catalogue()
        .iter()
        .find(|entry| entry.identifier == identifier)
        .map_or(std::ptr::null(), |entry| entry.name)
}

#[unsafe(no_mangle)]
extern "system" fn GetLibraryPropertyNames() -> *const c_char {
    c"".as_ptr()
}
#[unsafe(no_mangle)]
extern "system" fn SetLibraryProperty(_: *const c_char, _: *const c_char) {}
#[unsafe(no_mangle)]
extern "system" fn GetNameSpace() -> *const c_char {
    c"lexilla".as_ptr()
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_lexer_catalogue_add(entry: *const Entry) {
    if let Some(entry) = unsafe { entry.as_ref() }
        .copied()
        .filter(|entry| !entry.module.is_null())
    {
        catalogue().push(entry);
    }
}
