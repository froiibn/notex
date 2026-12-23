#![allow(
    clippy::missing_const_for_thread_local,
    reason = "GNU Clippy flags the explicit const block on Windows"
)]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::WM_USER;

use crate::document::Encoding;
use crate::editor::ViewState;
use crate::plugin_api;
use crate::session::{Entry, Pane, Snapshot};
use crate::session_xml;

const NPPMSG: u32 = WM_USER + 1000;
pub const NPPM_GETNBSESSIONFILES: u32 = NPPMSG + 13;
pub const NPPM_GETSESSIONFILES: u32 = NPPMSG + 14;
pub const NPPM_SAVESESSION: u32 = NPPMSG + 15;
pub const NPPM_SAVECURRENTSESSION: u32 = NPPMSG + 16;
pub const NPPM_LOADSESSION: u32 = NPPMSG + 34;

const MAX_INPUT_PATH_UNITS: usize = 32_768;
const MAX_REMEMBERED_COUNTS: usize = 16;

thread_local! {
    static COUNTS: RefCell<VecDeque<(PathBuf, usize)>> = const { RefCell::new(VecDeque::new()) };
}

pub fn is_pointer_message(message: u32) -> bool {
    matches!(
        message,
        NPPM_GETNBSESSIONFILES
            | NPPM_GETSESSIONFILES
            | NPPM_SAVESESSION
            | NPPM_SAVECURRENTSESSION
            | NPPM_LOADSESSION
    )
}

/// # Safety
/// Call only for synchronous messages from this process's GUI thread. Input
/// pointers and any output buffers must satisfy the original plugin ABI.
pub unsafe fn query(message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    match message {
        NPPM_GETNBSESSIONFILES => {
            if lparam == 0 {
                return Some(0);
            }
            let valid = wparam as *mut i32;
            if !valid.is_aligned() {
                return Some(0);
            }
            let session_path = unsafe { path(lparam) };
            let files = session_path
                .as_deref()
                .and_then(|path| session_xml::file_names(path).ok());
            if !valid.is_null() {
                unsafe { valid.write(i32::from(files.is_some())) };
            }
            let count = files.as_ref().map(Vec::len);
            if let Some(path) = session_path {
                remember_count(path, count);
            }
            Some(count.unwrap_or(0) as isize)
        }
        NPPM_GETSESSIONFILES => {
            let Some(path) = (unsafe { path(lparam) }) else {
                return Some(0);
            };
            let Ok(files) = session_xml::file_names(&path) else {
                return Some(0);
            };
            if known_count(&path).is_some_and(|count| count != files.len()) {
                // The file changed after the caller sized its output array.
                return Some(0);
            }
            let paths = files
                .iter()
                .map(|filename| filename.encode_utf16().chain([0]).collect());
            Some(unsafe { plugin_api::write_legacy_paths(wparam, paths) }.is_some() as LRESULT)
        }
        _ => None,
    }
}

fn remember_count(path: PathBuf, count: Option<usize>) {
    COUNTS.with_borrow_mut(|counts| {
        counts.retain(|(stored, _)| *stored != path);
        if let Some(count) = count {
            if counts.len() >= MAX_REMEMBERED_COUNTS {
                counts.pop_front();
            }
            counts.push_back((path, count));
        }
    });
}

fn known_count(path: &Path) -> Option<usize> {
    COUNTS.with_borrow(|counts| {
        counts
            .iter()
            .find_map(|(stored, count)| (stored == path).then_some(*count))
    })
}

#[repr(C)]
struct SessionInfo {
    session_file_path: *const u16,
    file_count: i32,
    files: *const *const u16,
}

pub struct SaveRequest {
    pub path: PathBuf,
    /// A successful legacy save returns the caller's original path pointer.
    pub return_value: LRESULT,
    /// None means capture the current editor session instead.
    pub defined: Option<Snapshot>,
}

/// # Safety
/// The legacy caller must provide a valid C sessionInfo and array of bounded
/// NUL-terminated UTF-16 paths, or a single path for SAVECURRENTSESSION.
pub unsafe fn save_request(message: u32, lparam: LPARAM) -> Option<SaveRequest> {
    if message == NPPM_SAVECURRENTSESSION {
        return Some(SaveRequest {
            path: unsafe { path(lparam) }?,
            return_value: lparam,
            defined: None,
        });
    }
    if message != NPPM_SAVESESSION {
        return None;
    }
    let pointer = lparam as *const SessionInfo;
    if pointer.is_null() || !pointer.is_aligned() {
        return None;
    }
    let info = unsafe { pointer.read() };
    let count = usize::try_from(info.file_count).ok()?;
    if count > session_xml::MAX_FILE_RECORDS || !info.files.is_aligned() {
        return None;
    }
    let return_value = info.session_file_path as isize;
    let path = unsafe { path(return_value) }?;
    let defined = if count == 0 || info.files.is_null() {
        None
    } else {
        let mut entries = Vec::with_capacity(count);
        for index in 0..count {
            let filename = unsafe { info.files.add(index).read() } as isize;
            if let Some(file) = unsafe { self::path(filename) }
                .and_then(|path| session_xml::existing_local_file(&path))
            {
                entries.push(Entry {
                    path: Some(file.as_os_str().encode_wide().collect()),
                    untitled_name: None,
                    untitled_number: None,
                    tab_color: None,
                    eol_mode: None,
                    recovery: None,
                    raw_recovery: None,
                    encoding: Encoding::default(),
                    encoding_provenance: Default::default(),
                    view: ViewState::default(),
                    stamp: None,
                    language: None,
                    pane: Pane::Primary,
                    other_view: None,
                    user_language: None,
                    pinned: false,
                    read_only: false,
                    rtl: false,
                    preview: false,
                    bookmarks: Vec::new(),
                    folded_lines: [Vec::new(), Vec::new()],
                    protected: None,
                });
            }
        }
        Some(Snapshot::new(0, entries))
    };
    Some(SaveRequest {
        path,
        return_value,
        defined,
    })
}

/// # Safety
/// The pointer must be readable through its UTF-16 NUL terminator, or for
/// MAX_INPUT_PATH_UNITS units if the input is not terminated.
pub unsafe fn path(pointer: LPARAM) -> Option<PathBuf> {
    let pointer = pointer as *const u16;
    if pointer.is_null() || !pointer.is_aligned() {
        return None;
    }
    let length =
        (0..MAX_INPUT_PATH_UNITS).find(|&index| unsafe { pointer.add(index).read() == 0 })?;
    if length == 0 {
        return None;
    }
    let units = unsafe { std::slice::from_raw_parts(pointer, length) };
    Some(OsString::from_wide(units).into())
}
