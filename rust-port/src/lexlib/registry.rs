//! Catalogue modules implemented in Rust, by the symbol Lexilla's catalogue
//! (`lexilla/src/Lexilla.cxx`) gives them. Generated from
//! `engine/rust_lexer_modules.txt`, which also leaves them out of the native
//! catalogue.
use super::module::LexerModule;

include!(concat!(env!("OUT_DIR"), "/notex_rust_lexer_registry.rs"));

pub fn find(symbol: &str) -> Option<&'static LexerModule> {
    MODULES
        .iter()
        .find(|(name, _)| *name == symbol)
        .map(|(_, module)| *module)
}
