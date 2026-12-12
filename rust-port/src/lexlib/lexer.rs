//! The `ILexer5` interface implemented in Rust.
//!
//! Scintilla, plugins (`NPPM_CREATELEXER`) and external callers receive a
//! pointer to [`LexerObject`]; its first field is the vtable of `ILexer5` in
//! `ILexer.h` declaration order (`ILexer4` methods, then `ILexer5` additions),
//! with no destructor entry. Entries use the unwinding system ABI so a native
//! exception raised by the document can pass back to the native caller.
use super::document::{IDocument, Position};
use std::ffi::{CStr, c_char, c_void};

pub const LV_RELEASE5: i32 = 3;
pub const SC_LINE_END_TYPE_DEFAULT: i32 = 0;
pub const SCLEX_AUTOMATIC: i32 = 1000;
/// `KEYWORDSET_MAX` as the build defines it (Notepad++'s `Scintilla.h`: 30).
pub const KEYWORDSET_MAX: usize = 30;

/// Lexilla's `LexicalClass`.
pub struct LexicalClass {
    pub value: i32,
    pub name: &'static CStr,
    pub tags: &'static CStr,
    pub description: &'static CStr,
}

impl LexicalClass {
    pub const fn new(value: i32, name: &'static CStr, tags: &'static CStr, description: &'static CStr) -> Self {
        Self { value, name, tags, description }
    }
}

/// Behavior of one lexer instance. Defaults match Lexilla's `DefaultLexer`.
pub trait Lexer {
    fn version(&self) -> i32 {
        LV_RELEASE5
    }
    fn property_names(&mut self) -> *const c_char {
        c"".as_ptr()
    }
    fn property_type(&mut self, _name: &[u8]) -> i32 {
        super::option_set::SC_TYPE_BOOLEAN
    }
    fn describe_property(&mut self, _name: &[u8]) -> *const c_char {
        c"".as_ptr()
    }
    fn property_set(&mut self, _key: &[u8], _value: &[u8]) -> Position {
        -1
    }
    fn describe_word_list_sets(&mut self) -> *const c_char {
        c"".as_ptr()
    }
    fn word_list_set(&mut self, _n: i32, _list: &[u8]) -> Position {
        -1
    }
    fn lex(&mut self, start: usize, length: Position, init_style: i32, document: *mut IDocument);
    fn fold(&mut self, _start: usize, _length: Position, _init_style: i32, _document: *mut IDocument) {}
    fn private_call(&mut self, _operation: i32, _pointer: *mut c_void) -> *mut c_void {
        std::ptr::null_mut()
    }
    fn line_end_types_supported(&mut self) -> i32 {
        SC_LINE_END_TYPE_DEFAULT
    }
    fn allocate_sub_styles(&mut self, _style_base: i32, _number_styles: i32) -> i32 {
        -1
    }
    fn sub_styles_start(&mut self, _style_base: i32) -> i32 {
        -1
    }
    fn sub_styles_length(&mut self, _style_base: i32) -> i32 {
        0
    }
    fn style_from_sub_style(&mut self, sub_style: i32) -> i32 {
        sub_style
    }
    fn primary_style_from_style(&mut self, style: i32) -> i32 {
        style
    }
    fn free_sub_styles(&mut self) {}
    fn set_identifiers(&mut self, _style: i32, _identifiers: Option<&[u8]>) {}
    fn distance_to_secondary_styles(&mut self) -> i32 {
        0
    }
    fn get_sub_style_bases(&mut self) -> *const c_char {
        c"".as_ptr()
    }
    /// The lexical classes `NamedStyles` and the style descriptions report.
    fn lexical_classes(&self) -> &'static [LexicalClass] {
        &[]
    }
    fn named_styles(&mut self) -> i32 {
        self.lexical_classes().len() as i32
    }
    fn name_of_style(&mut self, style: i32) -> *const c_char {
        class_text(self.lexical_classes(), self.named_styles(), style, |class| class.name)
    }
    fn tags_of_style(&mut self, style: i32) -> *const c_char {
        class_text(self.lexical_classes(), self.named_styles(), style, |class| class.tags)
    }
    fn description_of_style(&mut self, style: i32) -> *const c_char {
        class_text(self.lexical_classes(), self.named_styles(), style, |class| class.description)
    }
    fn get_name(&mut self) -> *const c_char;
    fn get_identifier(&mut self) -> i32;
    fn property_get(&mut self, _key: &[u8]) -> *const c_char {
        std::ptr::null()
    }
}

fn class_text(
    classes: &'static [LexicalClass],
    named: i32,
    style: i32,
    text: fn(&LexicalClass) -> &'static CStr,
) -> *const c_char {
    if style < named
        && let Some(class) = usize::try_from(style).ok().and_then(|index| classes.get(index))
    {
        return text(class).as_ptr();
    }
    c"".as_ptr()
}

pub(crate) type This = *mut LexerObject;

