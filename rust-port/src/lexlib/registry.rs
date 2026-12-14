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

/// The symbol of the module with this lexer name.
#[cfg(test)]
pub fn symbol(name: &str) -> Option<&'static str> {
    MODULES.iter().find(|(_, module)| module.name.to_bytes() == name.as_bytes()).map(|(symbol, _)| *symbol)
}
