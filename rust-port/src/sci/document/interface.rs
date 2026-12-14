// Rust port of the interfaces Scintilla's Document implements (`IDocument` from
// ILexer.h, `ILoader` and `IDocumentEditable` from ILoader.h) and of `LexInterface`
// from Document.h/.cxx.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// The tables have the layout of the C++ virtual tables, so a lexer written against
// `ILexer5`, in Rust (`crate::lexlib`) or C++, can style a Rust document. Each method
// finds the document from the interface pointer, which is a field of the
// `#[repr(C)]` document.

use std::ffi::{c_char, c_void};
use std::mem::offset_of;
use std::ptr;

use super::{Document, DocumentRef};
use crate::lexlib::document::{IDocument, IDocumentVtbl};
use crate::lexlib::lexer::ILexer5Vtbl;
use crate::sci::cell_buffer::LineEndType;
use crate::sci::Position;

/// `dvRelease4`: the `IDocument` version.
pub const DV_RELEASE4: i32 = 2;
/// `deRelease0`: the `IDocumentEditable` version.
pub const DE_RELEASE0: i32 = 0;

#[repr(C)]
pub struct ILoaderVtbl {
    pub release: unsafe extern "system-unwind" fn(*mut ILoader) -> i32,
    pub add_data: unsafe extern "system-unwind" fn(*mut ILoader, *const c_char, Position) -> i32,
    pub convert_to_document: unsafe extern "system-unwind" fn(*mut ILoader) -> *mut c_void,
}

#[repr(C)]
pub struct ILoader {
    pub vtbl: *const ILoaderVtbl,
}

#[repr(C)]
pub struct IDocumentEditableVtbl {
    pub de_version: unsafe extern "system-unwind" fn(*const IDocumentEditable) -> i32,
    pub add_ref: unsafe extern "system-unwind" fn(*mut IDocumentEditable) -> i32,
    pub release: unsafe extern "system-unwind" fn(*mut IDocumentEditable) -> i32,
}

#[repr(C)]
pub struct IDocumentEditable {
    pub vtbl: *const IDocumentEditableVtbl,
}

/// # Safety
/// `instance` is a live `ILexer5`.
pub(in crate::sci) unsafe fn lexer_table(instance: *mut c_void) -> &'static ILexer5Vtbl {
    unsafe { &**instance.cast::<*const ILexer5Vtbl>() }
}

/// # Safety
/// `instance` is a live `ILexer5` that nothing uses any more.
unsafe fn release(instance: *mut c_void) {
    unsafe { (lexer_table(instance).release)(instance.cast()) };
}

/// The connection from a document to its lexer: an owned `ILexer5` instance.
/// Without an instance the container styles the document.
pub struct LexInterface {
    instance: *mut c_void,
    /// Prevent reentrance
    performing_style: bool,
    /// Lexers that were replaced while one of them was styling. The original releases
    /// them at once, and goes on styling with a lexer that is not there.
    replaced: Vec<*mut c_void>,
}

impl Default for LexInterface {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for LexInterface {
    fn drop(&mut self) {
        self.set_instance(ptr::null_mut());
    }
}

impl LexInterface {
    pub fn new() -> Self {
        Self { instance: ptr::null_mut(), performing_style: false, replaced: Vec::new() }
    }

    /// Takes ownership of an `ILexer5` (or null), releasing the previous one. Nothing
    /// changes when that is the same one, which the original releases and keeps using.
    pub fn set_instance(&mut self, instance: *mut c_void) {
        let previous = std::mem::replace(&mut self.instance, instance);
        if previous.is_null() || previous == instance {
            return;
        }
        if self.performing_style {
            self.replaced.push(previous);
        } else {
            // SAFETY: the instance was handed over as a live ILexer5 and is released once.
            unsafe { release(previous) };
        }
    }

    pub fn instance(&self) -> *mut c_void {
        self.instance
    }

    /// What the lexer says, so any number.
    pub fn line_end_types_supported(&self) -> LineEndType {
        if self.instance.is_null() {
            return LineEndType::Default;
        }
        // SAFETY: a live ILexer5.
        LineEndType(unsafe { (lexer_table(self.instance).line_end_types_supported)(self.instance.cast()) })
    }

