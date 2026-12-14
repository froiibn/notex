// Rust port of the COM classes of Scintilla's ScintillaWin.cxx for OLE drag and drop.
// Copyright 1998-2003 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

//! OLE drag and drop for `scintilla_win::seam::DragAndDrop`: the interfaces that OLE calls.
//! What they answer is in `scintilla_win::drag_drop`.
//!
//! The classes `DropSource`, `DataObject` and `DropTarget` of the original are parts of the
//! window that pass everything on to it, and each gives the interfaces of the others. Here
//! they are one object, `WindowObject`, of which OLE gets a new one for each registration
//! and each drag. It has a weak reference to the window.
//!
//! Differences from the original:
//!
//! - References are counted. The original always says 1, and whoever still holds one of its
//!   interfaces when the window is gone calls into freed memory. Here the methods then fail
//!   with `CO_E_OBJNOTCONNECTED`, and nothing can be dropped.
//! - A null address gives `E_POINTER` where the original would read or write there. Only
//!   `IEnumFORMATETC::Clone` still needs the address of its result.
//! - `QueryInterface` also knows `IInspectable`, which the windows crate adds to every object.
//! - Data in another kind of medium than was asked for is released and refused with
//!   `DV_E_TYMED`. The original takes any handle or interface for memory with text.
//! - A panic while the window answers becomes `E_FAIL` and the status of the editor, as any
//!   exception does in the original, also for the methods that do not catch them there.

#![allow(non_snake_case, reason = "the names of COM methods")]

#[cfg(test)]
pub(crate) mod tests;

use std::cell::RefCell;
use std::ffi::c_void;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;
use std::rc::{Rc, Weak};

use windows::Win32::Foundation::POINTL;
use windows::Win32::System::Com::{self, IDataObject, IEnumFORMATETC, IEnumFORMATETC_Impl};
use windows::Win32::System::Ole::{IDropSource, IDropSource_Impl, IDropTarget, IDropTarget_Impl, DROPEFFECT, DROPEFFECT_NONE};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows_core::{implement, interface, ComObject, IUnknown, IUnknown_Vtbl, Interface, Ref, Result, BOOL, HRESULT};
use windows_sys::Win32::Foundation::{self, CO_E_OBJNOTCONNECTED, DV_E_TYMED, E_FAIL, E_NOTIMPL, E_POINTER, HWND, S_FALSE, S_OK};
use windows_sys::Win32::System::Com::{FORMATETC, STGMEDIUM, TYMED_HGLOBAL, TYMED_NULL};
use windows_sys::Win32::System::Ole::ReleaseStgMedium;

use super::scintilla_win::seam::{DragAndDrop, DroppedData};
use super::scintilla_win::{canonical_format, give_feedback, query_continue_drag, system, FormatEnumerator, ScintillaWin};
use crate::sci::document::Status;

/// `IDataObject` with the addresses that its methods get. What the windows crate makes for
/// its own declaration writes results without a look at the address, and does not clear
/// that of `EnumFormatEtc` after a failure, which COM wants and the original does.
#[interface("0000010e-0000-0000-c000-000000000046")]
unsafe trait IDraggedData: IUnknown {
    fn GetData(&self, format: *const FORMATETC, medium: *mut STGMEDIUM) -> HRESULT;
    fn GetDataHere(&self, format: *const FORMATETC, medium: *mut STGMEDIUM) -> HRESULT;
    fn QueryGetData(&self, format: *const FORMATETC) -> HRESULT;
    fn GetCanonicalFormatEtc(&self, format: *const FORMATETC, canonical: *mut FORMATETC) -> HRESULT;
    fn SetData(&self, format: *const FORMATETC, medium: *const STGMEDIUM, release: BOOL) -> HRESULT;
    fn EnumFormatEtc(&self, direction: u32, formats: *mut *mut c_void) -> HRESULT;
    fn DAdvise(&self, format: *const FORMATETC, flags: u32, sink: *mut c_void, connection: *mut u32) -> HRESULT;
    fn DUnadvise(&self, connection: u32) -> HRESULT;
    fn EnumDAdvise(&self, connections: *mut *mut c_void) -> HRESULT;
}

/// What OLE holds of a window. Not agile, as the window belongs to its thread.
#[implement(IDropTarget, IDropSource, IDraggedData, Agile = false)]
struct WindowObject {
    window: Weak<ScintillaWin>,
}

