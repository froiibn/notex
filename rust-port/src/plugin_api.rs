use std::ffi::{CString, OsStr, OsString};
use std::fs;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{
    GetLastError, HWND, LPARAM, LRESULT, RECT, SetLastError, WPARAM,
};
use windows_sys::Win32::Globalization::MultiByteToWideChar;
use windows_sys::Win32::Graphics::Gdi::HBITMAP;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Shell::{
    PathFindExtensionW, PathFindFileNameW, PathRemoveExtensionW, PathRemoveFileSpecW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

use crate::editor::Editor;
use crate::plugin_dock::{
    Edge, Group, MoveTarget, Region, Registration, RestoreLayout, SavedPlacement,
};
use crate::plugin_lexer::{ExternalIndent, ExternalLexer};
use crate::plugins::{
    NPPM_GETCURRENTDIRECTORY, NPPM_GETCURRENTLINESTR, NPPM_GETCURRENTWORD, NPPM_GETFILENAME,
    NPPM_GETFULLCURRENTPATH,
};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCommandLineW() -> *const u16;
}

const NPPMSG: u32 = WM_USER + 1000;
const RUNCOMMAND_USER: u32 = WM_USER + 3000;
pub const NPPM_GETOPENFILENAMES_DEPRECATED: u32 = NPPMSG + 8;
pub const NPPM_MODELESSDIALOG: u32 = NPPMSG + 12;
pub const NPPM_GETOPENFILENAMESPRIMARY_DEPRECATED: u32 = NPPMSG + 17;
pub const NPPM_GETOPENFILENAMESSECOND_DEPRECATED: u32 = NPPMSG + 18;
pub const NPPM_CREATESCINTILLAHANDLE: u32 = NPPMSG + 20;
pub const NPPM_DESTROYSCINTILLAHANDLE_DEPRECATED: u32 = NPPMSG + 21;
pub const NPPM_GETNBUSERLANG: u32 = NPPMSG + 22;
pub const NPPM_LAUNCHFINDINFILESDLG: u32 = NPPMSG + 29;
pub const NPPM_DMMSHOW: u32 = NPPMSG + 30;
pub const NPPM_DMMHIDE: u32 = NPPMSG + 31;
pub const NPPM_DMMUPDATEDISPINFO: u32 = NPPMSG + 32;
pub const NPPM_DMMREGASDCKDLG: u32 = NPPMSG + 33;
pub const NPPM_DMMVIEWOTHERTAB: u32 = NPPMSG + 35;
pub const NPPM_GETWINDOWSVERSION: u32 = NPPMSG + 42;
pub const NPPM_ADDTOOLBARICON_DEPRECATED: u32 = NPPMSG + 41;
pub const NPPM_DMMGETPLUGINHWNDBYNAME: u32 = NPPMSG + 43;
pub const NPPM_MAKECURRENTBUFFERDIRTY: u32 = NPPMSG + 44;
pub const NPPM_GETPLUGINSCONFIGDIR: u32 = NPPMSG + 46;
pub const NPPM_GETNPPVERSION: u32 = NPPMSG + 50;
pub const NPPM_HIDETABBAR: u32 = NPPMSG + 51;
pub const NPPM_ISTABBARHIDDEN: u32 = NPPMSG + 52;
pub const NPPM_HIDETOOLBAR: u32 = NPPMSG + 70;
pub const NPPM_ISTOOLBARHIDDEN: u32 = NPPMSG + 71;
pub const NPPM_HIDEMENU: u32 = NPPMSG + 72;
pub const NPPM_ISMENUHIDDEN: u32 = NPPMSG + 73;
pub const NPPM_HIDESTATUSBAR: u32 = NPPMSG + 74;
pub const NPPM_ISSTATUSBARHIDDEN: u32 = NPPMSG + 75;
pub const NPPM_GETSHORTCUTBYCMDID: u32 = NPPMSG + 76;
const NPPM_GETCURRENTNATIVELANGENCODING: u32 = NPPMSG + 79;
pub const NPPM_ALLOCATESUPPORTED_DEPRECATED: u32 = NPPMSG + 80;
pub const NPPM_ALLOCATECMDID: u32 = NPPMSG + 81;
pub const NPPM_ALLOCATEMARKER: u32 = NPPMSG + 82;
pub const NPPM_SHOWDOCLIST: u32 = NPPMSG + 85;
pub const NPPM_ISDOCLISTSHOWN: u32 = NPPMSG + 86;
pub const NPPM_GETAPPDATAPLUGINSALLOWED: u32 = NPPMSG + 87;
pub const NPPM_DOCLISTDISABLEEXTCOLUMN: u32 = NPPMSG + 89;
pub const NPPM_GETEDITORDEFAULTFOREGROUNDCOLOR: u32 = NPPMSG + 90;
pub const NPPM_GETEDITORDEFAULTBACKGROUNDCOLOR: u32 = NPPMSG + 91;
pub const NPPM_SETSMOOTHFONT: u32 = NPPMSG + 92;
pub const NPPM_SETEDITORBORDEREDGE: u32 = NPPMSG + 93;
pub const NPPM_GETPLUGINHOMEPATH: u32 = NPPMSG + 97;
pub const NPPM_GETSETTINGSONCLOUDPATH: u32 = NPPMSG + 98;
pub const NPPM_SETLINENUMBERWIDTHMODE: u32 = NPPMSG + 99;
pub const NPPM_GETLINENUMBERWIDTHMODE: u32 = NPPMSG + 100;
pub const NPPM_ADDTOOLBARICON_FORDARKMODE: u32 = NPPMSG + 101;
pub const NPPM_DOCLISTDISABLEPATHCOLUMN: u32 = NPPMSG + 102;
pub const NPPM_GETEXTERNALLEXERAUTOINDENTMODE: u32 = NPPMSG + 103;
pub const NPPM_SETEXTERNALLEXERAUTOINDENTMODE: u32 = NPPMSG + 104;
pub const NPPM_ISAUTOINDENTON: u32 = NPPMSG + 105;
pub const NPPM_ISDARKMODEENABLED: u32 = NPPMSG + 107;
pub const NPPM_GETDARKMODECOLORS: u32 = NPPMSG + 108;
pub const NPPM_GETCURRENTCMDLINE: u32 = NPPMSG + 109;
pub const NPPM_CREATELEXER: u32 = NPPMSG + 110;
pub const NPPM_DARKMODESUBCLASSANDTHEME: u32 = NPPMSG + 112;
pub const NPPM_ALLOCATEINDICATOR: u32 = NPPMSG + 113;
pub const NPPM_SETUNTITLEDNAME: u32 = NPPMSG + 115;
pub const NPPM_GETNATIVELANGFILENAME: u32 = NPPMSG + 116;
pub const NPPM_ADDSCNMODIFIEDFLAGS: u32 = NPPMSG + 117;
pub const NPPM_GETNPPSETTINGSDIRPATH: u32 = NPPMSG + 119;
pub const NPPM_GETNPPDIRECTORY: u32 = RUNCOMMAND_USER + 7;
pub const NPPM_GETNPPFULLFILEPATH: u32 = RUNCOMMAND_USER + 10;
pub const NPPM_GETFILENAMEATCURSOR: u32 = RUNCOMMAND_USER + 11;
pub const NPPM_GETNAMEPART: u32 = RUNCOMMAND_USER + 4;
pub const NPPM_GETEXTPART: u32 = RUNCOMMAND_USER + 5;

