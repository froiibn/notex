use std::fmt::Write;
use std::io;
use std::path::Path;
use std::ptr::null;
use std::time::Duration;

use windows_sys::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

pub const ABOUT: u16 = 47000;
pub const ARGUMENTS: u16 = 47010;
pub const DEBUG: u16 = 47012;
const INFO: i32 = 1900;
const COPY: u16 = 1901;

const HELP: &str = "notex [options] [files]\r\n\r\n\
    -nLINE -cCOLUMN or -pOFFSET\tGo to a line and column or byte offset\r\n\
    -lLANGUAGE or -udl=NAME\tSet the document language\r\n\
    -LLANGUAGE\tUse the specified menu language for this launch\r\n\
    -loadingTime\tShow startup timings\r\n\
    -ro or -fullReadOnly\tOpen read only\r\n\
    -r\tInclude subfolders for wildcard paths\r\n\
    -nosession or --no-session\tDisable profile session restore\r\n\
    -openSession\tOpen saved session files\r\n\
    -openFoldersAsWorkspace\tOpen folder paths in Workspace\r\n\
    -quickPrint\tPrint the active startup document and exit\r\n\
    -notepadStyleCmdline\tAccept Notepad replacement arguments\r\n\
    -z EXE FILE\tSkip the replacement executable argument\r\n\
    -notabbar -alwaysOnTop\tWindow options\r\n\
    -xX -yY\tPosition a new window\r\n\
    --profile PATH\tUse a separate profile\r\n\
    --portable\tStore the profile beside the executable\r\n\
    --multi-instance\tStart an independent window\r\n\
    --plugin DLL\tLoad a trusted DLL\r\n\
    --load-installed-plugins\tLoad trusted DLLs from the installation\r\n\
    -noPlugin\tDisable plugin loading\r\n\
    -pluginMessage=TEXT\tSend text to loaded plugins\r\n\
    --register-shell\tRegister Windows Explorer commands\r\n\
    --unregister-shell\tRemove Windows Explorer commands\r\n\
    --\tEnd options";

pub fn about(owner: HWND) {
    let message = wide(concat!(
        "notex ",
        env!("CARGO_PKG_VERSION"),
        "\n\nWindows editor\n\nLicensed under the GNU General Public License, version 3. See LICENSE and the engine notices in the distribution."
    ));
    unsafe {
        crate::confirmation::message_box(
            owner,
            message.as_ptr(),
            w!("About notex"),
            MB_OK | MB_ICONINFORMATION,
        )
    };
}

pub fn arguments(owner: HWND) -> io::Result<()> {
    show(owner, "notex Command Line Arguments", HELP)
}

pub fn loading(
    owner: HWND,
    timings: impl IntoIterator<Item = (&'static str, Duration)>,
) -> io::Result<()> {
    let mut text = String::new();
    for (label, duration) in timings {
        let milliseconds = duration.as_millis();
        write!(
            text,
            "{label} {:02}:{:02}:{:02}.{:03}\r\n",
            milliseconds / 3_600_000,
            milliseconds / 60_000 % 60,
            milliseconds / 1_000 % 60,
            milliseconds % 1000
        )
        .unwrap();
    }
    show(owner, "notex Loading Time", &text)
}

pub fn debug<'a>(
    owner: HWND,
    locale: &str,
    plugins: impl Iterator<Item = &'a Path>,
) -> io::Result<()> {
    let arch = std::env::consts::ARCH;
    let compiler = if cfg!(target_env = "msvc") {
        "MSVC"
    } else {
        "GNU"
    };
    let mut text = format!(
        "notex {} ({arch}, {compiler})\r\n",
        env!("CARGO_PKG_VERSION")
    );
    if let Some((major, minor, build)) = crate::plugin_api::windows_build() {
        write!(text, "Windows {major}.{minor} build {build}\r\n").unwrap();
    }
    if let Ok(executable) = std::env::current_exe() {
        write!(text, "Executable {}\r\n", executable.display()).unwrap();
    }
    if let Some(profile) = crate::identity::profile_dir() {
        write!(text, "Profile {}\r\n", profile.display()).unwrap();
    }
    write!(text, "Menu language {locale}\r\n\r\nLoaded plugins\r\n").unwrap();
    let mut plugins = plugins.peekable();
    if plugins.peek().is_none() {
        text.push_str("None\r\n");
    }
    for path in plugins {
        write!(text, "  {}\r\n", path.display()).unwrap();
    }
    show(owner, "notex Debug Info", &text)
}

