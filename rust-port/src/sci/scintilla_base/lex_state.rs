// Rust port of `LexState` in Scintilla's ScintillaBase.cxx: what an application asks and
// tells the lexer of a document.
// Copyright 1998-2003 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

//! The lexer itself is in the document (`LexInterface`), which has it style text. The
//! original makes a subclass of that for these functions; here they work on a reference
//! to the document.
//!
//! A lexer is an `ILexer5` of the application or a plugin, so any code. Nothing of the
//! document is borrowed while it is called.

use std::ffi::{c_char, c_void};

use super::ScintillaBase;
use crate::lexlib::accessor::c_atoi;
use crate::lexlib::lexer::{ILexer5Vtbl, This};
use crate::sci::document::{lexer_table, DocumentRef, LexInterface};
use crate::sci::editor::params::c_text;
use crate::sci::scintilla_types::TypeProperty;
use crate::sci::Position;

/// Text of a lexer, copied as the lexer may change it later; `None` for null.
type LexerText = Option<Vec<u8>>;

/// The lexer may not expect null where the original would pass one on.
fn not_null(text: *const c_char) -> *const c_char {
    if text.is_null() { c"".as_ptr() } else { text }
}

/// # Safety
/// `text` is null or points to text up to a NUL.
unsafe fn copied(text: *const c_char) -> LexerText {
    // SAFETY: the caller's promise.
    (!text.is_null()).then(|| unsafe { c_text(text) }.to_vec())
}

pub(super) struct LexState {
    pdoc: DocumentRef,
    instance: *mut c_void,
}

impl ScintillaBase {
    /// `DocumentLexState`.
    pub(super) fn document_lex_state(&self) -> LexState {
        let mut pdoc = self.doc();
        if pdoc.get_lex_interface().is_none() {
            pdoc.set_lex_interface(Some(Box::new(LexInterface::new())));
        }
        let instance = pdoc.get_lex_interface().map_or(std::ptr::null_mut(), LexInterface::instance);
        LexState { pdoc, instance }
    }

    pub fn base_notify_style_to_needed(&self, end_style_needed: Position) {
        let lexer = self.document_lex_state();
        if lexer.use_container_lexing() {
            self.editor.base_notify_style_to_needed(end_style_needed);
            return;
        }
        let start_styling = lexer.pdoc.line_start_position(lexer.pdoc.get_end_styled());
        lexer.colourise(start_styling, end_style_needed);
    }
}

/// The parameters that are text come from messages: each is null or text up to a NUL.
impl LexState {
    /// The lexer and its functions.
    fn lexer(&self) -> Option<(This, &'static ILexer5Vtbl)> {
        // SAFETY: the document has the instance until it is given another, by a message. Calls
        // made here are over by then, unless the lexer sends that message itself.
        (!self.instance.is_null()).then(|| unsafe { (self.instance.cast(), lexer_table(self.instance)) })
    }

    fn modified_at(&self, first_modification: Position) {
        if first_modification >= 0 {
            self.pdoc.clone().modified_at(first_modification);
        }
    }

    pub fn use_container_lexing(&self) -> bool {
        self.instance.is_null()
    }

    /// Takes ownership of an `ILexer5`, or leaves styling to the container for null.
    pub fn set_instance(&self, instance: *mut c_void) {
        if let Some(pli) = self.pdoc.clone().get_lex_interface_mut() {
            pli.set_instance(instance);
        }
    }

    pub fn colourise(&self, start: Position, end: Position) {
        self.pdoc.colourise(start, end);
    }

    pub fn describe_word_list_sets(&self) -> LexerText {
        let (lexer, table) = self.lexer()?;
        unsafe { copied((table.describe_word_list_sets)(lexer)) }
    }

    pub fn set_word_list(&self, n: i32, wl: *const c_char) {
        if let Some((lexer, table)) = self.lexer() {
            self.modified_at(unsafe { (table.word_list_set)(lexer, n, not_null(wl)) });
        }
    }

    pub fn get_identifier(&self) -> i32 {
        self.lexer().map_or(0, |(lexer, table)| unsafe { (table.get_identifier)(lexer) })
    }

    pub fn get_name(&self) -> LexerText {
        let (lexer, table) = self.lexer()?;
        unsafe { copied((table.get_name)(lexer)) }
    }

