//! Lexilla's catalogue, including its existing external C entry points.
//! Every catalogue module is implemented in Rust; the build checks that
//! `engine/rust_lexer_modules.txt` covers the whole original catalogue.
use crate::lexlib::{
    module::LexerModule,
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