fn show(owner: HWND, title: &str, text: &str) -> io::Result<()> {
    let content = Content {
        text,
        wide: wide(text),
    };
    let template = template(title);
    let result = unsafe {
        DialogBoxIndirectParamW(
            GetModuleHandleW(null()),
            template.as_ptr().cast(),
            owner,
            Some(dialog_proc),
            (&raw const content) as LPARAM,
        )
    };
    if result == -1 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

struct Content<'a> {
    text: &'a str,
    wide: Vec<u16>,
}

unsafe extern "system" fn dialog_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    match message {
        WM_INITDIALOG => {
            if lparam == 0
                || unsafe { InSendMessageEx(std::ptr::null_mut()) } != ISMEX_NOSEND
                || unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } != 0
            {
                return 0;
            }
            unsafe {
                let content = &*(lparam as *const Content<'_>);
                SetWindowLongPtrW(window, GWLP_USERDATA, lparam as _);
                SetDlgItemTextW(window, INFO, content.wide.as_ptr());
            }
            crate::dark_mode::style_dialog(window);
            1
        }
        WM_COMMAND if matches!(wparam as u16, 1 | 2) => {
            unsafe { EndDialog(window, 0) };
            1
        }
        WM_CLOSE => {
            unsafe { EndDialog(window, 0) };
            1
        }
        WM_COMMAND if wparam as u16 == COPY => {
            let pointer = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *const Content<'_>;
            if let Some(content) = unsafe { pointer.as_ref() }
                && let Err(error) = crate::navigation::write_clipboard(window, content.text)
            {
                crate::app::show_error(window, "Could not copy the information", &error);
            }
            1
        }
        _ => 0,
    }
}

fn template(title: &str) -> Vec<u32> {
    let style =
        WS_POPUP | WS_CAPTION | WS_SYSMENU | (DS_CENTER | DS_MODALFRAME | DS_SETFONT) as u32;
    let visible = WS_CHILD | WS_VISIBLE | WS_TABSTOP;
    let controls = [
        (
            INFO as u16,
            0x81,
            [8, 8, 370, 165],
            visible
                | WS_BORDER
                | WS_VSCROLL
                | WS_HSCROLL
                | (ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL | ES_AUTOHSCROLL) as u32,
            "",
        ),
        (COPY, 0x80, [266, 180, 52, 15], visible, "&Copy"),
        (
            1,
            0x80,
            [326, 180, 52, 15],
            visible | BS_DEFPUSHBUTTON as u32,
            "OK",
        ),
    ];
    let mut words = vec![
        style as u16,
        (style >> 16) as u16,
        0,
        0,
        controls.len() as u16,
        0,
        0,
        386,
        203,
        0,
        0,
    ];
    words.extend(wide(title));
    words.push(9);
    words.extend(wide("Segoe UI"));
    for (id, class, bounds, style, caption) in controls {
        if !words.len().is_multiple_of(2) {
            words.push(0);
        }
        words.extend([style as u16, (style >> 16) as u16, 0, 0]);
        words.extend(bounds);
        words.extend([id, u16::MAX, class]);
        words.extend(wide(caption));
        words.push(0);
    }
    words
        .chunks(2)
        .map(|pair| u32::from(pair[0]) | (u32::from(*pair.get(1).unwrap_or(&0)) << 16))
        .collect()
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
