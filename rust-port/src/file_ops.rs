use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf, Prefix};
use std::process::Command;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{E_FAIL, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, HWND};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
};
use windows_sys::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows_sys::Win32::UI::Shell::Common::ITEMIDLIST;
use windows_sys::Win32::UI::Shell::{
    FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_NORECURSION,
    ASSOCF_INIT_IGNOREUNKNOWN, ASSOCF_IS_PROTOCOL, ASSOCSTR_PROGID, AssocQueryStringW,
    FOF_WANTNUKEWARNING, PathMatchSpecW, SEE_MASK_CLASSNAME, SEE_MASK_FLAG_NO_UI, SHELLEXECUTEINFOW,
    SHFILEOPSTRUCTW, SHFileOperationW, SHOpenFolderAndSelectItems, SHParseDisplayName, ShellExecuteExW,
    ShellExecuteW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, SW_SHOWNORMAL, WM_APP};
use windows_sys::core::w;

use crate::file_rename::FileState;

pub const EXPLORER_FAILURE_MESSAGE: u32 = WM_APP + 24;

pub fn startup_files(path: &Path, recursive: bool) -> io::Result<Option<Vec<PathBuf>>> {
    let wildcard = |name: &OsStr| name.encode_wide().any(|unit| matches!(unit, 42 | 63));
    let full = std::path::absolute(path)?;
    let (directory, pattern, recursive) =
        if let Some(pattern) = full.file_name().filter(|name| wildcard(name)) {
            let directory = full.parent().ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Wildcard path has no directory",
                )
            })?;
            if directory.components().any(
            |component| matches!(component, std::path::Component::Normal(name) if wildcard(name)),
        ) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Wildcards must be in the file name",
            ));
        }
            (directory, wide(pattern), recursive)
        } else if full.is_dir() {
            (full.as_path(), wide(OsStr::new("*")), true)
        } else {
            return Ok(None);
        };

    let mut pending = vec![std::fs::read_dir(directory)?];
    let mut files = Vec::new();
    while let Some(entries) = pending.last_mut() {
        let Some(entry) = entries.next() else {
            pending.pop();
            continue;
        };
        let Ok(entry) = entry else { continue };
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let attributes = metadata.file_attributes();
        if attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            continue;
        }
        if metadata.is_dir() && recursive && attributes & FILE_ATTRIBUTE_HIDDEN == 0 {
            if let Ok(children) = std::fs::read_dir(entry.path()) {
                pending.push(children);
            }
        } else if metadata.is_file() {
            let name = wide(&entry.file_name());
            if unsafe { PathMatchSpecW(name.as_ptr(), pattern.as_ptr()) } != 0 {
                files.push(entry.path());
            }
        }
    }
    files.sort_unstable();
    Ok(Some(files))
}

pub struct RecycleTarget {
    path: PathBuf,
    resolved: PathBuf,
    state: FileState,
}

impl RecycleTarget {
    pub fn capture(path: &Path) -> io::Result<Self> {
        let path = recycle_shell_path(&std::path::absolute(path)?)?;
        let file = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(&path)?;
        let state = FileState::read(&file)?;
        let resolved = fs::canonicalize(&path)?;
        Ok(Self {
            path,
            resolved,
            state,
        })
    }

    pub fn lock(&self) -> io::Result<File> {
        let file = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(&self.path)?;
        if FileState::read(&file)? != self.state || fs::canonicalize(&self.path)? != self.resolved {
            return Err(io::Error::other(
                "The file changed while waiting for recycle confirmation",
            ));
        }
        Ok(file)
    }

    pub fn recycle(&self, owner: HWND) -> io::Result<bool> {
        // The shell needs delete sharing, so verify the pathname immediately
        // before handing it to the shell and keep ordinary writes blocked.
        let _lock = self.lock()?;
        recycle(owner, &self.path)
    }
}