const DYNAMIC_COMMAND_START: u16 = 23000;
const DYNAMIC_COMMAND_END: u16 = 24999;
const MARKER_START: u16 = 1;
const MARKER_END: u16 = 15;
const INDICATOR_START: u16 = 9;
const INDICATOR_END: u16 = 21;
const SCI_SETMODEVENTMASK: u32 = 2359;
const SC_MOD_INSERTTEXT: u32 = 0x1;
const SC_MOD_DELETETEXT: u32 = 0x2;
const SC_PERFORMED_UNDO: u32 = 0x20;
const SC_PERFORMED_REDO: u32 = 0x40;
const SC_MOD_CHANGEINDICATOR: u32 = 0x4000;
const DEFAULT_MODIFICATION_MASK: u32 = SC_MOD_INSERTTEXT
    | SC_MOD_DELETETEXT
    | SC_PERFORMED_UNDO
    | SC_PERFORMED_REDO
    | SC_MOD_CHANGEINDICATOR;

pub fn is_pointer_message(message: u32) -> bool {
    matches!(
        message,
        NPPM_GETOPENFILENAMES_DEPRECATED
            | NPPM_GETOPENFILENAMESPRIMARY_DEPRECATED
            | NPPM_GETOPENFILENAMESSECOND_DEPRECATED
            | NPPM_CREATESCINTILLAHANDLE
            | NPPM_GETNBUSERLANG
            | NPPM_LAUNCHFINDINFILESDLG
            | NPPM_CREATELEXER
            | NPPM_ADDTOOLBARICON_DEPRECATED
            | NPPM_ADDTOOLBARICON_FORDARKMODE
            | NPPM_GETNATIVELANGFILENAME
            | NPPM_DMMREGASDCKDLG
            | NPPM_DMMVIEWOTHERTAB
            | NPPM_DMMGETPLUGINHWNDBYNAME
            | NPPM_GETPLUGINSCONFIGDIR
            | NPPM_GETSHORTCUTBYCMDID
            | NPPM_ALLOCATECMDID
            | NPPM_ALLOCATEMARKER
            | NPPM_GETPLUGINHOMEPATH
            | NPPM_GETSETTINGSONCLOUDPATH
            | NPPM_GETDARKMODECOLORS
            | NPPM_GETCURRENTCMDLINE
            | NPPM_GETEXTERNALLEXERAUTOINDENTMODE
            | NPPM_SETEXTERNALLEXERAUTOINDENTMODE
            | NPPM_ALLOCATEINDICATOR
            | NPPM_SETUNTITLEDNAME
            | NPPM_GETNPPSETTINGSDIRPATH
            | NPPM_GETNPPDIRECTORY
            | NPPM_GETNPPFULLFILEPATH
            | NPPM_GETFILENAMEATCURSOR
    )
}

/// # Safety
///
/// The name must be a readable NUL-terminated UTF-16 string. A GET request
/// must also supply a writable Windows enum pointer in `lparam`.
pub unsafe fn external_indent_message(
    lexers: &[ExternalLexer],
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let Ok(Some(name)) = (unsafe { optional_wide(wparam as *const u16, 128) }) else {
        return 0;
    };
    let Some(lexer) = lexers.iter().find(|lexer| name == lexer.name()) else {
        return 0;
    };
    match message {
        NPPM_GETEXTERNALLEXERAUTOINDENTMODE => {
            let output = lparam as *mut i32;
            if output.is_null() || !output.is_aligned() {
                return 0;
            }
            unsafe { output.write(lexer.indent_mode() as i32) };
        }
        NPPM_SETEXTERNALLEXERAUTOINDENTMODE => {
            let Some(mode) = ExternalIndent::from_legacy(lparam) else {
                return 0;
            };
            lexer.set_indent_mode(mode);
        }
        _ => return 0,
    }
    1
}

/// # Safety
///
/// Call only for an authorized synchronous plugin message. The array in
/// `wparam` must contain one writable, MAX_PATH-sized UTF-16 buffer per output
/// path. The original ABI provides the array length in `lparam`.
pub unsafe fn write_open_file_names(
    wparam: WPARAM,
    lparam: LPARAM,
    paths: impl IntoIterator<Item = Vec<u16>>,
) -> LRESULT {
    let Ok(count) = usize::try_from(lparam) else {
        return 0;
    };
    unsafe { write_legacy_paths(wparam, paths.into_iter().take(count)) }.unwrap_or(0) as LRESULT
}