    pub fn use_container_lexing(&self) -> bool {
        self.instance.is_null()
    }
}

/// `LexInterface::Colourise` for the lexer of `this`. Only text that is there is styled,
/// where the original passes any range on to the lexer, which then reads and styles
/// outside the document.
///
/// # Safety
/// `this` points to a live document that is reached only through this pointer (and the
/// `IDocument` pointer derived from it) until the call returns.
pub(super) unsafe fn colourise(this: *mut Document, start: Position, end: Position) {
    unsafe {
        let Some(pli) = (*this).pli.as_deref_mut() else {
            return;
        };
        if pli.instance.is_null() || pli.performing_style {
            return;
        }
        // Protect against reentrance, which may occur, for example, when
        // fold points are discovered while performing styling and the folding
        // code looks for child lines which may trigger styling.
        pli.performing_style = true;
        let instance = pli.instance;

        let length_doc = (*this).length();
        let start = start.clamp(0, length_doc);
        let end = if end == -1 { length_doc } else { end.min(length_doc) };
        let len = end - start;

        let mut style_start = 0;
        if start > 0 {
            style_start = i32::from((*this).style_at(start - 1) as i8);
        }

        if len > 0 {
            let idocument = ptr::addr_of_mut!((*this).idocument);
            let table = lexer_table(instance);
            (table.lex)(instance.cast(), start as usize, len, style_start, idocument);
            (table.fold)(instance.cast(), start as usize, len, style_start, idocument);
        }

        if let Some(pli) = (*this).pli.as_deref_mut() {
            pli.performing_style = false;
            let replaced = std::mem::take(&mut pli.replaced);
            for lexer in replaced {
                release(lexer);
            }
        }
    }
}

impl DocumentRef {
    /// Has the document's lexer, if there is one, style and fold a range of the text, to
    /// the end for -1 (`LexInterface::Colourise`).
    pub fn colourise(&self, start: Position, end: Position) {
        // SAFETY: this reference keeps the document until the lexer is done.
        unsafe { colourise(self.as_ptr(), start, end) };
    }
}

impl Document {
    /// The document as an `IDocument *` for a lexer.
    pub fn as_idocument(&mut self) -> *mut IDocument {
        ptr::addr_of_mut!(self.idocument)
    }

    /// The document as an `ILoader *`.
    pub fn as_iloader(&mut self) -> *mut ILoader {
        ptr::addr_of_mut!(self.iloader)
    }

