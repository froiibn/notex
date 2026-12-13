//! The editing engine behind the editor windows: the window class "Scintilla", and documents
//! that are filled before any window shows them.
//!
//! The engine is `sci`, the Rust port of Scintilla. The C++ engine that it replaced is
//! still there with the Cargo feature `cpp-engine`, for comparing the two.

use windows_sys::Win32::Foundation::HINSTANCE;

#[cfg(feature = "cpp-engine")]
pub(crate) use cpp::{register, DocumentLoader, OwnedDocument};
#[cfg(not(feature = "cpp-engine"))]
pub(crate) use rust::{register, DocumentLoader, OwnedDocument};

/// The status of `SCI_GETSTATUS` for `DocumentLoader::append`.
const STATUS_OK: i32 = 0;

#[cfg(not(feature = "cpp-engine"))]
mod rust {
    use std::rc::Rc;
    use std::sync::Arc;

    use super::{HINSTANCE, STATUS_OK};
    use crate::sci::document::{document_option, Document, DocumentRef, EndOfLine};
    use crate::sci::surface::set_platform;
    use crate::sci::win32::hanja::ImeHanjaDictionary;
    use crate::sci::win32::ole::OleDragAndDrop;
    use crate::sci::win32::platform::Win32Platform;
    use crate::sci::win32::scintilla_win::register_classes;
    use crate::sci::win32::scintilla_win::seam::{DragAndDrop, HanjaDictionary, PlatformServices, RenderTargets};
    use crate::sci::win32::surface_d2d::targets::WindowTargets;
    use crate::sci::win32::surfaces::{allocate_font, Win32Surfaces};
    use crate::sci::win32::SurfaceFactory;

    /// Everything of Windows that an editor window uses.
    struct Services;

    impl PlatformServices for Services {
        fn surfaces(&self) -> Rc<dyn SurfaceFactory> {
            Rc::new(Win32Surfaces)
        }
        fn render_targets(&self) -> Box<dyn RenderTargets> {
            Box::new(WindowTargets::default())
        }
        fn hanja_dictionary(&self) -> Rc<dyn HanjaDictionary> {
            Rc::new(ImeHanjaDictionary)
        }
        fn drag_and_drop(&self) -> Rc<dyn DragAndDrop> {
            Rc::new(OleDragAndDrop)
        }
    }

    pub(crate) fn register(instance: HINSTANCE) -> bool {
        set_platform(Arc::new(Win32Platform::new(Box::new(allocate_font))));
        register_classes(instance, Arc::new(Services))
    }

    /// A UTF-8 document that no window shows yet. It does not collect undo steps.
    pub(crate) struct DocumentLoader(DocumentRef);

    impl DocumentLoader {
        /// None when there is not enough memory for `capacity` bytes.
        pub(crate) fn new(capacity: isize, unstyled: bool) -> Option<Self> {
            let options = if unstyled { document_option::STYLES_NONE | document_option::TEXT_LARGE } else { document_option::DEFAULT };
            let mut document = DocumentRef::new(Document::new(options));
            document.allocate(capacity).ok()?;
            document.set_undo_collection(false);
            Some(Self(document))
        }

        /// The status, which is `STATUS_OK` or an error.
        pub(crate) fn append(&mut self, bytes: &[u8]) -> Result<(), i32> {
            match self.0.add_data(bytes) {
                STATUS_OK => Ok(()),
                status => Err(status),
            }
        }

        pub(crate) fn finish(mut self, eol: u8) -> Option<OwnedDocument> {
            self.0.eol_mode = EndOfLine(eol.into());
            self.0.set_undo_collection(true);
            self.0.delete_undo_history();
            self.0.set_save_point();
            Some(OwnedDocument(self.0))
        }
    }

    /// A reference to a document that is not given to an editor yet.
    pub(crate) struct OwnedDocument(DocumentRef);

    impl OwnedDocument {
        /// The document for `SCI_SETDOCPOINTER`, with the reference of the caller.
        pub(crate) fn into_raw(mut self) -> isize {
            let document = self.0.as_document_editable() as isize;
            std::mem::forget(self);
            document
        }
    }
}

#[cfg(feature = "cpp-engine")]
mod cpp {
    use std::ffi::{c_int, c_void};
    use std::ptr::NonNull;

    use super::{HINSTANCE, STATUS_OK};

    unsafe extern "C" {
        fn Scintilla_RegisterClasses(instance: HINSTANCE) -> c_int;
        fn notex_utf8_loader_create(capacity: isize, unstyled: bool) -> *mut c_void;
        fn notex_utf8_loader_append(loader: *mut c_void, bytes: *const u8, length: isize) -> i32;
        fn notex_utf8_loader_finish(loader: *mut c_void, eol: u8) -> *mut c_void;
        fn notex_utf8_loader_discard(loader: *mut c_void);
        fn notex_utf8_loaded_document_release(document: *mut c_void);
    }

    pub(crate) fn register(instance: HINSTANCE) -> bool {
        unsafe { Scintilla_RegisterClasses(instance) != 0 }
    }

    pub(crate) struct DocumentLoader(NonNull<c_void>);

    impl DocumentLoader {
        pub(crate) fn new(capacity: isize, unstyled: bool) -> Option<Self> {
            // SAFETY: the factory returns one owned loader reference or null.
            NonNull::new(unsafe { notex_utf8_loader_create(capacity, unstyled) }).map(Self)
        }

        pub(crate) fn append(&mut self, bytes: &[u8]) -> Result<(), i32> {
            // SAFETY: the loader and supplied bounded slice are live for the call.
            match unsafe { notex_utf8_loader_append(self.0.as_ptr(), bytes.as_ptr(), bytes.len() as isize) } {
                STATUS_OK => Ok(()),
                status => Err(status),
            }
        }

        pub(crate) fn finish(self, eol: u8) -> Option<OwnedDocument> {
            // SAFETY: the factory returned a live loader and all three EOLs are valid.
            let document = NonNull::new(unsafe { notex_utf8_loader_finish(self.0.as_ptr(), eol) })?;
            std::mem::forget(self);
            Some(OwnedDocument(document))
        }
    }

    impl Drop for DocumentLoader {
        fn drop(&mut self) {
            // SAFETY: this is the one owned loader reference unless finish transferred it.
            unsafe { notex_utf8_loader_discard(self.0.as_ptr()) };
        }
    }

    pub(crate) struct OwnedDocument(NonNull<c_void>);

    impl OwnedDocument {
        pub(crate) fn into_raw(self) -> isize {
            let document = self.0.as_ptr() as isize;
            std::mem::forget(self);
            document
        }
    }

    impl Drop for OwnedDocument {
        fn drop(&mut self) {
            // SAFETY: this is the one owned document reference unless into_raw transferred it.
            unsafe { notex_utf8_loaded_document_release(self.0.as_ptr()) };
        }
    }
}
