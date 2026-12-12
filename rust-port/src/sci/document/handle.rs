// The counted reference a view holds to its document, and where that document may be
// reached from now.
// Part of the Rust port of Scintilla's Document.h: the original's views hold a plain
// `Document *` that they `AddRef` and `Release`.

//! A document tells its watchers about a change while it is changing: the watcher runs
//! inside a `&mut Document` method. The watcher is normally an editor, whose application
//! answers by sending more messages, and those reach the same document again. With one
//! plain pointer in each view that would be a second `&mut Document` made beside the one
//! in use. So all views of a document find it through a pointer they share. A watcher
//! that lets others use the document first calls `Document::enter`, which makes the
//! shared pointer one derived from the `&mut Document` the watcher was given. Everything
//! reached from there is then a reborrow of it, and the outer method goes on with its own
//! reference only after the watcher returned.

use std::cell::Cell;
use std::ops::{Deref, DerefMut};
use std::ptr;
use std::rc::Rc;

use super::interface::{editable_doc, IDocumentEditable};
use super::Document;

/// Where the views of a document find it. Null until the first `DocumentRef`.
#[derive(Default)]
pub(super) struct DocumentAccess(Cell<*mut Document>);

impl DocumentAccess {
    fn new() -> Self {
        Self(Cell::new(ptr::null_mut()))
    }
}

/// While it lives, views reach the document through the reference a watcher was given.
pub struct DocumentEntry {
    access: Rc<DocumentAccess>,
    outer: *mut Document,
}

impl Drop for DocumentEntry {
    fn drop(&mut self) {
        self.access.0.set(self.outer);
    }
}

impl Document {
    pub(super) fn new_access() -> Rc<DocumentAccess> {
        Rc::new(DocumentAccess::new())
    }

    /// Called by a watcher before anything that may use the document through its views.
    /// The watcher does not use its `&mut Document` again until the entry is dropped.
    pub fn enter(&mut self) -> DocumentEntry {
        let access = Rc::clone(&self.access);
        let outer = access.0.replace(ptr::from_mut(self));
        DocumentEntry { access, outer }
    }
}

/// A counted reference to a document (`AddRef` when made, `Release` when dropped).
///
/// It gives out `&mut Document`, so as with the original's pointer two of them can reach
/// the same document. The rule for its users: what is borrowed from a document is not
/// kept across a call that may change or style the document through another reference.
pub struct DocumentRef {
    access: Rc<DocumentAccess>,
}

impl DocumentRef {
    pub fn new(document: Box<Document>) -> Self {
        let document = Box::into_raw(document);
        // SAFETY: just made from a box, and released by the last reference.
        unsafe { Self::from_ptr(document) }
    }

    /// # Safety
    /// `document` points to a live document that came from a `DocumentRef` or from
    /// `Box::into_raw`.
    pub unsafe fn from_ptr(document: *mut Document) -> Self {
        // SAFETY: live by the caller's promise.
        let access = unsafe { Rc::clone(&(*document).access) };
        if access.0.get().is_null() {
            access.0.set(document);
        }
        let reference = Self { access };
        reference.ref_count.set(reference.ref_count.get() + 1);
        reference
    }

    /// The document behind what an application holds of it; `None` for null.
    ///
    /// # Safety
    /// `editable` is null or came from a document that is still there.
    pub unsafe fn from_editable(editable: *mut IDocumentEditable) -> Option<Self> {
        // SAFETY: the caller's promise.
        (!editable.is_null()).then(|| unsafe { Self::from_ptr(editable_doc(editable)) })
    }

    /// Takes back a reference that an application has. Does nothing for null.
    ///
    /// # Safety
    /// As for `from_editable`, and the application does not use its reference again.
    pub unsafe fn release_editable(editable: *mut IDocumentEditable) {
        if !editable.is_null() {
            // SAFETY: the caller's promise.
            unsafe { Document::release(editable_doc(editable)) };
        }
    }

    pub fn as_ptr(&self) -> *mut Document {
        self.access.0.get()
    }

    pub fn same(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.access, &other.access)
    }
}

impl Clone for DocumentRef {
    fn clone(&self) -> Self {
        self.ref_count.set(self.ref_count.get() + 1);
        Self { access: Rc::clone(&self.access) }
    }
}

impl Drop for DocumentRef {
    fn drop(&mut self) {
        // SAFETY: this reference was counted, so the document is live until here.
        unsafe { Document::release(self.as_ptr()) };
    }
}

impl Deref for DocumentRef {
    type Target = Document;
    fn deref(&self) -> &Document {
        // SAFETY: the count keeps the document alive, and the shared pointer is derived
        // from the innermost reference in use.
        unsafe { &*self.as_ptr() }
    }
}

impl DerefMut for DocumentRef {
    fn deref_mut(&mut self) -> &mut Document {
        // SAFETY: as for `deref`; see the rule on the type.
        unsafe { &mut *self.as_ptr() }
    }
}

/// Keeps the steps made while it lives in one undo group, when one is needed
/// (`UndoGroup`).
pub struct UndoGroup {
    document: Option<DocumentRef>,
}

impl UndoGroup {
    pub fn new(mut document: DocumentRef, group_needed: bool) -> Self {
        if group_needed {
            document.begin_undo_action(false);
        }
        Self { document: group_needed.then_some(document) }
    }

    /// Whether the steps are being grouped here (`Needed`).
    pub fn needed(&self) -> bool {
        self.document.is_some()
    }
}

impl Drop for UndoGroup {
    fn drop(&mut self) {
        if let Some(document) = &mut self.document {
            document.end_undo_action();
        }
    }
}