/// The functions of any `ILexer5`, so also those of one that is not made here: the
/// object is passed as it was received.
#[repr(C)]
pub struct ILexer5Vtbl {
    pub(crate) version: unsafe extern "system-unwind" fn(This) -> i32,
    pub(crate) release: unsafe extern "system-unwind" fn(This),
    pub(crate) property_names: unsafe extern "system-unwind" fn(This) -> *const c_char,
    pub(crate) property_type: unsafe extern "system-unwind" fn(This, *const c_char) -> i32,
    pub(crate) describe_property: unsafe extern "system-unwind" fn(This, *const c_char) -> *const c_char,
    pub(crate) property_set: unsafe extern "system-unwind" fn(This, *const c_char, *const c_char) -> Position,
    pub(crate) describe_word_list_sets: unsafe extern "system-unwind" fn(This) -> *const c_char,
    pub(crate) word_list_set: unsafe extern "system-unwind" fn(This, i32, *const c_char) -> Position,
    pub(crate) lex: unsafe extern "system-unwind" fn(This, usize, Position, i32, *mut IDocument),
    pub(crate) fold: unsafe extern "system-unwind" fn(This, usize, Position, i32, *mut IDocument),
    pub(crate) private_call: unsafe extern "system-unwind" fn(This, i32, *mut c_void) -> *mut c_void,
    pub(crate) line_end_types_supported: unsafe extern "system-unwind" fn(This) -> i32,
    pub(crate) allocate_sub_styles: unsafe extern "system-unwind" fn(This, i32, i32) -> i32,
    pub(crate) sub_styles_start: unsafe extern "system-unwind" fn(This, i32) -> i32,
    pub(crate) sub_styles_length: unsafe extern "system-unwind" fn(This, i32) -> i32,
    pub(crate) style_from_sub_style: unsafe extern "system-unwind" fn(This, i32) -> i32,
    pub(crate) primary_style_from_style: unsafe extern "system-unwind" fn(This, i32) -> i32,
    pub(crate) free_sub_styles: unsafe extern "system-unwind" fn(This),
    pub(crate) set_identifiers: unsafe extern "system-unwind" fn(This, i32, *const c_char),
    pub(crate) distance_to_secondary_styles: unsafe extern "system-unwind" fn(This) -> i32,
    pub(crate) get_sub_style_bases: unsafe extern "system-unwind" fn(This) -> *const c_char,
    pub(crate) named_styles: unsafe extern "system-unwind" fn(This) -> i32,
    pub(crate) name_of_style: unsafe extern "system-unwind" fn(This, i32) -> *const c_char,
    pub(crate) tags_of_style: unsafe extern "system-unwind" fn(This, i32) -> *const c_char,
    pub(crate) description_of_style: unsafe extern "system-unwind" fn(This, i32) -> *const c_char,
    pub(crate) get_name: unsafe extern "system-unwind" fn(This) -> *const c_char,
    pub(crate) get_identifier: unsafe extern "system-unwind" fn(This) -> i32,
    pub(crate) property_get: unsafe extern "system-unwind" fn(This, *const c_char) -> *const c_char,
}

/// A Rust lexer as native callers see it: an `ILexer5` object.
#[repr(C)]
pub struct LexerObject {
    vtbl: &'static ILexer5Vtbl,
    lexer: Box<dyn Lexer>,
}

/// Hands a lexer to a native caller as an `ILexer5 *`. The caller releases it
/// through `Release`.
pub fn into_raw(lexer: Box<dyn Lexer>) -> *mut c_void {
    Box::into_raw(Box::new(LexerObject {
        vtbl: &VTABLE,
        lexer,
    }))
    .cast()
}

/// Whether `pointer` is an `ILexer5` created by [`into_raw`].
///
/// # Safety
/// `pointer` must be null or point to an `ILexer5` object.
pub unsafe fn is_rust_lexer(pointer: *const c_void) -> bool {
    !pointer.is_null() && std::ptr::eq(unsafe { *pointer.cast::<*const ILexer5Vtbl>() }, &VTABLE)
}

unsafe fn text<'a>(pointer: *const c_char) -> &'a [u8] {
    if pointer.is_null() {
        &[]
    } else {
        unsafe { CStr::from_ptr(pointer) }.to_bytes()
    }
}

#[inline]
unsafe fn lexer<'a>(this: This) -> &'a mut dyn Lexer {
    unsafe { &mut *(*this).lexer }
}