/// # Safety
///
/// The plugin must provide a readable, NUL-terminated UTF-16 name.
pub unsafe fn untitled_name(lparam: LPARAM) -> Option<String> {
    let name = unsafe { wide_name(lparam as *const u16) }?;
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

pub struct FindInFilesRequest {
    pub directory: Option<PathBuf>,
    pub filters: Option<OsString>,
}

/// # Safety
///
/// Non-null arguments must point to readable NUL-terminated UTF-16 strings.
pub unsafe fn find_in_files_request(wparam: WPARAM, lparam: LPARAM) -> Option<FindInFilesRequest> {
    let directory = unsafe { optional_wide(wparam as *const u16, 32_768) }.ok()?;
    let filters = unsafe { optional_wide(lparam as *const u16, 32_768) }.ok()?;
    Some(FindInFilesRequest {
        directory: directory.map(PathBuf::from),
        filters,
    })
}

unsafe fn optional_wide(pointer: *const u16, limit: usize) -> Result<Option<OsString>, ()> {
    if pointer.is_null() {
        return Ok(None);
    }
    if !pointer.is_aligned() {
        return Err(());
    }
    let len = (0..limit)
        .find(|&index| unsafe { pointer.add(index).read() == 0 })
        .ok_or(())?;
    let units = unsafe { std::slice::from_raw_parts(pointer, len) };
    Ok(Some(OsString::from_wide(units)))
}

const LEGACY_PATH_UNITS: usize = 260;
const LEGACY_TEXT_UNITS: usize = 2048;
const SCI_GETCURRENTPOS: u32 = 2008;
const SCI_GETEOLMODE: u32 = 2030;
const SCI_GETCODEPAGE: u32 = 2137;
const SCI_SETSELECTIONSTART: u32 = 2142;
const SCI_GETSELECTIONSTART: u32 = 2143;
const SCI_SETSELECTIONEND: u32 = 2144;
const SCI_GETSELECTIONEND: u32 = 2145;
const SCI_GETLINE: u32 = 2153;
const SCI_LINEFROMPOSITION: u32 = 2166;
const SCI_POSITIONFROMLINE: u32 = 2167;
const SCI_WORDSTARTPOSITION: u32 = 2266;
const SCI_WORDENDPOSITION: u32 = 2267;
const SCI_LINELENGTH: u32 = 2350;
const SCI_GETSELECTIONMODE: u32 = 2423;
const SCI_GETSELECTIONS: u32 = 2570;
const SCI_GETSELECTIONNCARET: u32 = 2577;
const SCI_GETSELECTIONNANCHOR: u32 = 2579;
const SCI_GETSELECTIONNCARETVIRTUALSPACE: u32 = 2581;
const SCI_GETSELECTIONNANCHORVIRTUALSPACE: u32 = 2583;
const SCI_COUNTCHARACTERS: u32 = 2633;
const SCI_GETRANGEPOINTER: u32 = 2643;

/// # Safety
///
/// The caller must supply writable storage for the announced capacity, or
/// `MAX_PATH` units for the original zero-capacity convention.
pub unsafe fn current_path_message(
    message: u32,
    path: &OsStr,
    capacity: WPARAM,
    destination: LPARAM,
) -> LRESULT {
    let mut units: Vec<_> = path.encode_wide().collect();
    if units.len() < LEGACY_PATH_UNITS {
        units.resize(LEGACY_PATH_UNITS, 0);
        let original = units.as_mut_ptr();
        let name = match message {
            NPPM_GETFULLCURRENTPATH => original,
            NPPM_GETCURRENTDIRECTORY => {
                unsafe { PathRemoveFileSpecW(original) };
                original
            }
            NPPM_GETFILENAME => unsafe { PathFindFileNameW(original) },
            NPPM_GETNAMEPART => unsafe {
                let leaf = PathFindFileNameW(original);
                PathRemoveExtensionW(leaf);
                leaf
            },
            NPPM_GETEXTPART => unsafe { PathFindExtensionW(original) },
            _ => return 0,
        };
        let start = unsafe { name.offset_from(original) } as usize;
        let value = &units[start..];
        let length = value
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(value.len());
        return unsafe {
            copy_wide(
                &value[..length],
                capacity,
                destination,
                CopyResult::LegacyBool,
            )
        };
    }
    // The original uses a MAX_PATH scratch buffer. Retain the extended-path
    // behavior of notex for explicitly sized caller buffers.
    let path = Path::new(path);
    let leaf = path.file_name().unwrap_or_default();
    let extension = |leaf: &[u16]| {
        leaf.iter()
            .rposition(|&unit| matches!(unit, 0x20 | 0x2e))
            .filter(|&index| leaf[index] == u16::from(b'.'))
            .unwrap_or(leaf.len())
    };
    let mut leaf_units: Vec<_> = leaf.encode_wide().collect();
    let value = match message {
        NPPM_GETFULLCURRENTPATH => units.as_slice(),
        NPPM_GETCURRENTDIRECTORY => {
            units = path.parent().map_or_else(Vec::new, |parent| {
                parent.as_os_str().encode_wide().collect()
            });
            units.as_slice()
        }
        NPPM_GETFILENAME => leaf_units.as_slice(),
        NPPM_GETNAMEPART => {
            leaf_units.truncate(extension(&leaf_units));
            leaf_units.as_slice()
        }
        NPPM_GETEXTPART => &leaf_units[extension(&leaf_units)..],
        _ => return 0,
    };
    unsafe { copy_wide(value, capacity, destination, CopyResult::LegacyBool) }
}

/// # Safety
///
/// The caller must supply writable storage for the announced capacity, or
/// 2048 UTF-16 units for the original zero-capacity convention.
pub unsafe fn current_text_message(
    message: u32,
    editor: &Editor,
    capacity: WPARAM,
    destination: LPARAM,
) -> LRESULT {
    let output = destination as *mut u16;
    if output.is_null() || !output.is_aligned() {
        return 0;
    }
    let units = match message {
        NPPM_GETCURRENTWORD => selected_word(editor.hwnd()),
        NPPM_GETCURRENTLINESTR => current_line(editor.hwnd()).0,
        _ => return 0,
    };
    let capacity = if capacity == 0 {
        LEGACY_TEXT_UNITS
    } else {
        capacity
    };
    unsafe { copy_wide(&units, capacity, destination, CopyResult::LegacyBool) }
}

fn selected_word(editor: HWND) -> Vec<u16> {
    let send = |message, parameter, data| unsafe { SendMessageW(editor, message, parameter, data) };
    let mut start = send(SCI_GETSELECTIONSTART, 0, 0);
    let mut end = send(SCI_GETSELECTIONEND, 0, 0);
    if start == end {
        let caret = send(SCI_GETCURRENTPOS, 0, 0).max(0) as usize;
        start = send(SCI_WORDSTARTPOSITION, caret, 1);
        end = send(SCI_WORDENDPOSITION, caret, 1);
        if start != end {
            send(SCI_SETSELECTIONSTART, start as usize, 0);
            send(SCI_SETSELECTIONEND, end as usize, 0);
        }
    }
    if start == end || send(SCI_COUNTCHARACTERS, start as usize, end) == 0 {
        return Vec::new();
    }
    let code_page = send(SCI_GETCODEPAGE, 0, 0) as u32;
    let mut units = wide_editor_bytes(&selected_bytes(editor), code_page);
    units.truncate(LEGACY_TEXT_UNITS - 1);
    if units
        .last()
        .is_some_and(|unit| (0xd800..=0xdbff).contains(unit))
    {
        units.pop();
    }
    units
}

fn selected_bytes(editor: HWND) -> Vec<u8> {
    // Three UTF-8 bytes per UTF-16 unit is sufficient to fill the result.
    // Avoid making Scintilla allocate an unbounded flattened selection.
    const BYTE_LIMIT: usize = LEGACY_TEXT_UNITS * 3;
    let send = |message, parameter, data| unsafe { SendMessageW(editor, message, parameter, data) };
    let count = send(SCI_GETSELECTIONS, 0, 0).max(0) as usize;
    let selection = |index| {
        let caret = send(SCI_GETSELECTIONNCARET, index, 0).max(0) as usize;
        let anchor = send(SCI_GETSELECTIONNANCHOR, index, 0).max(0) as usize;
        (caret, anchor)
    };
    let separator: &[u8] = match send(SCI_GETEOLMODE, 0, 0) {
        0 => b"\r\n",
        1 => b"\r",
        _ => b"\n",
    };
    let mut bytes = Vec::new();
    let mut append = |(caret, anchor): (usize, usize)| {
        let start = caret.min(anchor);
        let end = caret.max(anchor);
        let take = (end - start).min(BYTE_LIMIT - bytes.len());
        if take > 0 {
            let pointer = send(SCI_GETRANGEPOINTER, start, take as isize) as *const u8;
            if !pointer.is_null() {
                let range = unsafe { std::slice::from_raw_parts(pointer, take) };
                bytes.extend(
                    range
                        .iter()
                        .map(|&byte| if byte == 0 { b' ' } else { byte }),
                );
            }
        }
        if count > 1 {
            bytes.extend(separator.iter().take(BYTE_LIMIT - bytes.len()));
        }
        bytes.len() < BYTE_LIMIT
    };
    if send(SCI_GETSELECTIONMODE, 0, 0) == 1 && count > 1 {
        // Scintilla orders rectangle rows by caret then anchor position,
        // including virtual space. Stream selections retain insertion order.
        let mut ranges: Vec<_> = (0..count)
            .map(|index| {
                let (caret, anchor) = selection(index);
                (
                    caret,
                    send(SCI_GETSELECTIONNCARETVIRTUALSPACE, index, 0),
                    anchor,
                    send(SCI_GETSELECTIONNANCHORVIRTUALSPACE, index, 0),
                )
            })
            .collect();
        ranges.sort_unstable();
        for (caret, _, anchor, _) in ranges {
            if !append((caret, anchor)) {
                break;
            }
        }
    } else {
        for index in 0..count {
            if !append(selection(index)) {
                break;
            }
        }
    }
    bytes
}

fn current_line(editor: HWND) -> (Vec<u16>, usize) {
    let send = |message, parameter, data| unsafe { SendMessageW(editor, message, parameter, data) };
    let caret = send(SCI_GETCURRENTPOS, 0, 0).max(0) as usize;
    let line = send(SCI_LINEFROMPOSITION, caret, 0).max(0) as usize;
    let length = send(SCI_LINELENGTH, line, 0).max(0) as usize;
    if length == 0 || length >= LEGACY_TEXT_UNITS {
        return (Vec::new(), 0);
    }
    let mut bytes = vec![0u8; length];
    send(SCI_GETLINE, line, bytes.as_mut_ptr() as LPARAM);
    let code_page = send(SCI_GETCODEPAGE, 0, 0) as u32;
    let start = send(SCI_POSITIONFROMLINE, line, 0).max(0) as usize;
    let text_end = bytes.iter().position(|&byte| byte == 0).unwrap_or(length);
    let caret = caret.saturating_sub(start).min(text_end);
    let column = wide_editor_bytes(&bytes[..caret], code_page).len();
    (wide_editor_bytes(&bytes[..text_end], code_page), column)
}

fn wide_editor_bytes(bytes: &[u8], code_page: u32) -> Vec<u16> {
    if bytes.is_empty() {
        return Vec::new();
    }
    let mut units = vec![0u16; bytes.len()];
    let length = unsafe {
        MultiByteToWideChar(
            code_page,
            0,
            bytes.as_ptr(),
            bytes.len() as i32,
            units.as_mut_ptr(),
            units.len() as i32,
        )
    };
    units.truncate(length.max(0) as usize);
    units
}

/// # Safety
///
/// The caller must supply a writable output buffer of `capacity` UTF-16 units.
pub unsafe fn file_name_at_cursor(editor: &Editor, capacity: WPARAM, output: LPARAM) -> LRESULT {
    if capacity == 0 || capacity > i32::MAX as usize || output == 0 {
        return 0;
    }
    let mut units = selected_word(editor.hwnd());
    if !units.contains(&u16::from(b'\\')) && !units.contains(&u16::from(b'/')) {
        let (line, cursor) = current_line(editor.hwnd());
        units = file_name_in_line(&line, cursor).to_vec();
    }
    unsafe { copy_wide(&units, capacity, output, CopyResult::LegacyBool) }
}

fn file_name_in_line(line: &[u16], cursor: usize) -> &[u16] {
    let Some((before, after)) = line.split_at_checked(cursor) else {
        return &[];
    };
    let start_delimiter = |unit| b" \t[(\"<>".iter().any(|&byte| u16::from(byte) == unit);
    let end_delimiter = |unit| {
        b" \t:()[]<>\"\r\n"
            .iter()
            .any(|&byte| u16::from(byte) == unit)
    };
    let start = if after.first().is_some_and(|&unit| start_delimiter(unit)) {
        cursor + 1
    } else {
        before
            .iter()
            .rposition(|&unit| start_delimiter(unit))
            .map_or(0, |index| index + 1)
    };
    let end = cursor
        + after
            .iter()
            .position(|&unit| end_delimiter(unit))
            .unwrap_or(after.len());
    line.get(start..end).unwrap_or_default()
}

pub fn editor_option_message(message: u32, lparam: LPARAM, editors: [HWND; 2]) -> Option<LRESULT> {
    // These IDs come from scintilla/include/Scintilla.h.
    const SCI_SETFONTQUALITY: u32 = 2611;
    const SC_EFF_QUALITY_DEFAULT: usize = 0;
    const SC_EFF_QUALITY_LCD_OPTIMIZED: usize = 3;
    Some(match message {
        NPPM_SETSMOOTHFONT => {
            let quality = if lparam == 0 {
                SC_EFF_QUALITY_DEFAULT
            } else {
                SC_EFF_QUALITY_LCD_OPTIMIZED
            };
            for editor in editors {
                unsafe { SendMessageW(editor, SCI_SETFONTQUALITY, quality, 0) };
            }
            1
        }
        NPPM_SETEDITORBORDEREDGE => {
            let enabled = lparam == 1;
            editors
                .into_iter()
                .all(|editor| set_editor_border(editor, enabled)) as LRESULT
        }
        _ => return None,
    })
}

fn set_editor_border(editor: HWND, enabled: bool) -> bool {
    let style = unsafe { GetWindowLongW(editor, GWL_STYLE) } as u32;
    let extended_style = unsafe { GetWindowLongW(editor, GWL_EXSTYLE) } as u32;
    let updated_style = style & !WS_BORDER;
    let updated_extended_style = if enabled {
        extended_style | WS_EX_CLIENTEDGE
    } else {
        extended_style & !WS_EX_CLIENTEDGE
    };
    if updated_style == style && updated_extended_style == extended_style {
        return true;
    }
    for (index, before, after) in [
        (GWL_STYLE, style, updated_style),
        (GWL_EXSTYLE, extended_style, updated_extended_style),
    ] {
        if before != after {
            unsafe { SetLastError(0) };
            if unsafe { SetWindowLongW(editor, index, after as i32) } == 0
                && unsafe { GetLastError() } != 0
            {
                return false;
            }
        }
    }
    unsafe {
        SetWindowPos(
            editor,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        ) != 0
    }
}

/// # Safety
///
/// A synchronous in-process caller provides a writable UTF-16 buffer at each
/// array position used by this message. Paths include their NUL terminator.
pub(crate) unsafe fn write_legacy_paths(
    wparam: WPARAM,
    paths: impl IntoIterator<Item = Vec<u16>>,
) -> Option<usize> {
    // This ABI provides no individual buffer sizes. Older callers commonly
    // use MAX_PATH, so reject longer paths before writing to any buffer.
    const MAX_PATH_UNITS: usize = 260;
    let mut paths = paths.into_iter().peekable();
    if paths.peek().is_none() {
        return Some(0);
    }
    let buffers = wparam as *const *mut u16;
    if buffers.is_null() || !buffers.is_aligned() {
        return None;
    }
    let mut output = Vec::new();
    for (index, units) in paths.enumerate() {
        let (terminator, content) = units.split_last()?;
        if *terminator != 0 || units.len() > MAX_PATH_UNITS || content.contains(&0) {
            return None;
        }
        let destination = unsafe { buffers.add(index).read() };
        if destination.is_null() || !destination.is_aligned() {
            return None;
        }
        output.push((units, destination));
    }
    for (units, destination) in &output {
        unsafe { std::ptr::copy_nonoverlapping(units.as_ptr(), *destination, units.len()) };
    }
    Some(output.len())
}

// Both legacy toolbar structures begin with the light bitmap and icon.
#[repr(C)]
pub struct ToolbarIcons {
    pub bitmap: HBITMAP,
    pub icon: HICON,
}

#[repr(C)]
pub struct ToolbarIconsWithDarkMode {
    pub bitmap: HBITMAP,
    pub icon: HICON,
    pub dark_icon: HICON,
}

pub fn editor_default_color(editor: HWND, message: u32) -> LRESULT {
    const STYLE_DEFAULT: usize = 32;
    const SCI_STYLEGETFORE: u32 = 2481;
    const SCI_STYLEGETBACK: u32 = 2482;
    let message = if message == NPPM_GETEDITORDEFAULTFOREGROUNDCOLOR {
        SCI_STYLEGETFORE
    } else {
        SCI_STYLEGETBACK
    };
    unsafe { SendMessageW(editor, message, STYLE_DEFAULT, 0) }
}

/// The plugin must pass a readable NUL-terminated UTF-16 lexer name.
pub unsafe fn create_lexer(lparam: LPARAM) -> LRESULT {
    let pointer = lparam as *const u16;
    if pointer.is_null() || !pointer.is_aligned() {
        return 0;
    }
    let mut name = Vec::new();
    for index in 0..128 {
        let unit = unsafe { pointer.add(index).read() };
        if unit == 0 {
            return CString::new(name)
                .ok()
                .map_or(0, |name| crate::editor::native_lexer(&name) as LRESULT);
        }
        if unit > 0x7f {
            return 0;
        }
        name.push(unit as u8);
    }
    0
}

pub struct PluginHost {
    owner: HWND,
    next_command: u16,
    next_marker: u16,
    next_indicator: u16,
    modeless: Vec<HWND>,
    docks: Vec<Group>,
    dock_restore: RestoreLayout,
    next_floating_dock: u16,
    executable: Option<PathBuf>,
    settings: Option<PathBuf>,
    command_line: Vec<u16>,
    windows: LRESULT,
    modification_mask: u32,
}

impl Default for PluginHost {
    fn default() -> Self {
        let settings =
            crate::identity::profile_dir().and_then(|path| std::path::absolute(path).ok());
        let dock_restore = settings
            .as_deref()
            .and_then(|path| RestoreLayout::load(path).ok())
            .unwrap_or_default();
        Self {
            owner: null_mut(),
            next_command: DYNAMIC_COMMAND_START,
            next_marker: MARKER_START,
            next_indicator: INDICATOR_START,
            modeless: Vec::new(),
            docks: Vec::new(),
            dock_restore,
            next_floating_dock: 4,
            executable: std::env::current_exe().ok(),
            settings,
            command_line: command_line_arguments(),
            windows: windows_version(),
            modification_mask: DEFAULT_MODIFICATION_MASK,
        }
    }
}

impl PluginHost {
    pub fn initialize_scintilla_notifications(&self, editors: [HWND; 2], worker: HWND) {
        self.apply_scintilla_modified_flags(editors);
        unsafe { SendMessageW(worker, SCI_SETMODEVENTMASK, 0, 0) };
    }

    pub fn add_scintilla_modified_flags(&mut self, flags: LPARAM, editors: [HWND; 2]) -> LRESULT {
        // The legacy API accepts a Windows unsigned long, including on Win64.
        self.modification_mask |= flags as u32;
        self.apply_scintilla_modified_flags(editors);
        1
    }

    fn apply_scintilla_modified_flags(&self, editors: [HWND; 2]) {
        for editor in editors {
            unsafe {
                SendMessageW(
                    editor,
                    SCI_SETMODEVENTMASK,
                    self.modification_mask as usize,
                    0,
                )
            };
        }
    }

    pub fn set_owner(&mut self, owner: HWND) {
        self.owner = owner;
    }

    pub fn create_scintilla(&self, parent: HWND) -> LRESULT {
        let parent = if parent.is_null() { self.owner } else { parent };
        if unsafe { GetWindowThreadProcessId(parent, null_mut()) }
            != unsafe { GetCurrentThreadId() }
        {
            return 0;
        }
        let instance = unsafe { GetModuleHandleW(null()) };
        match crate::editor::Editor::create(parent, instance) {
            Ok(editor) => {
                let window = editor.hwnd();
                unsafe {
                    SendMessageW(
                        window,
                        SCI_SETMODEVENTMASK,
                        self.modification_mask as usize,
                        0,
                    );
                    ShowWindow(window, SW_HIDE);
                }
                window as LRESULT
            }
            Err(_) => 0,
        }
    }

    pub fn is_dynamic_command(&self, id: u16) -> bool {
        (DYNAMIC_COMMAND_START..self.next_command).contains(&id)
    }

    pub fn modeless_windows(&self) -> Vec<HWND> {
        let mut windows = Vec::new();
        for window in self
            .modeless
            .iter()
            .copied()
            .chain(self.docks.iter().filter_map(Group::active_client))
        {
            if unsafe { IsWindow(window) != 0 && IsWindowVisible(window) != 0 }
                && !windows.contains(&window)
            {
                windows.push(window);
            }
        }
        windows
    }

    pub fn layout_docks(&self, rect: RECT, visible: bool, dpi: u32) -> RECT {
        for group in &self.docks {
            if group.floating() {
                group.layout_floating(visible);
            } else if !visible || !group.has_tabs() {
                group.layout(None, dpi);
            }
        }
        if !visible {
            return rect;
        }
        self.dock_regions(rect, dpi, |group, area| group.layout(Some(area), dpi))
    }

    pub fn apply_dock_theme(&self, theme: &crate::dark_mode::Theme) {
        for group in &self.docks {
            group.apply_theme(theme);
        }
    }

    pub fn dock_commands(&self, no_session: bool) -> Vec<(String, i32)> {
        self.dock_restore
            .tabs(no_session)
            .iter()
            .filter(|panel| {
                panel.open
                    && !self
                        .docks
                        .iter()
                        .any(|group| group.registered(&panel.module, panel.id))
            })
            .map(|panel| (panel.module.clone(), panel.id))
            .collect()
    }

    pub fn finish_dock_restore(&self, no_session: bool) {
        let tabs = self.dock_restore.tabs(no_session);
        if !tabs.is_empty() {
            for group in &self.docks {
                group.restore_tabs(tabs);
            }
        }
    }

    pub fn save_dock_snapshot(&self, no_session: bool) -> std::io::Result<()> {
        self.dock_restore.save(&self.docks, no_session)
    }

    fn available_floating_dock(&mut self) -> Option<u16> {
        while self.next_floating_dock < u16::MAX {
            let id = self.next_floating_dock;
            self.next_floating_dock += 1;
            if !self.dock_restore.reserves(id)
                && !self.docks.iter().any(|group| group.container() == id)
            {
                return Some(id);
            }
        }
        None
    }

    pub fn apply_dock_move(&mut self) -> bool {
        let Some((source, request)) = self
            .docks
            .iter()
            .enumerate()
            .find_map(|(index, group)| group.take_move().map(|request| (index, request)))
        else {
            return false;
        };
        let target = match request.target {
            MoveTarget::Container(container) => {
                let Some(existing) = self.docks.iter().find(|target| target.container() == container) else { return false };
                if !self.docks[source].transfer_request(existing, request) { return false }
                self.docks.retain(|target| !target.floating() || target.has_clients());
                return true;
            }
            MoveTarget::Dock(edge) => {
                if let Some(existing) = self
                    .docks
                    .iter()
                    .find(|target| !target.floating() && target.edge() == edge)
                {
                    if !self.docks[source].transfer_request(existing, request) {
                        return false;
                    }
                    self.docks
                        .retain(|target| !target.floating() || target.has_clients());
                    return true;
                }
                Group::create(self.owner, edge)
            }
            MoveTarget::Float(point) => {
                if self.docks[source].floating() && request.whole_group {
                    return false;
                }
                let Some(id) = self.available_floating_dock() else {
                    return false;
                };
                if let Some(point) = point {
                    Group::create_floating_at(self.owner, self.docks[source].edge(), id, point)
                } else {
                    Group::create_floating(self.owner, self.docks[source].edge(), id)
                }
            }
        };
        let Some(target) = target else {
            return false;
        };
        if !self.docks[source].transfer_request(&target, request) {
            return false;
        }
        self.docks
            .retain(|target| !target.floating() || target.has_clients());
        self.docks.push(target);
        self.sort_docks();
        true
    }

    fn sort_docks(&mut self) {
        self.docks.sort_by_key(|group| {
            if group.floating() {
                u8::MAX
            } else {
                group.edge().layout_order()
            }
        });
    }

    fn dock_regions(
        &self,
        mut rect: RECT,
        dpi: u32,
        mut visit: impl FnMut(&Group, Region),
    ) -> RECT {
        for (index, group) in self.docks.iter().enumerate() {
            if !group.floating() && group.has_tabs() {
                let opposite = self.docks[index + 1..].iter().any(|other| {
                    !other.floating() && group.edge().opposite(other.edge()) && other.has_tabs()
                });
                let area = group.reserve(&mut rect, dpi, opposite);
                visit(group, area);
            }
        }
        rect
    }

    /// # Safety
    ///
    /// If pointers_allowed, the pointer parameters of handled messages must
    /// reference valid in-process plugin ABI storage on the GUI thread.
    pub unsafe fn message(
        &mut self,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        pointers_allowed: bool,
    ) -> Option<LRESULT> {
        // The thread message hook filters posted pointer messages. Synchronous
        // calls from external threads also cannot use pointers in our address space.
        if !pointers_allowed && lparam != 0 && is_pointer_message(message) {
            return Some(0);
        }
        Some(match message {
            NPPM_GETNPPVERSION => port_version(wparam == 1),
            NPPM_GETWINDOWSVERSION => self.windows,
            NPPM_GETCURRENTNATIVELANGENCODING => {
                windows_sys::Win32::Globalization::CP_UTF8 as LRESULT
            }
            NPPM_ALLOCATESUPPORTED_DEPRECATED => 1,
            NPPM_ALLOCATECMDID => unsafe {
                allocate_id(
                    &mut self.next_command,
                    DYNAMIC_COMMAND_END,
                    wparam,
                    lparam,
                    true,
                )
            },
            NPPM_ALLOCATEMARKER => unsafe {
                allocate_id(&mut self.next_marker, MARKER_END, wparam, lparam, true)
            },
            NPPM_ALLOCATEINDICATOR => unsafe {
                allocate_id(
                    &mut self.next_indicator,
                    INDICATOR_END,
                    wparam,
                    lparam,
                    false,
                )
            },
            NPPM_MODELESSDIALOG => self.modeless_dialog(wparam, lparam),
            NPPM_DMMREGASDCKDLG => (unsafe { self.register_dock(lparam) }) as isize,
            NPPM_DMMSHOW | NPPM_DMMHIDE => {
                self.show_dock(lparam as HWND, message == NPPM_DMMSHOW) as isize
            }
            NPPM_DMMUPDATEDISPINFO => self.redraw_dock(lparam as HWND) as LRESULT,
            NPPM_DMMVIEWOTHERTAB => {
                let Some(name) = (unsafe { wide_name(lparam as *const u16) }) else {
                    return Some(0);
                };
                self.docks
                    .iter()
                    .find_map(|group| {
                        group
                            .find(Some(&name), None)
                            .map(|client| group.show(client, true))
                    })
                    .unwrap_or(false) as LRESULT
            }
            NPPM_DMMGETPLUGINHWNDBYNAME => unsafe { self.find_dock(wparam, lparam) },
            NPPM_GETCURRENTCMDLINE => unsafe {
                copy_wide(&self.command_line, wparam, lparam, CopyResult::Length)
            },
            NPPM_GETNPPDIRECTORY => unsafe {
                copy_path(
                    self.executable.as_deref().and_then(Path::parent),
                    wparam,
                    lparam,
                    CopyResult::LegacyBool,
                    false,
                )
            },
            NPPM_GETNPPFULLFILEPATH => unsafe {
                copy_path(
                    self.executable.as_deref(),
                    wparam,
                    lparam,
                    CopyResult::LegacyBool,
                    false,
                )
            },
            NPPM_GETNPPSETTINGSDIRPATH => unsafe {
                copy_path(
                    self.settings.as_deref(),
                    wparam,
                    lparam,
                    CopyResult::Length,
                    true,
                )
            },
            NPPM_GETPLUGINHOMEPATH => unsafe {
                let path = self
                    .executable
                    .as_deref()
                    .and_then(|executable| crate::plugins::plugin_base(executable).ok())
                    .map(|root| root.join("plugins"));
                copy_path(path.as_deref(), wparam, lparam, CopyResult::Length, false)
            },
            NPPM_GETPLUGINSCONFIGDIR => unsafe {
                let path = self
                    .settings
                    .as_ref()
                    .map(|root| root.join("plugins").join("Config"));
                copy_path(
                    path.as_deref(),
                    wparam,
                    lparam,
                    CopyResult::LengthOrBool,
                    true,
                )
            },
            NPPM_GETSETTINGSONCLOUDPATH => unsafe {
                copy_wide(&[], wparam, lparam, CopyResult::Length)
            },
            // Installed plugins are found under `plugins::plugin_base` only.
            // The application handles theme queries before host dispatch.
            NPPM_GETAPPDATAPLUGINSALLOWED
            | NPPM_ISDARKMODEENABLED
            | NPPM_GETDARKMODECOLORS
            | NPPM_DARKMODESUBCLASSANDTHEME => 0,
            _ => return None,
        })
    }

    fn modeless_dialog(&mut self, action: WPARAM, lparam: LPARAM) -> LRESULT {
        let window = lparam as HWND;
        match action {
            0 if !window.is_null() => {
                self.modeless
                    .retain(|&handle| unsafe { IsWindow(handle) != 0 });
                if self.modeless.contains(&window)
                    || unsafe {
                        GetWindowThreadProcessId(window, std::ptr::null_mut())
                            != GetCurrentThreadId()
                    }
                {
                    return 0;
                }
                self.modeless.push(window);
                lparam
            }
            1 => {
                // Preserve the original handler's result: zero on removal,
                // the handle on a request for a dialog that was not registered.
                if let Some(index) = self.modeless.iter().position(|&handle| handle == window) {
                    self.modeless.remove(index);
                    0
                } else {
                    lparam
                }
            }
            _ => 0,
        }
    }

    unsafe fn register_dock(&mut self, data: LPARAM) -> bool {
        let pointer = data as *const DockedWidgetData;
        if pointer.is_null() || !pointer.is_aligned() || self.owner.is_null() {
            return false;
        }
        let data = unsafe { &*pointer };
        const FLOATING: u32 = 0x8000_0000;
        let mut floating = data.mask & FLOATING != 0;
        let Some(mut edge) = Edge::from_mask(data.mask) else {
            return false;
        };
        self.docks
            .retain(|group| !group.floating() || group.has_clients());
        let client = data.client;
        if client.is_null()
            || client == self.owner
            || unsafe { GetWindowThreadProcessId(client, null_mut()) != GetCurrentThreadId() }
            || self.docks.iter().any(|group| group.contains(client))
        {
            return false;
        }
        let Some(name) = (unsafe { wide_name(data.name) }) else {
            return false;
        };
        let Some(module) = (unsafe { wide_name(data.module) }) else {
            return false;
        };
        let (placement, saved_container, previous_edge) =
            self.dock_restore.placement(&module, data.dialog_id);
        let restored = match placement {
            Some(SavedPlacement::Docked { edge: saved }) => {
                edge = saved;
                floating = false;
                None
            }
            Some(SavedPlacement::Floating { bounds }) => {
                floating = true;
                Some(bounds)
            }
            None => {
                floating |= saved_container.is_some();
                None
            }
        };
        const ICON_TAB: u32 = 1;
        const EXTRA_INFO: u32 = 4;
        const OWN_DARK: u32 = 8;
        let registration = Registration {
            client,
            name,
            module,
            dialog_id: data.dialog_id,
            extra: if data.mask & EXTRA_INFO != 0 {
                unsafe { wide_name(data.extra_info) }
            } else {
                None
            },
            icon: if data.mask & ICON_TAB != 0 {
                data.icon
            } else {
                null_mut()
            },
            own_dark: data.mask & OWN_DARK != 0,
        };
        if floating {
            if let Some(container) = saved_container
                && let Some(group) = self
                    .docks
                    .iter()
                    .find(|group| group.container() == container)
            {
                return group.add(registration);
            }
            let Some(id) = saved_container.or_else(|| self.available_floating_dock()) else {
                return false;
            };
            let edge = previous_edge.unwrap_or(edge);
            let group = if let Some(bounds) = restored {
                Group::create_restored_floating(self.owner, edge, id, bounds)
            } else {
                Group::create_floating(self.owner, edge, id)
            };
            let Some(group) = group else {
                return false;
            };
            if !group.add(registration) {
                return false;
            }
            self.docks.push(group);
            return true;
        }
        if let Some(group) = self
            .docks
            .iter()
            .find(|group| !group.floating() && group.edge() == edge)
        {
            return group.add(registration);
        }
        let Some(group) = Group::create(self.owner, edge) else {
            return false;
        };
        if !group.add(registration) {
            return false;
        }
        self.docks.push(group);
        self.sort_docks();
        true
    }

    fn show_dock(&mut self, client: HWND, show: bool) -> bool {
        self.docks
            .iter()
            .find(|group| group.contains(client))
            .is_some_and(|group| group.show(client, show))
    }

    fn redraw_dock(&self, client: HWND) -> bool {
        self.docks
            .iter()
            .find(|group| group.contains(client))
            .is_some_and(|group| group.redraw(client))
    }

    unsafe fn find_dock(&self, title: WPARAM, module: LPARAM) -> LRESULT {
        let Some(module) = (unsafe { wide_name(module as *const u16) }) else {
            return 0;
        };
        let name = if title == 0 {
            None
        } else {
            let Some(name) = (unsafe { wide_name(title as *const u16) }) else {
                return 0;
            };
            Some(name)
        };
        self.docks
            .iter()
            .find_map(|group| group.find(name.as_deref(), Some(&module)))
            .map_or(0, |client| client as isize)
    }
}

// ABI from PowerEditor/src/WinControls/DockingWnd/Docking.h.
#[repr(C)]
struct DockedWidgetData {
    client: HWND,
    name: *const u16,
    dialog_id: i32,
    mask: u32,
    icon: HICON,
    extra_info: *const u16,
    floating_rect: RECT,
    previous_container: i32,
    module: *const u16,
}

unsafe fn wide_name(pointer: *const u16) -> Option<String> {
    if pointer.is_null() || !pointer.is_aligned() {
        return None;
    }
    let len = (0..1024).find(|&index| unsafe { pointer.add(index).read() == 0 })?;
    if len == 0 {
        return None;
    }
    let units = unsafe { std::slice::from_raw_parts(pointer, len) };
    String::from_utf16(units).ok()
}

unsafe fn allocate_id(
    next: &mut u16,
    end: u16,
    requested: WPARAM,
    lparam: LPARAM,
    zero_on_failure: bool,
) -> LRESULT {
    let output = lparam as *mut i32;
    if output.is_null() || !output.is_aligned() {
        return 0;
    }
    let limit = u16::try_from(requested)
        .ok()
        .filter(|&count| count > 0)
        .and_then(|count| next.checked_add(count))
        .filter(|&limit| limit <= end);
    let Some(limit) = limit else {
        if zero_on_failure {
            unsafe { output.write(0) };
        }
        return 0;
    };
    unsafe { output.write(i32::from(*next)) };
    *next = limit;
    1
}

#[derive(Clone, Copy)]
enum CopyResult {
    Length,
    LengthOrBool,
    LegacyBool,
}

unsafe fn copy_path(
    path: Option<&Path>,
    capacity: WPARAM,
    destination: LPARAM,
    result: CopyResult,
    ensure_directory: bool,
) -> LRESULT {
    let Some(path) = path else {
        return 0;
    };
    let units: Vec<_> = path.as_os_str().encode_wide().collect();
    if ensure_directory
        && destination != 0
        && capacity > units.len()
        && fs::create_dir_all(path).is_err()
    {
        return 0;
    }
    unsafe { copy_wide(&units, capacity, destination, result) }
}

unsafe fn copy_wide(
    units: &[u16],
    capacity: WPARAM,
    destination: LPARAM,
    result: CopyResult,
) -> LRESULT {
    if destination == 0 {
        return if matches!(result, CopyResult::LegacyBool) {
            0
        } else {
            units.len() as isize
        };
    }
    let output = destination as *mut u16;
    // Legacy directory queries permitted zero for callers using MAX_PATH.
    // Keep that behavior without copying a longer name into the old buffer.
    let capacity = if capacity == 0 && matches!(result, CopyResult::LegacyBool) {
        LEGACY_PATH_UNITS
    } else {
        capacity
    };
    if capacity <= units.len() || !output.is_aligned() {
        return 0;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(units.as_ptr(), output, units.len());
        output.add(units.len()).write(0);
    }
    if matches!(result, CopyResult::Length) {
        units.len() as isize
    } else {
        1
    }
}

fn port_version(padded: bool) -> LRESULT {
    let major = env!("CARGO_PKG_VERSION_MAJOR").parse::<u16>().unwrap_or(0);
    let minor = env!("CARGO_PKG_VERSION_MINOR");
    let patch = env!("CARGO_PKG_VERSION_PATCH");
    let auxiliary = format!("{minor}{patch}");
    let digits = auxiliary.len();
    let mut low = auxiliary.parse::<u16>().unwrap_or(0);
    if padded && digits < 3 {
        low *= 10_u16.pow((3 - digits) as u32);
    }
    (u32::from(major) << 16 | u32::from(low)) as isize
}

fn command_line_arguments() -> Vec<u16> {
    let ptr = unsafe { GetCommandLineW() };
    if ptr.is_null() {
        return Vec::new();
    }
    let mut end = 0;
    while unsafe { ptr.add(end).read() } != 0 {
        end += 1;
    }
    let command_line = unsafe { std::slice::from_raw_parts(ptr, end) };
    let space = |unit: u16| unit == u16::from(b' ') || unit == u16::from(b'\t');
    let mut quoted = false;
    let mut first = 0;
    while let Some(&unit) = command_line.get(first) {
        if unit == u16::from(b'"') {
            quoted = !quoted;
        } else if !quoted && space(unit) {
            break;
        }
        first += 1;
    }
    while command_line.get(first).is_some_and(|&unit| space(unit)) {
        first += 1;
    }
    command_line[first..].to_vec()
}

fn windows_version() -> LRESULT {
    // Values from the winVer enum in Notepad_plus_msgs.h.
    match windows_build() {
        Some((10, _, 22_000..)) => 15,
        Some((10, _, _)) => 14,
        Some((6, 3, _)) => 13,
        Some((6, 2, _)) => 12,
        Some((6, 1, _)) => 11,
        Some((6, 0, _)) => 10,
        _ => 0,
    }
}

pub(crate) fn windows_build() -> Option<(u32, u32, u32)> {
    #[repr(C)]
    struct Version {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform: u32,
        service_pack: [u16; 128],
    }
    type RawExport = unsafe extern "system" fn() -> isize;
    type RtlGetVersion = unsafe extern "system" fn(*mut Version) -> i32;

    let library = unsafe { GetModuleHandleW(w!("ntdll.dll")) };
    if library.is_null() {
        return None;
    }
    let function = unsafe { GetProcAddress(library, c"RtlGetVersion".as_ptr().cast()) }?;
    let get_version = unsafe { std::mem::transmute::<RawExport, RtlGetVersion>(function) };
    let mut version = Version {
        size: size_of::<Version>() as u32,
        major: 0,
        minor: 0,
        build: 0,
        platform: 0,
        service_pack: [0; 128],
    };
    (unsafe { get_version(&mut version) } == 0).then_some((
        version.major,
        version.minor,
        version.build,
    ))
}
