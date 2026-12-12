//! Dragging text out of the editor and dropping text into it: what the methods of
//! `IDropSource`, `IDataObject`, `IEnumFORMATETC` and `IDropTarget` answer. The vtables and
//! the counting of references are left to the implementation of `seam::DragAndDrop`.
//!
//! Methods of these interfaces that are not here only fail: `GetDataHere` with
//! `E_NOTIMPL`, and `SetData`, `DAdvise`, `DUnadvise` and `EnumDAdvise` with `E_FAIL`.

use windows_sys::core::HRESULT;
use windows_sys::Win32::Foundation::{
    DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, DV_E_FORMATETC, E_FAIL, E_POINTER, POINT, POINTL, S_FALSE, S_OK,
};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::System::Com::{DATADIR_GET, DVASPECT_CONTENT, FORMATETC, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL};
use windows_sys::Win32::System::Ole::{ReleaseStgMedium, CF_UNICODETEXT, DROPEFFECT_COPY, DROPEFFECT_MOVE, DROPEFFECT_NONE};

use super::clipboard::GlobalMemory;
use super::seam::DroppedData;
use super::ScintillaWin;
use crate::scintilla_windows_formats::notex_windows_drag_continue;
use crate::scintilla_windows_policy::notex_windows_drop_effect;
use crate::sci::document::Status;
use crate::sci::editor::DragDrop;
use crate::sci::selection::SelectionPosition;
use crate::sci::win32::point_from_win_point;
use crate::sci::INVALID_POSITION;

/// A format in global memory.
const fn global_memory_format(format: u16) -> FORMATETC {
    FORMATETC { cfFormat: format, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT, lindex: -1, tymed: TYMED_HGLOBAL as u32 }
}

/// `IsValidFormatEtc`.
fn is_valid_format(format: &FORMATETC) -> bool {
    format.ptd.is_null() && format.dwAspect & DVASPECT_CONTENT != 0 && format.lindex == -1 && format.tymed & TYMED_HGLOBAL as u32 != 0
}

/// `SupportedFormat`.
fn is_supported_format(format: &FORMATETC) -> bool {
    format.cfFormat == CF_UNICODETEXT && is_valid_format(format)
}

/// `DropSource::QueryContinueDrag`.
pub fn query_continue_drag(escape_pressed: bool, key_state: u32) -> HRESULT {
    const _: () = assert!(DRAGDROP_S_DROP == 0x40100 && DRAGDROP_S_CANCEL == 0x40101);
    notex_windows_drag_continue(escape_pressed.into(), key_state)
}

/// `DropSource::GiveFeedback`.
pub const fn give_feedback(_effect: u32) -> HRESULT {
    DRAGDROP_S_USEDEFAULTCURSORS
}

/// `DataObject::GetCanonicalFormatEtc`, which succeeds with this for every format.
pub const fn canonical_format() -> FORMATETC {
    global_memory_format(CF_UNICODETEXT)
}

/// `FormatEnumerator`: the state of an `IEnumFORMATETC`. `Clone` is its `Clone`, and
/// `Reset` sets its position to 0.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FormatEnumerator {
    pub position: u32,
    formats: Vec<u16>,
}

impl FormatEnumerator {
    /// `DataObject::EnumFormatEtc`.
    pub fn of_data_object(direction: u32) -> Result<Self, HRESULT> {
        if direction == DATADIR_GET as u32 { Ok(Self { position: 0, formats: vec![CF_UNICODETEXT] }) } else { Err(E_FAIL) }
    }

    /// `Next`: the formats after the position, at most `count`. The result of the
    /// method is `S_OK` when there are any, `S_FALSE` when there are none, and
    /// `E_POINTER` without a place to put them.
    pub fn next(&mut self, count: u32) -> Vec<FORMATETC> {
        let rest = self.formats.get(self.position as usize..).unwrap_or_default();
        let formats: Vec<_> = rest.iter().take(count as usize).map(|&format| global_memory_format(format)).collect();
        self.position += formats.len() as u32;
        formats
    }

    /// `Skip`.
    pub fn skip(&mut self, count: u32) {
        self.position = self.position.wrapping_add(count);
    }
}

impl ScintillaWin {
    /// `EffectFromState`.
    fn effect_from_state(&self, key_state: u32) -> u32 {
        // These are the Wordpad semantics.
        notex_windows_drop_effect(self.base.in_drag_drop.get() == DragDrop::Dragging, key_state)
    }

