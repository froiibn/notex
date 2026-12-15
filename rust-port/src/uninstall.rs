//! Removing an installed copy from Installed apps in Windows Settings.
//!
//! Settings starts `NoteX.exe --uninstall` from the installation folder. That
//! process asks first, then starts itself again with administrator rights. The
//! script cannot delete a running NoteX.exe, so the elevated process copies itself
//! to a folder only administrators can change and runs the removal from there,
//! showing progress and the result in the app's own dialogs.
use std::{
    ffi::OsString,
    io,
    os::windows::{ffi::OsStrExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    ptr::{null, null_mut},
    sync::mpsc,
};
use windows_sys::{
    Win32::{
        Foundation::{CloseHandle, HLOCAL, HWND, LocalFree},
        Globalization::GetUserDefaultUILanguage,
        Security::{
            Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1},
            SECURITY_ATTRIBUTES,
        },
        Storage::FileSystem::{CreateDirectoryW, MOVEFILE_DELAY_UNTIL_REBOOT, MoveFileExW},
        System::{
            LibraryLoader::GetModuleHandleW,
            SystemInformation::GetWindowsDirectoryW,
            Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject},
        },
        UI::{
            Controls::{PBM_SETMARQUEE, PBS_MARQUEE, TASKDIALOG_BUTTON, TASKDIALOGCONFIG},
            Shell::{SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

const START: &str = "--uninstall";
const ELEVATED: &str = "--notex-uninstall-elevated";
const RUN: &str = "--notex-uninstall-run";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const PROGRESS: u16 = 100;
const DONE: u32 = WM_APP + 1;

/// Returns the exit code when this process was started for one of the steps.
pub fn dispatch() -> Option<u32> {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    let step = args.first()?.to_str()?;
    let result = match (step, &args[1..]) {
        (START, []) => start(),
        (ELEVATED, []) => elevated(),
        (RUN, [directory, parent]) => run(Path::new(directory), parent.to_str().and_then(|id| id.parse().ok())),
        (START | ELEVATED | RUN, _) => Err(io::Error::new(io::ErrorKind::InvalidInput, "Unexpected uninstall arguments")),
        _ => return None,
    };
    Some(match result {
        Ok(()) => 0,
        Err(error) => {
            show(&format!("{}\r\n\r\n{error}", text().failed), false);
            1
        }
    })
}

struct Text {
    title: &'static str,
    question: &'static str,
    kept: &'static str,
    working: &'static str,
    removed: &'static str,
    failed: &'static str,
    not_installed: &'static str,
    remove: &'static str,
    cancel: &'static str,
    ok: &'static str,
}

fn text() -> Text {
    // LANG_KOREAN; the strings are new, so they are not in the language files.
    if unsafe { GetUserDefaultUILanguage() } & 0x3ff == 0x12 {
        Text {
            title: "NoteX 제거",
            question: "이 PC의 모든 사용자에게서 NoteX를 제거할까요?",
            kept: "각 사용자의 설정과 세션(%LOCALAPPDATA%\\notex)은 지우지 않습니다.",
            working: "NoteX를 제거하는 중입니다...",
            removed: "NoteX를 제거했습니다.",
            failed: "NoteX를 제거하지 못했습니다.",
            not_installed: "이 NoteX는 설치 프로그램으로 설치한 사본이 아닙니다.",
            remove: "제거(&R)",
            cancel: "취소",
            ok: "확인",
        }
    } else {
        Text {
            title: "Uninstall NoteX",
            question: "Remove NoteX for all users of this PC?",
            kept: "Each user's settings and sessions (%LOCALAPPDATA%\\notex) are kept.",
            working: "Removing NoteX...",
            removed: "NoteX was removed.",
            failed: "NoteX could not be removed.",
            not_installed: "This copy of NoteX was not installed by NoteX setup.",
            remove: "&Remove",
            cancel: "Cancel",
            ok: "OK",
        }
    }
}

fn wide(value: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    value.as_ref().encode_wide().chain([0]).collect()
}

/// A message in the app's dialog, with Remove and Cancel when it asks.
fn show(message: &str, ask: bool) -> bool {
    let text = text();
    let (message, title) = (wide(message), wide(text.title));
    let labels = if ask { vec![(IDYES, wide(text.remove)), (IDCANCEL, wide(text.cancel))] } else { vec![(IDOK, wide(text.ok))] };
    let buttons = labels.iter().map(|(id, label)| TASKDIALOG_BUTTON { nButtonID: *id, pszButtonText: label.as_ptr() }).collect::<Vec<_>>();
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        pszWindowTitle: title.as_ptr(),
        pszMainInstruction: message.as_ptr(),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        nDefaultButton: buttons[0].nButtonID,
        ..Default::default()
    };
    crate::confirmation::show(&config).is_ok_and(|choice| choice == IDYES)
}

/// The installation folder of this executable, when setup installed it there.
fn installation() -> io::Result<PathBuf> {
    let executable = std::env::current_exe()?;
    let directory = executable.parent().map(Path::to_path_buf).unwrap_or_default();
    if !directory.join(".notex-install.json").is_file() || !directory.join("Install-NoteX.ps1").is_file() {
        return Err(io::Error::other(text().not_installed));
    }
    Ok(directory)
}

fn start() -> io::Result<()> {
    let directory = installation()?;
    let text = text();
    let question = format!("{}\r\n\r\n{}\r\n\r\n{}", text.question, directory.display(), text.kept);
    if !show(&question, true) {
        return Ok(());
    }
    let executable = wide(std::env::current_exe()?);
    let parameters = wide(ELEVATED);
    let mut launch = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: executable.as_ptr(),
        lpParameters: parameters.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    if unsafe { ShellExecuteExW(&mut launch) } == 0 {
        let error = io::Error::last_os_error();
        // ERROR_CANCELLED: the administrator prompt was declined.
        return if error.raw_os_error() == Some(1223) { Ok(()) } else { Err(error) };
    }
    Ok(())
}

/// Running elevated from the installation folder: copy this executable to a new
/// folder that only administrators and the system can change, so nothing a user
/// places there is loaded, and run the removal from the copy.
fn elevated() -> io::Result<()> {
    let directory = installation()?;
    let mut windows = [0u16; 260];
    let length = unsafe { GetWindowsDirectoryW(windows.as_mut_ptr(), windows.len() as u32) } as usize;
    if length == 0 || length >= windows.len() {
        return Err(io::Error::last_os_error());
    }
    let mut random = [0u8; 16];
    getrandom(&mut random)?;
    let name = random.iter().map(|byte| format!("{byte:02x}")).collect::<String>();
    let folder = PathBuf::from(OsString::from(String::from_utf16_lossy(&windows[..length])))
        .join("Temp")
        .join(format!("notex-uninstall-{name}"));
    create_private_directory(&folder)?;
    let copy = folder.join("NoteX.exe");
    std::fs::copy(std::env::current_exe()?, &copy)?;
    Command::new(&copy)
        .arg(RUN)
        .arg(&directory)
        .arg(std::process::id().to_string())
        .current_dir(&folder)
        .spawn()?;
    Ok(())
}

fn getrandom(buffer: &mut [u8]) -> io::Result<()> {
    use windows_sys::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};
    let status = unsafe { BCryptGenRandom(null_mut(), buffer.as_mut_ptr(), buffer.len() as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    if status < 0 { Err(io::Error::other("Could not create a private folder name")) } else { Ok(()) }
}

fn create_private_directory(path: &Path) -> io::Result<()> {
    // Full control for administrators and the system only, not inherited.
    let sddl = w!("D:P(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)");
    let mut descriptor = null_mut();
    if unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl, SDDL_REVISION_1, &mut descriptor, null_mut()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor,
        bInheritHandle: 0,
    };
    let created = unsafe { CreateDirectoryW(wide(path).as_ptr(), &attributes) };
    let error = io::Error::last_os_error();
    unsafe { LocalFree(descriptor as HLOCAL) };
    if created == 0 { Err(error) } else { Ok(()) }
}

/// Running elevated from the private copy.
fn run(directory: &Path, parent: Option<u32>) -> io::Result<()> {
    let executable = std::env::current_exe()?;
    if let Some(parent) = parent {
        let process = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, parent) };
        if !process.is_null() {
            unsafe {
                WaitForSingleObject(process, 30_000);
                CloseHandle(process);
            }
        }
    }
    let result = with_progress(directory);
    // The copy and its folder go when Windows next starts.
    unsafe {
        MoveFileExW(wide(&executable).as_ptr(), null(), MOVEFILE_DELAY_UNTIL_REBOOT);
        if let Some(folder) = executable.parent() {
            MoveFileExW(wide(folder).as_ptr(), null(), MOVEFILE_DELAY_UNTIL_REBOOT);
        }
    }
    let output = result?;
    if output.0 {
        show(text().removed, false);
        Ok(())
    } else {
        Err(io::Error::other(output.1))
    }
}

