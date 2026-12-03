use std::fmt::Write;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HINSTANCE, HWND};
use windows_sys::Win32::Graphics::Gdi::{DEFAULT_GUI_FONT, GetStockObject};
use windows_sys::Win32::Security::Cryptography::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{BST_CHECKED, EM_SETLIMITTEXT, IsDlgButtonChecked};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::{PCWSTR, w};

use crate::editor::Editor;

const TEXT_INPUT: i32 = 1931;
const EACH_LINE: i32 = 1932;
const TEXT_RESULT: i32 = 1933;
const COPY_TEXT: i32 = 1934;
const FILE_INPUT: i32 = 1921;
const BROWSE: i32 = 1922;
const FILE_RESULT: i32 = 1923;
const COPY_FILE: i32 = 1924;
const MAX_TEXT_UNITS: usize = 1024 * 1024;
const MAX_RESULT_BYTES: usize = 8 * 1024 * 1024;

pub const FIRST: u16 = 48501;
pub const LAST: u16 = 48512;
pub const MENUS: [(u16, &str, &str); 4] = [
    (48501, "MD5", "tools-md5"),
    (48507, "SHA-1", "tools-sha1"),
    (48504, "SHA-256", "tools-sha256"),
    (48510, "SHA-512", "tools-sha512"),
];

#[derive(Clone, Copy)]
struct Algorithm {
    name: &'static str,
    windows_id: PCWSTR,
    bytes: u32,
}

const SHA256: Algorithm = Algorithm {
    name: "SHA-256",
    windows_id: BCRYPT_SHA256_ALGORITHM,
    bytes: 32,
};

const ALGORITHMS: [Algorithm; 4] = [
    Algorithm {
        name: "MD5",
        windows_id: BCRYPT_MD5_ALGORITHM,
        bytes: 16,
    },
    SHA256,
    Algorithm {
        name: "SHA-1",
        windows_id: BCRYPT_SHA1_ALGORITHM,
        bytes: 20,
    },
    Algorithm {
        name: "SHA-512",
        windows_id: BCRYPT_SHA512_ALGORITHM,
        bytes: 64,
    },
];

pub(crate) fn sha256(bytes: &[u8]) -> io::Result<String> {
    sha256_reader(bytes)
}

pub(crate) fn sha256_reader(reader: impl Read) -> io::Result<String> {
    Provider::open(SHA256)?.digest(reader, SHA256)
}

#[derive(Default)]
pub struct HashTools {
    windows: [[HWND; 2]; 4],
}

impl HashTools {
    pub fn dialogs(&self) -> [HWND; 8] {
        std::array::from_fn(|index| {
            let dialog = self.windows[index / 2][index % 2];
            if unsafe { IsWindowVisible(dialog) } != 0 {
                dialog
            } else {
                null_mut()
            }
        })
    }

    pub fn command(&mut self, command: u16, owner: HWND, editor: &Editor) -> io::Result<()> {
        let offset = usize::from(command - FIRST);
        let algorithm = offset / 3;
        let operation = offset % 3;
        if operation == 2 {
            return copy_selection(owner, editor.hwnd(), ALGORITHMS[algorithm]);
        }
        let slot = &mut self.windows[algorithm][operation];
        if slot.is_null() {
            *slot = create_dialog(owner, algorithm, operation == 1)?;
        }
        unsafe {
            ShowWindow(*slot, SW_SHOW);
            SetForegroundWindow(*slot);
        }
        Ok(())
    }
}

struct Provider(BCRYPT_ALG_HANDLE);

impl Provider {
    fn open(algorithm: Algorithm) -> io::Result<Self> {
        let mut provider = null_mut();
        checked(unsafe {
            BCryptOpenAlgorithmProvider(&mut provider, algorithm.windows_id, null(), 0)
        })?;
        Ok(Self(provider))
    }

    fn hash(&self) -> io::Result<Hash> {
        let mut handle = null_mut();
        checked(unsafe { BCryptCreateHash(self.0, &mut handle, null_mut(), 0, null(), 0, 0) })?;
        Ok(Hash(handle))
    }

    fn digest(&self, reader: impl Read, algorithm: Algorithm) -> io::Result<String> {
        let mut reader = reader;
        let hash = self.hash()?;
        let mut buffer = [0; 64 * 1024];
        loop {
            match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(length) => hash.update(&buffer[..length])?,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            }
        }
        hash.finish(algorithm)
    }
}

impl Drop for Provider {
    fn drop(&mut self) {
        unsafe { BCryptCloseAlgorithmProvider(self.0, 0) };
    }
}

struct Hash(BCRYPT_HASH_HANDLE);

impl Hash {
    fn update(&self, bytes: &[u8]) -> io::Result<()> {
        for chunk in bytes.chunks(64 * 1024) {
            checked(unsafe { BCryptHashData(self.0, chunk.as_ptr(), chunk.len() as u32, 0) })?;
        }
        Ok(())
    }