    /// The override of `StartDrag`.
    pub(super) fn drag_selection(&self) {
        let Some(this) = self.me.upgrade() else {
            return;
        };
        let base = &self.base;
        base.in_drag_drop.set(DragDrop::Dragging);
        base.drop_went_outside.set(true);
        let (result, effect) = self.drag_and_drop.do_drag_drop(&this, DROPEFFECT_COPY | DROPEFFECT_MOVE);
        if result == DRAGDROP_S_DROP && effect == DROPEFFECT_MOVE && base.drop_went_outside.get() {
            // Remove dragged out text
            base.clear_selection();
        }
        base.in_drag_drop.set(DragDrop::None);
        self.clear_drag_position();
    }

    fn clear_drag_position(&self) {
        self.base.set_drag_position(SelectionPosition::at(INVALID_POSITION));
    }

    /// The position in the document at a point of the screen.
    fn position_from_screen(&self, pt: POINTL) -> SelectionPosition {
        let mut point = POINT { x: pt.x, y: pt.y };
        unsafe { ScreenToClient(self.main_hwnd(), &mut point) };
        self.base.s_position_from_location(point_from_win_point(point), false, false, self.base.user_virtual_space())
    }

    /// `IDropTarget::DragEnter`.
    pub fn drag_enter(&self, data: Option<&dyn DroppedData>, key_state: u32, effect: &mut u32) -> HRESULT {
        if !self.base.drag_drop_enabled.get() {
            *effect = DROPEFFECT_NONE;
            return S_OK;
        }
        let Some(data) = data else {
            return E_POINTER;
        };
        self.has_ok_text.set(data.query_get_data(&global_memory_format(CF_UNICODETEXT)) == S_OK);
        *effect = if self.has_ok_text.get() { self.effect_from_state(key_state) } else { DROPEFFECT_NONE };
        S_OK
    }

    /// `IDropTarget::DragOver`.
    pub fn drag_over(&self, key_state: u32, pt: POINTL, effect: &mut u32) -> HRESULT {
        if !self.base.drag_drop_enabled.get() || !self.has_ok_text.get() || self.base.doc().is_read_only() {
            *effect = DROPEFFECT_NONE;
            return S_OK;
        }
        *effect = self.effect_from_state(key_state);

        // Update the cursor.
        self.base.set_drag_position(self.position_from_screen(pt));
        S_OK
    }

    /// `IDropTarget::DragLeave`.
    pub fn drag_leave(&self) -> HRESULT {
        self.clear_drag_position();
        S_OK
    }

    /// `IDropTarget::Drop`.
    pub fn drop_data(&self, data: Option<&dyn DroppedData>, key_state: u32, pt: POINTL, effect: &mut u32) -> HRESULT {
        *effect = self.effect_from_state(key_state);
        if !self.base.drag_drop_enabled.get() {
            *effect = DROPEFFECT_NONE;
            return S_OK;
        }
        let Some(data) = data else {
            return E_POINTER;
        };

        self.clear_drag_position();

        let mut medium = match data.get_data(&global_memory_format(CF_UNICODETEXT)) {
            Ok(medium) => medium,
            Err(error) => return error,
        };
        // SAFETY: what was asked for is in global memory, and nothing else can be locked.
        let text = GlobalMemory::lock(unsafe { medium.u.hGlobal }).map(|memory| {
            let text = self.encode_wide(memory.text());
            memory.unlock();
            text
        });
        // Free data
        unsafe { ReleaseStgMedium(&mut medium) };
        let Some(text) = text.filter(|text| !text.is_empty()) else {
            return S_OK;
        };

        let is_rectangular = data.query_get_data(&global_memory_format(self.formats.column_select)) == S_OK;
        let move_pos = self.position_from_screen(pt);
        if self.base.drop_at(move_pos, &text, *effect == DROPEFFECT_MOVE, is_rectangular).is_err() {
            self.base.error_status.set(Status::FAILURE);
            return E_FAIL;
        }
        S_OK
    }

    /// `DataObject::QueryGetData`, with `DragIsRectangularOK`.
    pub fn query_get_data(&self, format: &FORMATETC) -> HRESULT {
        let rectangular = self.base.drag().rectangular && format.cfFormat == self.formats.column_select;
        if (rectangular && is_valid_format(format)) || is_supported_format(format) { S_OK } else { S_FALSE }
    }

    /// `IDataObject::GetData`: the dragged text in memory of the caller's. There is none
    /// in the medium when it could not be allocated.
    pub fn get_data(&self, format: &FORMATETC) -> Result<STGMEDIUM, HRESULT> {
        if !is_supported_format(format) {
            return Err(DV_E_FORMATETC);
        }
        let memory = self.copy_to_global(&self.base.drag()).map_or(std::ptr::null_mut(), GlobalMemory::unlock);
        Ok(STGMEDIUM { tymed: TYMED_HGLOBAL as u32, u: STGMEDIUM_0 { hGlobal: memory }, pUnkForRelease: std::ptr::null_mut() })
    }
}
