//! Copy and paste through the Windows clipboard, and the movable memory that it and OLE
//! take text in.

use std::ffi::c_void;
use std::ptr;

use windows_sys::core::PCWSTR;
use windows_sys::Win32::Foundation::{HGLOBAL, HWND};
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE, GMEM_ZEROINIT};
use windows_sys::Win32::System::Ole::CF_UNICODETEXT;

use super::encoding::{utf16_from_utf8, utf16_length, wide_char_from_multi_byte};
use super::{system, ScintillaWin};
use crate::sci::document::UndoGroup;
use crate::sci::editor::{EditorResult, PasteShape, SelectionText};
use crate::sci::scintilla_types::MultiPaste;
use crate::sci::win32::text::code_page_from_char_set;

/// The value of the format "Borland IDE Block Type" for a rectangular block.
const BORLAND_COLUMN_BLOCK: u8 = 0x02;

/// `RegisterClipboardType`.
pub(super) fn register_clipboard_type(format: PCWSTR) -> u16 {
    // Registered clipboard format values are 0xC000 through 0xFFFF.
    // RegisterClipboardFormatW returns 32-bit unsigned and CLIPFORMAT is 16-bit
    // unsigned so choose the low 16-bits.
    unsafe { system::register_clipboard_format(format) as u16 }
}

/// `GlobalMemory`: movable memory while it is locked.
pub(super) struct GlobalMemory {
    hand: HGLOBAL,
    ptr: *mut c_void,
}

impl GlobalMemory {
    /// Locks memory of somebody else. `None` for null and what cannot be locked.
    pub fn lock(hand: HGLOBAL) -> Option<Self> {
        if hand.is_null() {
            return None;
        }
        let ptr = unsafe { GlobalLock(hand) };
        (!ptr.is_null()).then_some(Self { hand, ptr })
    }

    /// `Allocate`: new memory filled with zeros.
    pub fn allocate(bytes: usize) -> Option<Self> {
        Self::lock(unsafe { GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, bytes) })
    }

    /// `Unlock`: gives the memory back, for somebody else to own.
    pub fn unlock(self) -> HGLOBAL {
        unsafe { GlobalUnlock(self.hand) };
        self.hand
    }

    pub fn size(&self) -> usize {
        unsafe { GlobalSize(self.hand) }
    }

    pub fn bytes(&self) -> &[u8] {
        // SAFETY: locked memory of this size.
        unsafe { std::slice::from_raw_parts(self.ptr.cast(), self.size()) }
    }

    /// As UTF-16 units, without an odd byte at the end.
    pub fn units(&self) -> &[u16] {
        // SAFETY: as for `bytes`; the memory is aligned for any type.
        unsafe { std::slice::from_raw_parts(self.ptr.cast(), self.size() / 2) }
    }

    /// The text in this memory, up to its NUL. The original reads on when there is none.
    pub fn text(&self) -> &[u16] {
        let units = self.units();
        &units[..units.iter().position(|&unit| unit == 0).unwrap_or(units.len())]
    }

    fn units_mut(&mut self) -> &mut [u16] {
        // SAFETY: as for `units`.
        unsafe { std::slice::from_raw_parts_mut(self.ptr.cast(), self.size() / 2) }
    }

    fn set_first_byte(&mut self, value: u8) {
        // SAFETY: only used after allocating at least one byte.
        unsafe { self.ptr.cast::<u8>().write(value) };
    }

    /// `SetClip`: hands the memory to the clipboard.
    fn set_clip(self, format: u32) {
        let hand = self.unlock();
        unsafe {
            if system::set_clipboard_data(format, hand).is_null() {
                // Still ours
                system::global_free(hand);
            }
        }
    }
}

/// `OpenClipboardRetry`: OpenClipboard may fail if another application has opened the
/// clipboard. Try up to 8 times, with an initial delay of 1 ms and an exponential back off
/// for a maximum total delay of 127 ms (1+2+4+8+16+32+64).
fn open_clipboard_retry(hwnd: HWND) -> bool {
    const ATTEMPTS: u32 = 8;
    (0..ATTEMPTS).any(|attempt| {
        if attempt > 0 {
            unsafe { system::sleep(1 << (attempt - 1)) };
        }
        unsafe { system::open_clipboard(hwnd) != 0 }
    })
}

/// `Clipboard`: ensure every successful OpenClipboard is followed by a CloseClipboard.
struct Clipboard;

impl Clipboard {
    fn open(hwnd: HWND) -> Option<Self> {
        // Not `then_some`, which would make and drop one that closes
        open_clipboard_retry(hwnd).then(|| Self)
    }