static VTABLE: ILexer5Vtbl = {
    unsafe extern "system-unwind" fn version(this: This) -> i32 {
        unsafe { lexer(this) }.version()
    }
    unsafe extern "system-unwind" fn release(this: This) {
        drop(unsafe { Box::from_raw(this) });
    }
    unsafe extern "system-unwind" fn property_names(this: This) -> *const c_char {
        unsafe { lexer(this) }.property_names()
    }
    unsafe extern "system-unwind" fn property_type(this: This, name: *const c_char) -> i32 {
        unsafe { lexer(this).property_type(text(name)) }
    }
    unsafe extern "system-unwind" fn describe_property(this: This, name: *const c_char) -> *const c_char {
        unsafe { lexer(this).describe_property(text(name)) }
    }
    unsafe extern "system-unwind" fn property_set(
        this: This,
        key: *const c_char,
        value: *const c_char,
    ) -> Position {
        unsafe { lexer(this).property_set(text(key), text(value)) }
    }
    unsafe extern "system-unwind" fn describe_word_list_sets(this: This) -> *const c_char {
        unsafe { lexer(this) }.describe_word_list_sets()
    }
    unsafe extern "system-unwind" fn word_list_set(this: This, n: i32, list: *const c_char) -> Position {
        unsafe { lexer(this).word_list_set(n, text(list)) }
    }
    unsafe extern "system-unwind" fn lex(
        this: This,
        start: usize,
        length: Position,
        init_style: i32,
        document: *mut IDocument,
    ) {
        unsafe { lexer(this) }.lex(start, length, init_style, document)
    }
    unsafe extern "system-unwind" fn fold(
        this: This,
        start: usize,
        length: Position,
        init_style: i32,
        document: *mut IDocument,
    ) {
        unsafe { lexer(this) }.fold(start, length, init_style, document)
    }
    unsafe extern "system-unwind" fn private_call(this: This, operation: i32, pointer: *mut c_void) -> *mut c_void {
        unsafe { lexer(this) }.private_call(operation, pointer)
    }
    unsafe extern "system-unwind" fn line_end_types_supported(this: This) -> i32 {
        unsafe { lexer(this) }.line_end_types_supported()
    }
    unsafe extern "system-unwind" fn allocate_sub_styles(this: This, base: i32, count: i32) -> i32 {
        unsafe { lexer(this) }.allocate_sub_styles(base, count)
    }
    unsafe extern "system-unwind" fn sub_styles_start(this: This, base: i32) -> i32 {
        unsafe { lexer(this) }.sub_styles_start(base)
    }
    unsafe extern "system-unwind" fn sub_styles_length(this: This, base: i32) -> i32 {
        unsafe { lexer(this) }.sub_styles_length(base)
    }
    unsafe extern "system-unwind" fn style_from_sub_style(this: This, style: i32) -> i32 {
        unsafe { lexer(this) }.style_from_sub_style(style)
    }
    unsafe extern "system-unwind" fn primary_style_from_style(this: This, style: i32) -> i32 {
        unsafe { lexer(this) }.primary_style_from_style(style)
    }
    unsafe extern "system-unwind" fn free_sub_styles(this: This) {
        unsafe { lexer(this) }.free_sub_styles()
    }
    unsafe extern "system-unwind" fn set_identifiers(this: This, style: i32, identifiers: *const c_char) {
        let identifiers = (!identifiers.is_null()).then(|| unsafe { text(identifiers) });
        unsafe { lexer(this) }.set_identifiers(style, identifiers)
    }
    unsafe extern "system-unwind" fn distance_to_secondary_styles(this: This) -> i32 {
        unsafe { lexer(this) }.distance_to_secondary_styles()
    }
    unsafe extern "system-unwind" fn get_sub_style_bases(this: This) -> *const c_char {
        unsafe { lexer(this) }.get_sub_style_bases()
    }
    unsafe extern "system-unwind" fn named_styles(this: This) -> i32 {
        unsafe { lexer(this) }.named_styles()
    }
    unsafe extern "system-unwind" fn name_of_style(this: This, style: i32) -> *const c_char {
        unsafe { lexer(this) }.name_of_style(style)
    }
    unsafe extern "system-unwind" fn tags_of_style(this: This, style: i32) -> *const c_char {
        unsafe { lexer(this) }.tags_of_style(style)
    }
    unsafe extern "system-unwind" fn description_of_style(this: This, style: i32) -> *const c_char {
        unsafe { lexer(this) }.description_of_style(style)
    }
    unsafe extern "system-unwind" fn get_name(this: This) -> *const c_char {
        unsafe { lexer(this) }.get_name()
    }
    unsafe extern "system-unwind" fn get_identifier(this: This) -> i32 {
        unsafe { lexer(this) }.get_identifier()
    }
    unsafe extern "system-unwind" fn property_get(this: This, key: *const c_char) -> *const c_char {
        unsafe { lexer(this).property_get(text(key)) }
    }
    ILexer5Vtbl {
        version,
        release,
        property_names,
        property_type,
        describe_property,
        property_set,
        describe_word_list_sets,
        word_list_set,
        lex,
        fold,
        private_call,
        line_end_types_supported,
        allocate_sub_styles,
        sub_styles_start,
        sub_styles_length,
        style_from_sub_style,
        primary_style_from_style,
        free_sub_styles,
        set_identifiers,
        distance_to_secondary_styles,
        get_sub_style_bases,
        named_styles,
        name_of_style,
        tags_of_style,
        description_of_style,
        get_name,
        get_identifier,
        property_get,
    }
};