fn recycle_shell_path(path: &Path) -> io::Result<PathBuf> {
    let unsupported = || {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "The Windows Recycle Bin cannot handle this file path",
        )
    };
    // SHFileOperation rejects verbatim syntax even for an ordinary short path.
    // Validate components before converting, since some verbatim names have no
    // equivalent ordinary Win32 spelling.
    let mut components = path.components();
    let Some(Component::Prefix(prefix)) = components.next() else {
        return Err(unsupported());
    };
    let mut ordinary = match prefix.kind() {
        Prefix::Disk(drive) | Prefix::VerbatimDisk(drive) => {
            PathBuf::from(format!("{}:\\", char::from(drive)))
        }
        Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share)
            if valid_shell_characters(server) && valid_shell_characters(share) =>
        {
            let mut root = OsString::from(r"\\");
            root.push(server);
            root.push("\\");
            root.push(share);
            root.push("\\");
            PathBuf::from(root)
        }
        _ => return Err(unsupported()),
    };
    if components.next() != Some(Component::RootDir) {
        return Err(unsupported());
    }
    for component in components {
        match component {
            Component::Normal(name) if ordinary_shell_component(name) => ordinary.push(name),
            _ => return Err(unsupported()),
        }
    }
    if ordinary.file_name().is_none() || ordinary.as_os_str().encode_wide().count() >= 260 {
        return Err(unsupported());
    }
    Ok(ordinary)
}

fn valid_shell_characters(name: &OsStr) -> bool {
    !name.is_empty()
        && !name
            .encode_wide()
            .any(|unit| matches!(unit, 0..=31 | 34 | 42 | 47 | 58 | 60 | 62 | 63 | 92 | 124))
}

fn ordinary_shell_component(name: &OsStr) -> bool {
    if !valid_shell_characters(name) || matches!(name.encode_wide().last(), Some(32 | 46)) {
        return false;
    }
    let name = name.to_string_lossy();
    let base = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    !matches!(
        base.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) && !base
        .strip_prefix("COM")
        .or_else(|| base.strip_prefix("LPT"))
        .is_some_and(|suffix| {
            matches!(
                suffix,
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
}

fn recycle(owner: HWND, path: &Path) -> io::Result<bool> {
    let mut source = wide(path.as_os_str());
    source.push(0); // The shell requires a double-NUL terminated path list.
    let mut operation = SHFILEOPSTRUCTW {
        hwnd: owner,
        wFunc: FO_DELETE,
        pFrom: source.as_ptr(),
        fFlags: (FOF_ALLOWUNDO
            | FOF_NOCONFIRMATION
            | FOF_NOERRORUI
            | FOF_NORECURSION
            | FOF_WANTNUKEWARNING) as _,
        ..Default::default()
    };
    let result = unsafe { SHFileOperationW(&mut operation) };
    if operation.fAnyOperationsAborted != 0 {
        Ok(false)
    } else if result == 0 {
        Ok(true)
    } else {
        Err(io::Error::other(format!(
            "Windows could not move the file to the Recycle Bin (shell error {result:#x})"
        )))
    }
}

pub enum OpenWith {
    Explorer,
    DefaultViewer,
    CommandPrompt,
    PowerShell,
}

pub fn open(owner: HWND, path: &Path, mode: OpenWith) -> io::Result<()> {
    let directory = path.parent().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "File has no containing folder")
    })?;
    match mode {
        OpenWith::DefaultViewer => launch(owner, path, directory),
        OpenWith::Explorer => open_explorer(owner, path, directory),
        OpenWith::CommandPrompt => {
            open_directory_shell(owner, directory, false)
        }
        OpenWith::PowerShell => {
            open_directory_shell(owner, directory, true)
        }
    }
}

pub fn open_directory_shell(owner: HWND, directory: &Path, powershell: bool) -> io::Result<()> {
    if !directory.is_dir() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "The selected workspace folder is unavailable"));
    }
    let program = system_folder(GetSystemDirectoryW)?.join(if powershell {
        r"WindowsPowerShell\v1.0\powershell.exe"
    } else {
        "cmd.exe"
    });
    // Pass the folder as the working directory, never interpolate its name
    // into shell commands (paths may contain quotes, &, %, or parentheses).
    launch(owner, &program, directory)
}

fn open_explorer(owner: HWND, path: &Path, directory: &Path) -> io::Result<()> {
    let owner = owner as usize;
    let path = path.to_owned();
    let directory = directory.to_owned();
    std::thread::Builder::new()
        .name("notex-explorer".to_owned())
        .spawn(move || {
            if let Err(error) = show_explorer_item(owner as HWND, &path, &directory) {
                let code = error.raw_os_error().unwrap_or(E_FAIL);
                unsafe {
                    PostMessageW(
                        owner as HWND,
                        EXPLORER_FAILURE_MESSAGE,
                        code as isize as usize,
                        0,
                    )
                };
            }
        })
        .map(drop)
}

