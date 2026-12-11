//! Lexilla's catalogue, including its existing external C entry points.
//! Every catalogue module is implemented in Rust; the build checks that
//! `engine/rust_lexer_modules.txt` covers the whole original catalogue.
use crate::lexlib::{
    module::{LexerFactory, LexerModule},
    registry,
};
use std::{
    ffi::{c_char, c_void},
    sync::OnceLock,
};

include!(concat!(env!("OUT_DIR"), "/notex_lexer_catalogue_order.rs"));

/// The modules in Lexilla's catalogue order.
fn catalogue() -> &'static [&'static LexerModule] {
    static CATALOGUE: OnceLock<Vec<&'static LexerModule>> = OnceLock::new();
    CATALOGUE.get_or_init(|| CATALOGUE_ORDER.iter().filter_map(|symbol| registry::find(symbol)).collect())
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
    if let Some(module) = catalogue().get(index as usize) {
        let bytes = module.name.to_bytes_with_nul();
        // Match the original all-or-empty contract, never return a partial name.
        if bytes.len() <= capacity as usize {
            unsafe {
                std::ptr::copy_nonoverlapping(bytes.as_ptr().cast(), output, bytes.len());
            }
        }
    }
}

#[unsafe(no_mangle)]
extern "system" fn GetLexerFactory(index: u32) -> Option<LexerFactory> {
    catalogue()
        .get(index as usize)
        .and_then(|module| module.factory())
}

#[unsafe(no_mangle)]
unsafe extern "system" fn CreateLexer(name: *const c_char) -> *mut c_void {
    if name.is_null() {
        return std::ptr::null_mut();
    }
    let name = unsafe { std::ffi::CStr::from_ptr(name) };
    catalogue()
        .iter()
        .find(|module| module.name == name)
        .map_or(std::ptr::null_mut(), |module| module.create())
}

#[unsafe(no_mangle)]
extern "system" fn LexerNameFromID(identifier: i32) -> *const c_char {
    catalogue()
        .iter()
        .find(|module| module.language == identifier)
        .map_or(std::ptr::null(), |module| module.name.as_ptr())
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
