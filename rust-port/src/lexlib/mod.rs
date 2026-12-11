//! The lexer runtime in Rust: Lexilla's `lexlib` (document access, styling
//! context, word lists, options, substyles, lexer modules) and the `ILexer5`
//! object that Scintilla and plugins call. Lexers converted from the native
//! adapters build on it and register in [`registry`].
#![allow(
    dead_code,
    reason = "Lexilla's whole lexlib surface; parts serve lexers still being converted"
)]
pub mod accessor;
pub mod document;
pub mod lexer;
pub mod module;
pub mod option_set;
pub mod registry;
pub mod style_context;
pub mod sub_styles;
pub mod support;
pub mod word_list;