    fn finish(self, algorithm: Algorithm) -> io::Result<String> {
        let mut bytes = [0; 64];
        checked(unsafe { BCryptFinishHash(self.0, bytes.as_mut_ptr(), algorithm.bytes, 0) })?;
        let mut result = String::with_capacity(algorithm.bytes as usize * 2);
        for byte in &bytes[..algorithm.bytes as usize] {
            let _ = write!(result, "{byte:02x}");
        }
        Ok(result)
    }
}

impl Drop for Hash {
    fn drop(&mut self) {
        unsafe { BCryptDestroyHash(self.0) };
    }
}

fn checked(status: i32) -> io::Result<()> {
    if status < 0 {
        Err(io::Error::other(format!(
            "Windows could not compute the digest (status {status:#010x})"
        )))
    } else {
        Ok(())
    }
}

fn copy_selection(owner: HWND, editor: HWND, algorithm: Algorithm) -> io::Result<()> {
    let send = |message, wparam, lparam| unsafe { SendMessageW(editor, message, wparam, lparam) };
    if send(2570, 0, 0) != 1 {
        // SCI_GETSELECTIONS
        return Ok(());
    }
    let start = send(2143, 0, 0).max(0) as usize;
    let end = send(2145, 0, 0).max(0) as usize;
    if start >= end {
        return Ok(());
    }
    let provider = Provider::open(algorithm)?;
    let hash = provider.hash()?;
    for offset in (start..end).step_by(64 * 1024) {
        let length = (end - offset).min(64 * 1024);
        let pointer = send(2643, offset, length as isize) as *const u8; // SCI_GETRANGEPOINTER
        if pointer.is_null() {
            return Err(io::Error::other("Could not read the selected text"));
        }
        hash.update(unsafe { std::slice::from_raw_parts(pointer, length) })?;
    }
    crate::navigation::write_clipboard(owner, &hash.finish(algorithm)?)
}

#[repr(C, align(4))]
struct Template {
    header: DLGTEMPLATE,
    menu: u16,
    class: u16,
    title: u16,
}

fn create_dialog(owner: HWND, algorithm: usize, files: bool) -> io::Result<HWND> {
    let template = Template {
        header: DLGTEMPLATE {
            style: WS_POPUP | WS_CAPTION | WS_SYSMENU | DS_MODALFRAME as u32 | DS_CENTER as u32,
            cx: 342,
            cy: 210,
            ..Default::default()
        },
        menu: 0,
        class: 0,
        title: 0,
    };
    let options = (algorithm + 1) | (usize::from(files) << 4);
    let dialog = unsafe {
        CreateDialogIndirectParamW(
            GetModuleHandleW(null()),
            &template.header,
            owner,
            Some(dialog_proc),
            options as isize,
        )
    };
    if dialog.is_null() {
        return Err(io::Error::last_os_error());
    }
    if unsafe { GetDlgItem(dialog, if files { FILE_RESULT } else { TEXT_RESULT }) }.is_null() {
        unsafe { DestroyWindow(dialog) };
        return Err(io::Error::other(
            "Could not create the hash dialog controls",
        ));
    }
    crate::dark_mode::style_dialog(dialog);
    Ok(dialog)
}

unsafe extern "system" fn dialog_proc(
    window: HWND,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, lparam as _) };
        let options = lparam as usize;
        initialize(window, ALGORITHMS[(options & 0xf) - 1], options & 0x10 != 0);
        return 1;
    }
    if message == WM_CLOSE || (message == WM_COMMAND && wparam as u16 == IDCANCEL as u16) {
        unsafe { ShowWindow(window, SW_HIDE) };
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    let options = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as usize;
    let Some(algorithm) = (options & 0xf)
        .checked_sub(1)
        .and_then(|index| ALGORITHMS.get(index))
        .copied()
    else {
        return 0;
    };
    let result = match i32::from(wparam as u16) {
        TEXT_INPUT if (wparam >> 16) as u16 == EN_CHANGE as u16 => update_text(window, algorithm),
        EACH_LINE => update_text(window, algorithm),
        BROWSE => update_files(window, algorithm),
        COPY_FILE | COPY_TEXT => {
            let result = if options & 0x10 != 0 {
                FILE_RESULT
            } else {
                TEXT_RESULT
            };
            let text = read_control(window, result, MAX_RESULT_BYTES);
            if text.is_empty() {
                Ok(())
            } else {
                crate::navigation::write_clipboard(window, &text)
            }
        }
        _ => return 0,
    };
    if let Err(error) = result {
        if options & 0x10 != 0 {
            crate::app::show_error(window, "Could not compute the file digest", &error);
        } else {
            set_text(window, TEXT_RESULT, &error.to_string());
        }
    }
    1
}