fn remove(directory: &Path) -> io::Result<(bool, String)> {
    let mut windows = [0u16; 260];
    let length = unsafe { GetWindowsDirectoryW(windows.as_mut_ptr(), windows.len() as u32) } as usize;
    if length == 0 || length >= windows.len() {
        return Err(io::Error::last_os_error());
    }
    let system = PathBuf::from(String::from_utf16_lossy(&windows[..length])).join("System32");
    let output = Command::new(system.join(r"WindowsPowerShell\v1.0\powershell.exe"))
        .current_dir(&system)
        .creation_flags(CREATE_NO_WINDOW)
        .env_remove("PSModulePath")
        .stdin(Stdio::null())
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "RemoteSigned", "-File"])
        .arg(directory.join("Install-NoteX.ps1"))
        .arg("-Uninstall")
        .arg("-InstallDirectory")
        .arg(directory)
        .output()?;
    let details = if output.stderr.iter().all(u8::is_ascii_whitespace) { &output.stdout } else { &output.stderr };
    let details = String::from_utf8_lossy(details).trim().chars().take(4000).collect();
    Ok((output.status.success(), details))
}

/// Removes the installation while a small dialog shows that it is working.
fn with_progress(directory: &Path) -> io::Result<(bool, String)> {
    let (sender, receiver) = mpsc::channel();
    let state = Progress { directory: directory.to_path_buf(), sender };
    let text = text();
    let mut template = crate::dialog_layout::Template::modal(text.title, [200, 46], false);
    let (margin, height) = (crate::dialog_layout::MARGIN, crate::dialog_layout::LABEL_HEIGHT);
    template
        .control(crate::dialog_layout::NO_ID, crate::dialog_layout::STATIC, crate::dialog_layout::VISIBLE, [margin, margin, 184, height], text.working)
        .named(PROGRESS, "msctls_progress32", crate::dialog_layout::VISIBLE | PBS_MARQUEE, [margin, margin + height + 6, 184, 10], "");
    let template = template.finish();
    let result = unsafe {
        DialogBoxIndirectParamW(GetModuleHandleW(null()), template.as_ptr().cast(), null_mut(), Some(progress_proc), &state as *const Progress as isize)
    };
    if result == -1 {
        return Err(io::Error::last_os_error());
    }
    receiver.recv().map_err(|_| io::Error::other("The removal stopped unexpectedly"))?
}

struct Progress {
    directory: PathBuf,
    sender: mpsc::Sender<io::Result<(bool, String)>>,
}

unsafe extern "system" fn progress_proc(window: HWND, message: u32, w: usize, l: isize) -> isize {
    match message {
        WM_INITDIALOG => {
            crate::dark_mode::style_dialog(window);
            unsafe {
                SetWindowLongPtrW(window, GWLP_USERDATA, l);
                SendMessageW(GetDlgItem(window, PROGRESS as i32), PBM_SETMARQUEE, 1, 30);
                // No way to stop the script halfway: closing is turned off.
                EnableMenuItem(GetSystemMenu(window, 0), SC_CLOSE, MF_BYCOMMAND | MF_GRAYED);
            }
            let state = unsafe { &*(l as *const Progress) };
            let (directory, sender, target) = (state.directory.clone(), state.sender.clone(), window as usize);
            std::thread::spawn(move || {
                let _ = sender.send(remove(&directory));
                unsafe { PostMessageW(target as HWND, DONE, 0, 0) };
            });
            1
        }
        DONE => {
            unsafe { EndDialog(window, 0) };
            1
        }
        WM_COMMAND if w & 0xffff == IDCANCEL as usize => 1,
        _ => 0,
    }
}