fn show_explorer_item(owner: HWND, path: &Path, directory: &Path) -> io::Result<()> {
    let _apartment = ExplorerApartment::new()?;
    let Some(item) = ExplorerItem::parse(path)? else {
        return launch(owner, directory, directory);
    };
    let result = unsafe { SHOpenFolderAndSelectItems(item.0, 0, null(), 0) };
    if shell_missing(result) {
        launch(owner, directory, directory)
    } else if result < 0 {
        Err(shell_error(result))
    } else {
        Ok(())
    }
}

struct ExplorerApartment;

impl ExplorerApartment {
    fn new() -> io::Result<Self> {
        let result = unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) };
        if result < 0 {
            Err(shell_error(result))
        } else {
            Ok(Self)
        }
    }
}

impl Drop for ExplorerApartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

struct ExplorerItem(*mut ITEMIDLIST);

impl ExplorerItem {
    fn parse(path: &Path) -> io::Result<Option<Self>> {
        if !path.try_exists()? {
            return Ok(None);
        }
        let name = wide(path.as_os_str());
        let mut item = null_mut();
        let result =
            unsafe { SHParseDisplayName(name.as_ptr(), null_mut(), &mut item, 0, null_mut()) };
        if shell_missing(result) {
            Ok(None)
        } else if result < 0 {
            Err(shell_error(result))
        } else if item.is_null() {
            Err(shell_error(E_FAIL))
        } else {
            Ok(Some(Self(item)))
        }
    }
}

impl Drop for ExplorerItem {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(self.0.cast()) };
    }
}

fn shell_missing(result: i32) -> bool {
    matches!(result as u32, 0x8007_0002 | 0x8007_0003)
}

fn shell_error(result: i32) -> io::Error {
    let code = result as u32;
    let code = if code & 0xffff_0000 == 0x8007_0000 {
        (code & 0xffff) as i32
    } else {
        result
    };
    io::Error::from_raw_os_error(code)
}

fn system_folder(read: unsafe extern "system" fn(*mut u16, u32) -> u32) -> io::Result<PathBuf> {
    let mut units = vec![0; 32_768];
    let length = unsafe { read(units.as_mut_ptr(), units.len() as u32) } as usize;
    if length == 0 {
        return Err(io::Error::last_os_error());
    }
    if length >= units.len() {
        return Err(io::Error::other("Windows directory path is too long"));
    }
    Ok(PathBuf::from(OsString::from_wide(&units[..length])))
}

pub const BROWSERS: &[(u16, &str, &str)] = &[
    (44100, "Firefox", "firefox.exe"),
    (44101, "Chrome", "chrome.exe"),
    (44102, "Edge", "msedge.exe"),
    (44103, "Internet Explorer", "iexplore.exe"),
];

/// The browser that opens web addresses, unlike `BROWSERS`, which name one each.
pub const DEFAULT_BROWSER: u16 = 44210;

pub fn is_html(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("html") || extension.eq_ignore_ascii_case("htm"))
}

/// Opens a file in the browser that the user chose for web addresses. What opens `.html`
/// files can be an editor, this one included.
pub fn open_in_default_browser(owner: HWND, path: &Path) -> io::Result<()> {
    let path = wide(browser_file(path)?.as_os_str());
    let class = default_browser_class()?;
    let mut launch = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_CLASSNAME | SEE_MASK_FLAG_NO_UI,
        hwnd: owner,
        lpVerb: w!("open"),
        lpFile: path.as_ptr(),
        lpClass: class.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    if unsafe { ShellExecuteExW(&mut launch) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// The registered class of the browser for web addresses, with its final NUL.
fn default_browser_class() -> io::Result<Vec<u16>> {
    let mut class = vec![0u16; 1024];
    let mut length = class.len() as u32;
    let status = unsafe {
        AssocQueryStringW(
            ASSOCF_IS_PROTOCOL | ASSOCF_INIT_IGNOREUNKNOWN,
            ASSOCSTR_PROGID,
            w!("https"),
            null(),
            class.as_mut_ptr(),
            &mut length,
        )
    };
    class.truncate(length as usize);
    if status != 0 || class.len() < 2 || class.last() != Some(&0) {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "No default browser is set on this system.",
        ));
    }
    Ok(class)
}