fn initialize(window: HWND, algorithm: Algorithm, files: bool) {
    let title = wide(format!(
        "{} from {}",
        algorithm.name,
        if files { "Files" } else { "Text" }
    ));
    unsafe { SetWindowTextW(window, title.as_ptr()) };
    let edit = WS_BORDER | WS_VSCROLL | ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32 | WS_TABSTOP;
    let (input, result, copy) = if files {
        (FILE_INPUT, FILE_RESULT, COPY_FILE)
    } else {
        (TEXT_INPUT, TEXT_RESULT, COPY_TEXT)
    };
    let field = control(
        window,
        w!("EDIT"),
        w!(""),
        input,
        [8, 29, 326, 62],
        edit | if files { ES_READONLY as u32 } else { 0 },
    );
    unsafe { SendMessageW(field, EM_SETLIMITTEXT, MAX_TEXT_UNITS, 0) };
    control(
        window,
        w!("EDIT"),
        w!(""),
        result,
        [8, 100, 326, 76],
        edit | ES_READONLY as u32,
    );
    if files {
        control(
            window,
            w!("BUTTON"),
            w!("Choose &Files..."),
            BROWSE,
            [8, 7, 94, 16],
            WS_TABSTOP,
        );
    } else {
        control(
            window,
            w!("BUTTON"),
            w!("Generate for each &line"),
            EACH_LINE,
            [8, 7, 150, 16],
            WS_TABSTOP | BS_AUTOCHECKBOX as u32,
        );
    }
    control(
        window,
        w!("BUTTON"),
        w!("&Copy to Clipboard"),
        copy,
        [164, 185, 96, 16],
        WS_TABSTOP,
    );
    control(
        window,
        w!("BUTTON"),
        w!("Close"),
        IDCANCEL,
        [268, 185, 66, 16],
        WS_TABSTOP,
    );
}

fn control(
    window: HWND,
    class: PCWSTR,
    text: PCWSTR,
    id: i32,
    [x, y, w, h]: [i32; 4],
    style: u32,
) -> HWND {
    let mut bounds = windows_sys::Win32::Foundation::RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    };
    unsafe {
        MapDialogRect(window, &mut bounds);
        let child = CreateWindowExW(
            0,
            class,
            text,
            WS_CHILD | WS_VISIBLE | style,
            bounds.left,
            bounds.top,
            bounds.right - bounds.left,
            bounds.bottom - bounds.top,
            window,
            id as usize as HMENU,
            GetModuleHandleW(null()) as HINSTANCE,
            null(),
        );
        SendMessageW(
            child,
            WM_SETFONT,
            GetStockObject(DEFAULT_GUI_FONT) as usize,
            1,
        );
        child
    }
}

fn update_text(window: HWND, algorithm: Algorithm) -> io::Result<()> {
    let input = read_control(window, TEXT_INPUT, MAX_TEXT_UNITS);
    if input.is_empty() {
        set_text(window, TEXT_RESULT, "");
        return Ok(());
    }
    let provider = Provider::open(algorithm)?;
    let mut output = String::new();
    if unsafe { IsDlgButtonChecked(window, EACH_LINE) } == BST_CHECKED {
        for line in input.split_terminator('\n') {
            let line = line.strip_suffix('\r').unwrap_or(line);
            if !line.is_empty() {
                let hash = provider.hash()?;
                hash.update(line.as_bytes())?;
                output.push_str(&hash.finish(algorithm)?);
            }
            output.push_str("\r\n");
            if output.len() > MAX_RESULT_BYTES {
                return Err(io::Error::other(
                    "There are too many lines to display every digest",
                ));
            }
        }
    } else {
        let hash = provider.hash()?;
        hash.update(input.as_bytes())?;
        output = hash.finish(algorithm)?;
    }
    set_text(window, TEXT_RESULT, &output);
    Ok(())
}

fn update_files(window: HWND, algorithm: Algorithm) -> io::Result<()> {
    let files =
        crate::app::file_dialog_with_title(window, false, None, w!("Choose Files to Hash"))?;
    if files.is_empty() {
        return Ok(());
    }
    let provider = Provider::open(algorithm)?;
    let mut paths = String::new();
    let mut output = String::new();
    for path in files {
        let digest = provider.digest(File::open(&path)?, algorithm)?;
        let name = path
            .file_name()
            .unwrap_or_else(|| Path::as_os_str(&path))
            .to_string_lossy();
        let _ = write!(paths, "{}\r\n", path.display());
        let _ = write!(output, "{digest}  {name}\r\n");
    }
    set_text(window, FILE_INPUT, &paths);
    set_text(window, FILE_RESULT, &output);
    Ok(())
}

fn read_control(window: HWND, id: i32, maximum: usize) -> String {
    let control = unsafe { GetDlgItem(window, id) };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut text = vec![0; length.min(maximum) + 1];
    let used =
        unsafe { GetWindowTextW(control, text.as_mut_ptr(), text.len() as i32) }.max(0) as usize;
    String::from_utf16_lossy(&text[..used])
}

fn set_text(window: HWND, id: i32, text: &str) {
    let text = wide(text);
    unsafe { SetDlgItemTextW(window, id, text.as_ptr()) };
}

fn wide(value: impl AsRef<str>) -> Vec<u16> {
    value.as_ref().encode_utf16().chain([0]).collect()
}