impl WindowObject {
    fn new(window: &Rc<ScintillaWin>) -> ComObject<Self> {
        ComObject::new(Self { window: Rc::downgrade(window) })
    }

    /// The window's answer to something that is dragged over it.
    fn answer_drag(&self, effect: *mut DROPEFFECT, answer: impl FnOnce(&ScintillaWin, &mut u32) -> i32) -> Result<()> {
        if effect.is_null() {
            return HRESULT(E_POINTER).ok();
        }
        let Some(window) = self.window.upgrade() else {
            unsafe { effect.write(DROPEFFECT_NONE) };
            return HRESULT(CO_E_OBJNOTCONNECTED).ok();
        };
        // Not borrowed from OLE, as the window may call the application
        let mut chosen = unsafe { effect.read() }.0;
        let result = guard(&window, || answer(&window, &mut chosen));
        unsafe { effect.write(DROPEFFECT(chosen)) };
        result.ok()
    }
}

/// Nothing may unwind into OLE.
fn guard(window: &ScintillaWin, answer: impl FnOnce() -> i32) -> HRESULT {
    HRESULT(catch_unwind(AssertUnwindSafe(answer)).unwrap_or_else(|_| {
        window.base.error_status.set(Status::FAILURE);
        E_FAIL
    }))
}

const fn point(pt: &POINTL) -> Foundation::POINTL {
    Foundation::POINTL { x: pt.x, y: pt.y }
}

fn dropped(data: Option<&IDataObject>) -> Option<&dyn DroppedData> {
    data.map(|data| data as &dyn DroppedData)
}

impl IDropTarget_Impl for WindowObject_Impl {
    fn DragEnter(&self, data: Ref<IDataObject>, keys: MODIFIERKEYS_FLAGS, _pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        self.answer_drag(effect, |window, effect| window.drag_enter(dropped(data.as_ref()), keys.0, effect))
    }

    fn DragOver(&self, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        self.answer_drag(effect, |window, effect| window.drag_over(keys.0, point(pt), effect))
    }

    fn DragLeave(&self) -> Result<()> {
        self.window.upgrade().map_or(HRESULT(CO_E_OBJNOTCONNECTED), |window| guard(&window, || window.drag_leave())).ok()
    }

    fn Drop(&self, data: Ref<IDataObject>, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        self.answer_drag(effect, |window, effect| window.drop_data(dropped(data.as_ref()), keys.0, point(pt), effect))
    }
}

impl IDropSource_Impl for WindowObject_Impl {
    fn QueryContinueDrag(&self, escape_pressed: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        HRESULT(query_continue_drag(escape_pressed.as_bool(), keys.0))
    }

    fn GiveFeedback(&self, effect: DROPEFFECT) -> HRESULT {
        HRESULT(give_feedback(effect.0))
    }
}

impl IDraggedData_Impl for WindowObject_Impl {
    unsafe fn GetData(&self, format: *const FORMATETC, medium: *mut STGMEDIUM) -> HRESULT {
        // SAFETY: the caller's addresses are null or valid, here and below.
        let Some(format) = (unsafe { format.as_ref() }).filter(|_| !medium.is_null()) else {
            return HRESULT(E_POINTER);
        };
        let Some(window) = self.window.upgrade() else {
            return HRESULT(CO_E_OBJNOTCONNECTED);
        };
        guard(&window, || match window.get_data(format) {
            Ok(data) => {
                // The caller owns it now
                unsafe { medium.write(data) };
                S_OK
            }
            Err(error) => error,
        })
    }

    unsafe fn GetDataHere(&self, _format: *const FORMATETC, _medium: *mut STGMEDIUM) -> HRESULT {
        HRESULT(E_NOTIMPL)
    }

    unsafe fn QueryGetData(&self, format: *const FORMATETC) -> HRESULT {
        let Some(format) = (unsafe { format.as_ref() }) else {
            return HRESULT(E_POINTER);
        };
        self.window.upgrade().map_or(HRESULT(CO_E_OBJNOTCONNECTED), |window| guard(&window, || window.query_get_data(format)))
    }

    unsafe fn GetCanonicalFormatEtc(&self, _format: *const FORMATETC, canonical: *mut FORMATETC) -> HRESULT {
        if canonical.is_null() {
            return HRESULT(E_POINTER);
        }
        unsafe { canonical.write(canonical_format()) };
        HRESULT(S_OK)
    }

    unsafe fn SetData(&self, _format: *const FORMATETC, _medium: *const STGMEDIUM, _release: BOOL) -> HRESULT {
        HRESULT(E_FAIL)
    }