/// The full path of a file that a browser can be given.
fn browser_file(path: &Path) -> io::Result<PathBuf> {
    let path = std::path::absolute(path)?;
    if path
        .as_os_str()
        .encode_wide()
        .any(|unit| matches!(unit, 0..=31 | 34))
        || !fs::metadata(&path)?.is_file()
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Expected an existing file",
        ));
    }
    Ok(path)
}

pub fn open_in_browser(owner: HWND, id: u16, path: &Path) -> io::Result<()> {
    launch_browser(id, path, machine_browser_path, |path| {
        let path = wide(path.as_os_str());
        // Legacy Edge's fixed app identity expects an unquoted file parameter.
        let result = unsafe {
            ShellExecuteW(
                owner,
                w!("open"),
                w!("shell:Appsfolder\\Microsoft.MicrosoftEdge_8wekyb3d8bbwe!MicrosoftEdge"),
                path.as_ptr(),
                null(),
                SW_SHOWNORMAL,
            )
        } as isize;
        if result > 32 {
            Ok(())
        } else {
            Err(io::Error::other(format!(
                "Legacy Edge could not open the file (Shell error {result})."
            )))
        }
    })
}

fn launch_browser(
    id: u16,
    path: &Path,
    discover: impl FnOnce(&str) -> io::Result<Option<PathBuf>>,
    legacy_edge: impl FnOnce(&Path) -> io::Result<()>,
) -> io::Result<()> {
    let &(_, name, executable) = BROWSERS
        .iter()
        .find(|&&(candidate, _, _)| candidate == id)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Unknown browser command"))?;
    let path = browser_file(path)?;
    if let Some(program) = discover(executable)? {
        if !program.is_absolute()
            || program
                .file_name()
                .is_none_or(|leaf| !leaf.eq_ignore_ascii_case(executable))
            || !fs::metadata(&program)?.is_file()
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Invalid registered browser executable",
            ));
        }
        Command::new(program).arg(path).spawn()?;
        Ok(())
    } else if id == 44102 {
        legacy_edge(&path)
    } else {
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("{name} is not registered on this system."),
        ))
    }
}

fn machine_browser_path(executable: &str) -> io::Result<Option<PathBuf>> {
    let key = wide(OsStr::new(&format!(
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{executable}"
    )));
    let mut units = vec![0u16; 32_768];
    let mut size = (units.len() * size_of::<u16>()) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            null(),
            RRF_RT_REG_SZ,
            null_mut(),
            units.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if matches!(status, ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) {
        return Ok(None);
    }
    if status != 0 {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    if !(size as usize).is_multiple_of(size_of::<u16>()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid browser registration length",
        ));
    }
    let length = size as usize / size_of::<u16>();
    let value = units
        .get(..length)
        .and_then(|units| units.strip_suffix(&[0]))
        .filter(|units| !units.is_empty() && !units.contains(&0))
        .ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "Invalid browser registration")
        })?;
    let value = value
        .strip_prefix(&[34])
        .and_then(|units| units.strip_suffix(&[34]))
        .unwrap_or(value);
    if value.iter().any(|&unit| matches!(unit, 0..=31 | 34)) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid browser registration",
        ));
    }
    Ok(Some(PathBuf::from(OsString::from_wide(value))))
}

