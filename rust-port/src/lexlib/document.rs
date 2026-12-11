//! Calls into Scintilla's `IDocument` interface, which the editor passes to
//! every lexer. The layout is the public lexer ABI in `ILexer.h`; it must not
//! change. Calls may unwind a native exception from the document, so every
//! entry uses the unwinding form of the system calling convention.
use std::ffi::c_char;

pub type Position = isize;

#[repr(C)]
pub struct IDocumentVtbl {
    pub version: unsafe extern "system-unwind" fn(*const IDocument) -> i32,
    pub set_error_status: unsafe extern "system-unwind" fn(*mut IDocument, i32),
    pub length: unsafe extern "system-unwind" fn(*const IDocument) -> Position,
    pub get_char_range:
        unsafe extern "system-unwind" fn(*const IDocument, *mut c_char, Position, Position),
    pub style_at: unsafe extern "system-unwind" fn(*const IDocument, Position) -> c_char,
    pub line_from_position: unsafe extern "system-unwind" fn(*const IDocument, Position) -> Position,
    pub line_start: unsafe extern "system-unwind" fn(*const IDocument, Position) -> Position,
    pub get_level: unsafe extern "system-unwind" fn(*const IDocument, Position) -> i32,
    pub set_level: unsafe extern "system-unwind" fn(*mut IDocument, Position, i32) -> i32,
    pub get_line_state: unsafe extern "system-unwind" fn(*const IDocument, Position) -> i32,
    pub set_line_state: unsafe extern "system-unwind" fn(*mut IDocument, Position, i32) -> i32,
    pub start_styling: unsafe extern "system-unwind" fn(*mut IDocument, Position),
    pub set_style_for: unsafe extern "system-unwind" fn(*mut IDocument, Position, c_char) -> bool,
    pub set_styles:
        unsafe extern "system-unwind" fn(*mut IDocument, Position, *const c_char) -> bool,
    pub decoration_set_current_indicator: unsafe extern "system-unwind" fn(*mut IDocument, i32),
    pub decoration_fill_range:
        unsafe extern "system-unwind" fn(*mut IDocument, Position, i32, Position),
    pub change_lexer_state: unsafe extern "system-unwind" fn(*mut IDocument, Position, Position),
    pub code_page: unsafe extern "system-unwind" fn(*const IDocument) -> i32,
    pub is_dbcs_lead_byte: unsafe extern "system-unwind" fn(*const IDocument, c_char) -> bool,
    pub buffer_pointer: unsafe extern "system-unwind" fn(*mut IDocument) -> *const c_char,
    pub get_line_indentation: unsafe extern "system-unwind" fn(*mut IDocument, Position) -> i32,
    pub line_end: unsafe extern "system-unwind" fn(*const IDocument, Position) -> Position,
    pub get_relative_position:
        unsafe extern "system-unwind" fn(*const IDocument, Position, Position) -> Position,
    pub get_character_and_width:
        unsafe extern "system-unwind" fn(*const IDocument, Position, *mut Position) -> i32,
}

/// The object a document pointer refers to: a pointer to its vtable.
#[repr(C)]
pub struct IDocument {
    pub vtbl: *const IDocumentVtbl,
}

/// A document pointer received from the editor for the duration of one call.
#[derive(Clone, Copy)]
pub struct Document(pub *mut IDocument);

impl Document {
    #[inline]
    fn table(self) -> &'static IDocumentVtbl {
        unsafe { &*(*self.0).vtbl }
    }
    pub fn version(self) -> i32 {
        unsafe { (self.table().version)(self.0) }
    }
    pub fn set_error_status(self, status: i32) {
        unsafe { (self.table().set_error_status)(self.0, status) }
    }
    pub fn length(self) -> Position {
        unsafe { (self.table().length)(self.0) }
    }
    /// # Safety
    /// `buffer` must have room for `length` bytes.
    pub unsafe fn get_char_range(self, buffer: *mut u8, position: Position, length: Position) {
        unsafe { (self.table().get_char_range)(self.0, buffer.cast(), position, length) }
    }
    pub fn style_at(self, position: Position) -> c_char {
        unsafe { (self.table().style_at)(self.0, position) }
    }
    pub fn line_from_position(self, position: Position) -> Position {
        unsafe { (self.table().line_from_position)(self.0, position) }
    }
    pub fn line_start(self, line: Position) -> Position {
        unsafe { (self.table().line_start)(self.0, line) }
    }
    pub fn get_level(self, line: Position) -> i32 {
        unsafe { (self.table().get_level)(self.0, line) }
    }
    pub fn set_level(self, line: Position, level: i32) -> i32 {
        unsafe { (self.table().set_level)(self.0, line, level) }
    }
    pub fn get_line_state(self, line: Position) -> i32 {
        unsafe { (self.table().get_line_state)(self.0, line) }
    }
    pub fn set_line_state(self, line: Position, state: i32) -> i32 {
        unsafe { (self.table().set_line_state)(self.0, line, state) }
    }
    pub fn start_styling(self, position: Position) {
        unsafe { (self.table().start_styling)(self.0, position) }
    }
    pub fn set_style_for(self, length: Position, style: u8) -> bool {
        unsafe { (self.table().set_style_for)(self.0, length, style as c_char) }
    }
    /// # Safety
    /// `styles` must hold `length` bytes.
    pub unsafe fn set_styles(self, length: Position, styles: *const u8) -> bool {
        unsafe { (self.table().set_styles)(self.0, length, styles.cast()) }
    }
    pub fn decoration_set_current_indicator(self, indicator: i32) {
        unsafe { (self.table().decoration_set_current_indicator)(self.0, indicator) }
    }
    pub fn decoration_fill_range(self, position: Position, value: i32, length: Position) {
        unsafe { (self.table().decoration_fill_range)(self.0, position, value, length) }
    }
    pub fn change_lexer_state(self, start: Position, end: Position) {
        unsafe { (self.table().change_lexer_state)(self.0, start, end) }
    }
    pub fn code_page(self) -> i32 {
        unsafe { (self.table().code_page)(self.0) }
    }
    pub fn is_dbcs_lead_byte(self, ch: u8) -> bool {
        unsafe { (self.table().is_dbcs_lead_byte)(self.0, ch as c_char) }
    }
    pub fn buffer_pointer(self) -> *const u8 {
        unsafe { (self.table().buffer_pointer)(self.0).cast() }
    }
    pub fn get_line_indentation(self, line: Position) -> i32 {
        unsafe { (self.table().get_line_indentation)(self.0, line) }
    }
    pub fn line_end(self, line: Position) -> Position {
        unsafe { (self.table().line_end)(self.0, line) }
    }
    pub fn get_relative_position(self, start: Position, offset: Position) -> Position {
        unsafe { (self.table().get_relative_position)(self.0, start, offset) }
    }
    /// Returns the character and stores its byte width when `width` is not null.
    pub fn get_character_and_width(self, position: Position, width: *mut Position) -> i32 {
        unsafe { (self.table().get_character_and_width)(self.0, position, width) }
    }
}