    unsafe fn EnumFormatEtc(&self, direction: u32, formats: *mut *mut c_void) -> HRESULT {
        if formats.is_null() {
            return HRESULT(E_POINTER);
        }
        let (result, enumerator) = match FormatEnumerator::of_data_object(direction) {
            Ok(state) => (S_OK, IEnumFORMATETC::from(FormatObject(RefCell::new(state))).into_raw()),
            Err(error) => (error, ptr::null_mut()),
        };
        unsafe { formats.write(enumerator) };
        HRESULT(result)
    }

    unsafe fn DAdvise(&self, _format: *const FORMATETC, _flags: u32, _sink: *mut c_void, _connection: *mut u32) -> HRESULT {
        HRESULT(E_FAIL)
    }

    unsafe fn DUnadvise(&self, _connection: u32) -> HRESULT {
        HRESULT(E_FAIL)
    }

    unsafe fn EnumDAdvise(&self, _connections: *mut *mut c_void) -> HRESULT {
        HRESULT(E_FAIL)
    }
}

/// `FormatEnumerator` as an object.
#[implement(IEnumFORMATETC, Agile = false)]
struct FormatObject(RefCell<FormatEnumerator>);

impl IEnumFORMATETC_Impl for FormatObject_Impl {
    fn Next(&self, count: u32, formats: *mut Com::FORMATETC, fetched: *mut u32) -> HRESULT {
        if formats.is_null() {
            return HRESULT(E_POINTER);
        }
        let next = self.0.borrow_mut().next(count);
        // SAFETY: the caller has room for `count` formats, and wants their number or not.
        unsafe {
            ptr::copy_nonoverlapping(next.as_ptr(), formats.cast(), next.len());
            if !fetched.is_null() {
                fetched.write(next.len() as u32);
            }
        }
        HRESULT(if next.is_empty() { S_FALSE } else { S_OK })
    }

    fn Skip(&self, count: u32) -> Result<()> {
        self.0.borrow_mut().skip(count);
        Ok(())
    }

    fn Reset(&self) -> Result<()> {
        self.0.borrow_mut().position = 0;
        Ok(())
    }

    fn Clone(&self) -> Result<IEnumFORMATETC> {
        Ok(FormatObject(self.0.clone()).into())
    }
}

impl DroppedData for IDataObject {
    fn query_get_data(&self, format: &FORMATETC) -> i32 {
        unsafe { self.QueryGetData(ptr::from_ref(format).cast()) }.0
    }

    fn get_data(&self, format: &FORMATETC) -> std::result::Result<STGMEDIUM, i32> {
        let medium = unsafe { self.GetData(ptr::from_ref(format).cast()) }.map_err(|error| error.code().0)?;
        // SAFETY: the same structure. It has no destructor here or there, so this is a move.
        let mut medium = unsafe { std::mem::transmute::<Com::STGMEDIUM, STGMEDIUM>(medium) };
        // Without a kind it may still be memory whose owner forgot to say so
        if medium.tymed != TYMED_HGLOBAL as u32 && medium.tymed != TYMED_NULL as u32 {
            unsafe { ReleaseStgMedium(&mut medium) };
            return Err(DV_E_TYMED);
        }
        Ok(medium)
    }
}

/// OLE of the system.
pub struct OleDragAndDrop;

impl DragAndDrop for OleDragAndDrop {
    fn initialise(&self) -> bool {
        unsafe { system::ole_initialize(ptr::null()) >= 0 }
    }

    fn uninitialise(&self) {
        unsafe { system::ole_uninitialize() };
    }

    fn register(&self, hwnd: HWND, window: &Rc<ScintillaWin>) {
        // OLE counts a reference of its own until it is revoked
        let target: IDropTarget = WindowObject::new(window).into_interface();
        unsafe { system::register_drag_drop(hwnd, target.as_raw()) };
    }

    fn revoke(&self, hwnd: HWND) {
        unsafe { system::revoke_drag_drop(hwnd) };
    }

    fn do_drag_drop(&self, window: &Rc<ScintillaWin>, allowed_effects: u32) -> (i32, u32) {
        let object = WindowObject::new(window);
        let data = object.as_interface::<IDraggedData>();
        let source = object.as_interface::<IDropSource>();
        let mut effect = DROPEFFECT_NONE.0;
        let result = unsafe { system::do_drag_drop(data.as_raw(), source.as_raw(), allowed_effects, &mut effect) };
        (result, effect)
    }
}