    fn has(&self, format: u16) -> bool {
        unsafe { system::is_clipboard_format_available(format.into()) != 0 }
    }

    /// The data of a format, which stays the clipboard's.
    fn get(&self, format: u16) -> Option<GlobalMemory> {
        GlobalMemory::lock(unsafe { system::get_clipboard_data(format.into()) })
    }

    /// Says that a format is there, without data.
    fn mark(&self, format: u16) {
        unsafe { system::set_clipboard_data(format.into(), ptr::null_mut()) };
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        unsafe { system::close_clipboard() };
    }
}

impl ScintillaWin {
    /// The override of `Copy`.
    pub(super) fn copy_selection(&self) {
        let empty = self.base.model().sel.empty();
        if !empty {
            let selected_text = self.base.copy_selection_range(false).unwrap_or_default();
            self.base.copy_to_clipboard(&selected_text);
        }
    }

    /// The override of `CanPaste`.
    pub(super) fn can_paste_text(&self) -> bool {
        self.base.base_can_paste() && unsafe { system::is_clipboard_format_available(CF_UNICODETEXT.into()) != 0 }
    }

    /// The override of `Paste`.
    pub(super) fn paste_text(&self) -> EditorResult {
        let (text, paste_shape) = {
            let Some(clipboard) = Clipboard::open(self.main_hwnd()) else {
                return Ok(());
            };
            let is_line = self.base.selection_empty() && (clipboard.has(self.formats.line_select) || clipboard.has(self.formats.vs_line_tag));
            let mut is_rectangular = clipboard.has(self.formats.column_select);
            if !is_rectangular
                // Evaluate "Borland IDE Block Type" explicitly
                && let Some(borland_selection) = clipboard.get(self.formats.borland_ide_block_type)
            {
                is_rectangular = borland_selection.bytes() == [BORLAND_COLUMN_BLOCK];
                borland_selection.unlock();
            }

            // Use CF_UNICODETEXT if available
            let text = clipboard.get(CF_UNICODETEXT).map(|selection| {
                let text = self.encode_wide(selection.text());
                selection.unlock();
                text
            });
            let paste_shape = if is_rectangular {
                PasteShape::Rectangular
            } else if is_line {
                PasteShape::Line
            } else {
                PasteShape::Stream
            };
            (text, paste_shape)
        };

        if let Some(text) = text {
            let _group = UndoGroup::new(self.base.doc(), true);
            self.base.clear_selections(self.base.multi_paste_mode.get() == MultiPaste::Each);
            self.base.insert_paste_shape(&text, paste_shape)?;
        }
        self.base.redraw();
        Ok(())
    }

    /// `CopyToGlobal`: text as UTF-16 with a NUL.
    pub(super) fn copy_to_global(&self, selected_text: &SelectionText) -> Option<GlobalMemory> {
        let mut selected = selected_text.as_bytes().to_vec();
        selected.push(0);
        if self.is_unicode_mode() {
            let mut memory = GlobalMemory::allocate(2 * utf16_length(&selected))?;
            // The memory has the length of this very text
            let _ = utf16_from_utf8(&selected, memory.units_mut());
            Some(memory)
        } else {
            // Not Unicode mode
            // Convert to Unicode using the current Scintilla code page
            let cp_src = code_page_from_char_set(selected_text.character_set, selected_text.code_page as u32);
            let length = wide_char_from_multi_byte(cp_src, &selected, &mut []);
            let mut memory = GlobalMemory::allocate(2 * length)?;
            wide_char_from_multi_byte(cp_src, &selected, &mut memory.units_mut()[..length]);
            Some(memory)
        }
    }

    /// The override of `CopyToClipboard`.
    pub(super) fn put_on_clipboard(&self, selected_text: &SelectionText) {
        let Some(clipboard) = Clipboard::open(self.main_hwnd()) else {
            return;
        };
        unsafe { system::empty_clipboard() };

        if let Some(text) = self.copy_to_global(selected_text) {
            text.set_clip(CF_UNICODETEXT.into());
        }

        if selected_text.rectangular {
            clipboard.mark(self.formats.column_select);
            if let Some(mut borland_selection) = GlobalMemory::allocate(1) {
                borland_selection.set_first_byte(BORLAND_COLUMN_BLOCK);
                borland_selection.set_clip(self.formats.borland_ide_block_type.into());
            }
        }

        if selected_text.line_copy {
            clipboard.mark(self.formats.line_select);
            clipboard.mark(self.formats.vs_line_tag);
        }
    }
}