    pub fn private_call(&self, operation: i32, pointer: *mut c_void) -> *mut c_void {
        self.lexer().map_or(std::ptr::null_mut(), |(lexer, table)| unsafe { (table.private_call)(lexer, operation, pointer) })
    }

    pub fn property_names(&self) -> LexerText {
        let (lexer, table) = self.lexer()?;
        unsafe { copied((table.property_names)(lexer)) }
    }

    pub fn property_type(&self, name: *const c_char) -> TypeProperty {
        self.lexer().map_or(TypeProperty::Boolean, |(lexer, table)| TypeProperty(unsafe { (table.property_type)(lexer, not_null(name)) }))
    }

    pub fn describe_property(&self, name: *const c_char) -> LexerText {
        let (lexer, table) = self.lexer()?;
        unsafe { copied((table.describe_property)(lexer, not_null(name))) }
    }

    pub fn prop_set(&self, key: *const c_char, val: *const c_char) {
        if let Some((lexer, table)) = self.lexer() {
            self.modified_at(unsafe { (table.property_set)(lexer, not_null(key), not_null(val)) });
        }
    }

    pub fn prop_get(&self, key: *const c_char) -> LexerText {
        let (lexer, table) = self.lexer()?;
        unsafe { copied((table.property_get)(lexer, not_null(key))) }
    }

    pub fn prop_get_int(&self, key: *const c_char, default_value: i32) -> i32 {
        self.prop_get(key).filter(|value| !value.is_empty()).map_or(default_value, |value| c_atoi(&value))
    }

    pub fn line_end_types_supported(&self) -> i32 {
        self.lexer().map_or(0, |(lexer, table)| unsafe { (table.line_end_types_supported)(lexer) })
    }

    pub fn allocate_sub_styles(&self, style_base: i32, number_styles: i32) -> i32 {
        self.lexer().map_or(-1, |(lexer, table)| unsafe { (table.allocate_sub_styles)(lexer, style_base, number_styles) })
    }

    pub fn sub_styles_start(&self, style_base: i32) -> i32 {
        self.lexer().map_or(-1, |(lexer, table)| unsafe { (table.sub_styles_start)(lexer, style_base) })
    }

    pub fn sub_styles_length(&self, style_base: i32) -> i32 {
        self.lexer().map_or(0, |(lexer, table)| unsafe { (table.sub_styles_length)(lexer, style_base) })
    }

    pub fn style_from_sub_style(&self, sub_style: i32) -> i32 {
        self.lexer().map_or(0, |(lexer, table)| unsafe { (table.style_from_sub_style)(lexer, sub_style) })
    }

    pub fn primary_style_from_style(&self, style: i32) -> i32 {
        self.lexer().map_or(0, |(lexer, table)| unsafe { (table.primary_style_from_style)(lexer, style) })
    }

    pub fn free_sub_styles(&self) {
        if let Some((lexer, table)) = self.lexer() {
            unsafe { (table.free_sub_styles)(lexer) };
        }
    }

    pub fn set_identifiers(&self, style: i32, identifiers: *const c_char) {
        if let Some((lexer, table)) = self.lexer() {
            // Null takes the identifiers of the style away
            unsafe { (table.set_identifiers)(lexer, style, identifiers) };
            self.modified_at(0);
        }
    }

    pub fn distance_to_secondary_styles(&self) -> i32 {
        self.lexer().map_or(0, |(lexer, table)| unsafe { (table.distance_to_secondary_styles)(lexer) })
    }

    pub fn get_sub_style_bases(&self) -> LexerText {
        let (lexer, table) = self.lexer()?;
        unsafe { copied((table.get_sub_style_bases)(lexer)) }
    }

    pub fn named_styles(&self) -> i32 {
        self.lexer().map_or(-1, |(lexer, table)| unsafe { (table.named_styles)(lexer) })
    }

    pub fn name_of_style(&self, style: i32) -> LexerText {
        let (lexer, table) = self.lexer()?;
        unsafe { copied((table.name_of_style)(lexer, style)) }
    }

    pub fn tags_of_style(&self, style: i32) -> LexerText {
        let (lexer, table) = self.lexer()?;
        unsafe { copied((table.tags_of_style)(lexer, style)) }
    }

    pub fn description_of_style(&self, style: i32) -> LexerText {
        let (lexer, table) = self.lexer()?;
        unsafe { copied((table.description_of_style)(lexer, style)) }
    }
}