fn launch(owner: HWND, program: &Path, directory: &Path) -> io::Result<()> {
    let program = wide(program.as_os_str());
    let directory = wide(directory.as_os_str());
    let result = unsafe {
        ShellExecuteW(
            owner,
            w!("open"),
            program.as_ptr(),
            null(),
            directory.as_ptr(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if result <= 32 {
        return Err(io::Error::other(format!(
            "Windows could not open the item (shell error {result})"
        )));
    }
    Ok(())
}

fn wide(value: &OsStr) -> Vec<u16> {
    value.encode_wide().chain([0]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_NORMAL, FILE_ATTRIBUTE_SYSTEM, SetFileAttributesW,
    };

    #[test]
    fn recycle_preflight_refuses_unsafe_shell_paths() {
        for value in [
            r"\\.\C:\ordinary.txt",
            r"\\?\C:\draft.txt.",
            r"C:\draft.txt:stream",
            r"C:\folder:stream\file.txt",
            r"C:\draft*.txt",
            r"C:\folder\NUL.txt",
        ] {
            assert!(recycle_shell_path(Path::new(value)).is_err(), "{value}");
        }
        assert!(recycle_shell_path(&Path::new(r"C:\").join("a".repeat(260))).is_err());
    }

    #[test]
    fn recycle_preflight_preserves_unc_without_network_io() -> io::Result<()> {
        let ordinary = Path::new(r"\\notex-no-remote\share\folder\문서.txt");
        let verbatim = Path::new(r"\\?\UNC\notex-no-remote\share\folder\문서.txt");
        assert_eq!(recycle_shell_path(ordinary)?, ordinary);
        assert_eq!(recycle_shell_path(verbatim)?, ordinary);
        assert!(recycle_shell_path(Path::new(r"\\notex-no-remote\share")).is_err());
        Ok(())
    }

    #[test]
    fn recycle_preflight_accepts_short_verbatim_hidden_system_file() -> io::Result<()> {
        let directory = std::env::temp_dir().join(format!("notex-recycle-{}", std::process::id()));
        fs::create_dir(&directory)?;
        let path = directory.join("local draft.txt");
        fs::write(&path, b"untouched")?;
        let units = wide(path.as_os_str());
        if unsafe {
            SetFileAttributesW(
                units.as_ptr(),
                FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        // Not canonicalize: it would also expand 8.3 names, which TEMP may contain.
        let mut verbatim = OsString::from(r"\\?\");
        verbatim.push(&path);
        let ordinary = RecycleTarget::capture(&path)?;
        let normalized = RecycleTarget::capture(Path::new(&verbatim))?;
        assert_eq!(ordinary.path, normalized.path);
        assert_eq!(ordinary.resolved, normalized.resolved);
        assert_eq!(normalized.lock()?.metadata()?.len(), 9);
        assert_eq!(fs::read(&path)?, b"untouched");
        if unsafe { SetFileAttributesW(units.as_ptr(), FILE_ATTRIBUTE_NORMAL) } == 0 {
            return Err(io::Error::last_os_error());
        }
        fs::remove_file(path)?;
        fs::remove_dir(directory)?;
        Ok(())
    }
}

#[cfg(test)]
mod default_browser_tests {
    use super::*;

    #[test]
    fn only_html_files_are_offered_to_the_browser() {
        for (name, html) in [("a.html", true), ("a.HTM", true), ("a.md", false), ("a.xhtml", false), ("html", false)] {
            assert_eq!(is_html(Path::new(name)), html, "{name}");
        }
    }

    #[test]
    fn the_browser_is_given_existing_files_only() -> io::Result<()> {
        let directory = std::env::temp_dir().join(format!("notex-browser-{}", std::process::id()));
        fs::create_dir(&directory)?;
        let path = directory.join("100% 문서 #1.html");
        fs::write(&path, b"untouched")?;
        assert_eq!(browser_file(&path)?, path);
        assert!(browser_file(&directory).is_err());
        assert!(browser_file(&directory.join("missing.html")).is_err());
        fs::remove_file(path)?;
        fs::remove_dir(directory)
    }
}

#[cfg(test)]
mod explorer_tests {
    use super::*;
    use windows_sys::Win32::UI::Shell::SHGetPathFromIDListW;

    #[test]
    fn explorer_pidl_keeps_the_exact_unicode_comma_filename() -> io::Result<()> {
        std::thread::spawn(|| {
            let directory =
                std::env::temp_dir().join(format!("notex-explorer-{}", std::process::id()));
            fs::create_dir(&directory)?;
            let path = directory.join("first, second 문서.txt");
            fs::write(&path, b"untouched")?;
            let _apartment = ExplorerApartment::new()?;
            let item = ExplorerItem::parse(&path)?.expect("existing file has a Shell item");
            let mut native = [0_u16; 260];
            assert_ne!(
                unsafe { SHGetPathFromIDListW(item.0, native.as_mut_ptr()) },
                0
            );
            let length = native.iter().position(|&unit| unit == 0).unwrap();
            let selected = PathBuf::from(OsString::from_wide(&native[..length]));
            assert_eq!(fs::canonicalize(selected)?, fs::canonicalize(&path)?);
            assert!(ExplorerItem::parse(&directory.join("missing.txt"))?.is_none());
            assert_eq!(fs::read(&path)?, b"untouched");
            fs::remove_file(path)?;
            fs::remove_dir(directory)?;
            Ok(())
        })
        .join()
        .expect("Explorer worker test completes")
    }
}