    /// `AsDocumentEditable` / `ConvertToDocument`.
    pub fn as_document_editable(&mut self) -> *mut IDocumentEditable {
        ptr::addr_of_mut!(self.ieditable)
    }
}

/// # Safety
/// `pointer` is the interface field at `offset` of a live document.
unsafe fn document_from<'a, T>(pointer: *const T, offset: usize) -> &'a mut Document {
    unsafe { &mut *pointer.cast::<u8>().cast_mut().sub(offset).cast::<Document>() }
}

unsafe fn doc<'a>(this: *const IDocument) -> &'a mut Document {
    unsafe { document_from(this, offset_of!(Document, idocument)) }
}

unsafe extern "system-unwind" fn version(this: *const IDocument) -> i32 {
    unsafe { doc(this).version() }
}
unsafe extern "system-unwind" fn set_error_status(this: *mut IDocument, status: i32) {
    unsafe { doc(this).set_error_status(status) }
}
unsafe extern "system-unwind" fn length(this: *const IDocument) -> Position {
    unsafe { doc(this).length() }
}
unsafe extern "system-unwind" fn get_char_range(this: *const IDocument, buffer: *mut c_char, position: Position, length_retrieve: Position) {
    let Ok(count) = usize::try_from(length_retrieve) else {
        return;
    };
    if count == 0 || buffer.is_null() {
        return;
    }
    unsafe {
        let buffer = std::slice::from_raw_parts_mut(buffer.cast::<u8>(), count);
        doc(this).get_char_range(buffer, position);
    }
}
unsafe extern "system-unwind" fn style_at(this: *const IDocument, position: Position) -> c_char {
    unsafe { doc(this).style_at(position) as c_char }
}
unsafe extern "system-unwind" fn line_from_position(this: *const IDocument, position: Position) -> Position {
    unsafe { doc(this).line_from_position(position) }
}
unsafe extern "system-unwind" fn line_start(this: *const IDocument, line: Position) -> Position {
    unsafe { doc(this).line_start(line) }
}
unsafe extern "system-unwind" fn get_level(this: *const IDocument, line: Position) -> i32 {
    unsafe { doc(this).get_level(line) }
}
unsafe extern "system-unwind" fn set_level(this: *mut IDocument, line: Position, level: i32) -> i32 {
    unsafe { doc(this).set_level(line, level) }
}
unsafe extern "system-unwind" fn get_line_state(this: *const IDocument, line: Position) -> i32 {
    unsafe { doc(this).get_line_state(line) }
}
unsafe extern "system-unwind" fn set_line_state(this: *mut IDocument, line: Position, state: i32) -> i32 {
    unsafe { doc(this).set_line_state(line, state) }
}
unsafe extern "system-unwind" fn start_styling(this: *mut IDocument, position: Position) {
    unsafe { doc(this).start_styling(position) }
}
unsafe extern "system-unwind" fn set_style_for(this: *mut IDocument, length: Position, style: c_char) -> bool {
    unsafe { doc(this).set_style_for(length, style as u8) }
}
unsafe extern "system-unwind" fn set_styles(this: *mut IDocument, length: Position, styles: *const c_char) -> bool {
    unsafe {
        let styles = match usize::try_from(length) {
            Ok(count) if count > 0 && !styles.is_null() => std::slice::from_raw_parts(styles.cast::<u8>(), count),
            _ => &[],
        };
        doc(this).set_styles(length, styles)
    }
}
unsafe extern "system-unwind" fn decoration_set_current_indicator(this: *mut IDocument, indicator: i32) {
    unsafe { doc(this).decoration_set_current_indicator(indicator) }
}
unsafe extern "system-unwind" fn decoration_fill_range(this: *mut IDocument, position: Position, value: i32, fill_length: Position) {
    unsafe { doc(this).decoration_fill_range(position, value, fill_length) }
}
unsafe extern "system-unwind" fn change_lexer_state(this: *mut IDocument, start: Position, end: Position) {
    unsafe { doc(this).change_lexer_state(start, end) }
}
unsafe extern "system-unwind" fn code_page(this: *const IDocument) -> i32 {
    unsafe { doc(this).code_page() }
}
unsafe extern "system-unwind" fn is_dbcs_lead_byte(this: *const IDocument, ch: c_char) -> bool {
    unsafe { doc(this).is_dbcs_lead_byte(ch as u8) }
}
unsafe extern "system-unwind" fn buffer_pointer(this: *mut IDocument) -> *const c_char {
    unsafe { doc(this).buffer_pointer().as_ptr().cast() }
}
unsafe extern "system-unwind" fn get_line_indentation(this: *mut IDocument, line: Position) -> i32 {
    unsafe { doc(this).get_line_indentation(line) }
}
unsafe extern "system-unwind" fn line_end(this: *const IDocument, line: Position) -> Position {
    unsafe { doc(this).line_end(line) }
}
unsafe extern "system-unwind" fn get_relative_position(this: *const IDocument, position_start: Position, character_offset: Position) -> Position {
    unsafe { doc(this).get_relative_position(position_start, character_offset) }
}
unsafe extern "system-unwind" fn get_character_and_width(this: *const IDocument, position: Position, width: *mut Position) -> i32 {
    unsafe {
        let (character, bytes) = doc(this).get_character_and_width(position);
        if !width.is_null() {
            *width = bytes;
        }
        character
    }
}

pub(super) static IDOCUMENT_VTBL: IDocumentVtbl = IDocumentVtbl {
    version,
    set_error_status,
    length,
    get_char_range,
    style_at,
    line_from_position,
    line_start,
    get_level,
    set_level,
    get_line_state,
    set_line_state,
    start_styling,
    set_style_for,
    set_styles,
    decoration_set_current_indicator,
    decoration_fill_range,
    change_lexer_state,
    code_page,
    is_dbcs_lead_byte,
    buffer_pointer,
    get_line_indentation,
    line_end,
    get_relative_position,
    get_character_and_width,
};

unsafe fn loader_doc(this: *mut ILoader) -> *mut Document {
    unsafe { this.cast::<u8>().sub(offset_of!(Document, iloader)).cast::<Document>() }
}

unsafe extern "system-unwind" fn loader_release(this: *mut ILoader) -> i32 {
    unsafe { Document::release(loader_doc(this)) }
}
unsafe extern "system-unwind" fn loader_add_data(this: *mut ILoader, data: *const c_char, length: Position) -> i32 {
    unsafe {
        let data = match usize::try_from(length) {
            Ok(count) if count > 0 && !data.is_null() => std::slice::from_raw_parts(data.cast::<u8>(), count),
            _ => &[],
        };
        (*loader_doc(this)).add_data(data)
    }
}
unsafe extern "system-unwind" fn loader_convert_to_document(this: *mut ILoader) -> *mut c_void {
    unsafe { (*loader_doc(this)).as_document_editable().cast() }
}

pub(super) static ILOADER_VTBL: ILoaderVtbl =
    ILoaderVtbl { release: loader_release, add_data: loader_add_data, convert_to_document: loader_convert_to_document };

pub(super) unsafe fn editable_doc(this: *const IDocumentEditable) -> *mut Document {
    unsafe { this.cast::<u8>().cast_mut().sub(offset_of!(Document, ieditable)).cast::<Document>() }
}

unsafe extern "system-unwind" fn editable_de_version(this: *const IDocumentEditable) -> i32 {
    unsafe { (*editable_doc(this)).de_version() }
}
unsafe extern "system-unwind" fn editable_add_ref(this: *mut IDocumentEditable) -> i32 {
    unsafe { (*editable_doc(this)).add_ref() }
}
unsafe extern "system-unwind" fn editable_release(this: *mut IDocumentEditable) -> i32 {
    unsafe { Document::release(editable_doc(this)) }
}

pub(super) static IDOCUMENT_EDITABLE_VTBL: IDocumentEditableVtbl =
    IDocumentEditableVtbl { de_version: editable_de_version, add_ref: editable_add_ref, release: editable_release };
