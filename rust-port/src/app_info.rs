use crate::ui_text::tr;
use std::fmt::Write;
use std::io;
use std::path::{Path, PathBuf};
use std::ptr::null;
use std::time::Duration;

use windows_sys::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{FillRect, HBRUSH};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{
    DRAWITEMSTRUCT, ICC_LINK_CLASS, INITCOMMONCONTROLSEX, InitCommonControlsEx, LIF_ITEMINDEX, LIF_STATE,
    LIS_DEFAULTCOLORS, LITEM, LM_SETITEM, NM_CLICK, NM_RETURN, NMHDR,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const ABOUT: u16 = 47000;
pub const ARGUMENTS: u16 = 47010;
pub const DEBUG: u16 = 47012;
const INFO: i32 = 1900;
const COPY: u16 = 1901;

const HELP: &str = "NoteX [options] [files]\r\n\r\n\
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
    --register-shell\tRegister Windows Explorer commands\r\n\
    --unregister-shell\tRemove Windows Explorer commands\r\n\
    --\tEnd options";

/// The options stay as they are typed; their descriptions are in the interface language.
fn help() -> String {
    let line = |line: &str| match line.split_once('\t') {
        Some((option, description)) => format!("{}\t{}", tr(option), tr(description)),
        None => tr(line).into_owned(),
    };
    HELP.split("\r\n").map(line).collect::<Vec<_>>().join("\r\n")
}

const SS_OWNERDRAW: u32 = 0x0d;
const ICON: u16 = 1902;
const PUBLISHER_LINK: u16 = 1903;
const REPOSITORY_LINK: u16 = 1904;
const RELEASE_NOTES_LINK: u16 = 1905;
const ISSUES_LINK: u16 = 1906;
const LICENSE_LINK: u16 = 1907;
const LINKS: [u16; 5] = [PUBLISHER_LINK, REPOSITORY_LINK, RELEASE_NOTES_LINK, ISSUES_LINK, LICENSE_LINK];
/// The dialog result that asks the application to show the license.
const SHOW_LICENSE: isize = 3;
const CREDITS: &str = "Copyright (C) 2026 SEIZIA\n\
    Based on Notepad++. Uses Scintilla, Lexilla and Lucide icons.";
// The GPL asks an interactive program to show its copyright, that there is no
// warranty, that it may be redistributed, and how to read the license.
const LICENSE: &str = "Free software: you may redistribute it under the GNU General Public License, version 3. It comes without any warranty.";

/// The version, addresses, copyright and license. Returns the license file
/// when the user asks to read it.
pub fn about(owner: HWND) -> io::Result<Option<PathBuf>> {
    let classes = INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_LINK_CLASS,
    };
    if unsafe { InitCommonControlsEx(&classes) } == 0 {
        return Err(io::Error::other("Could not load the link control"));
    }
    let template = about_template();
    let result = unsafe {
        DialogBoxIndirectParamW(GetModuleHandleW(null()), template.as_ptr().cast(), owner, Some(about_proc), 0)
    };
    match result {
        -1 => Err(io::Error::last_os_error()),
        SHOW_LICENSE => Ok(license_file()),
        _ => Ok(None),
    }
}

/// The license that packages place beside the executable; a development build has none.
fn license_file() -> Option<PathBuf> {
    let file = std::env::current_exe().ok()?.with_file_name("LICENSE");
    file.is_file().then_some(file)
}

fn about_template() -> Vec<u32> {
    use crate::dialog_layout::*;
    use crate::identity::*;
    const SIZE: [u16; 2] = [276, 184];
    const LEFT: u16 = MARGIN + 32 + SECTION;
    const LINK: u16 = LEFT + 34;
    let width = SIZE[0] - MARGIN - LEFT;
    let link = |url: &str, text: &str| format!("<a href=\"{url}\">{}</a>", tr(text));
    let architecture = if cfg!(target_arch = "aarch64") { "ARM64" } else { "64-bit" };
    let version = format!("{APP_NAME} {} ({architecture})", env!("CARGO_PKG_VERSION"));
    let mut dialog = Template::modal("About NoteX", SIZE, false);
    dialog
        .control(ICON, STATIC, VISIBLE | SS_OWNERDRAW, [MARGIN, MARGIN, 32, 32], "")
        .control(NO_ID, STATIC, VISIBLE, [LEFT, MARGIN, width, LABEL_HEIGHT], &version)
        .control(NO_ID, STATIC, VISIBLE, [LEFT, 20, width, LABEL_HEIGHT], "Text and code editor for Windows, built in Rust")
        .control(NO_ID, STATIC, VISIBLE, [LEFT, 32, width, LABEL_HEIGHT], &tr(&format!("Released {RELEASE_DATE}")))
        .control(NO_ID, STATIC, VISIBLE, [LEFT, 50, LINK - LEFT, LABEL_HEIGHT], "Seizia")
        .named(PUBLISHER_LINK, "SysLink", TAB_STOP, [LINK, 50, SIZE[0] - MARGIN - LINK, LABEL_HEIGHT], &link(PUBLISHER_URL, PUBLISHER_URL))
        .control(NO_ID, STATIC, VISIBLE, [LEFT, 64, LINK - LEFT, LABEL_HEIGHT], "GitHub")
        .named(REPOSITORY_LINK, "SysLink", TAB_STOP, [LINK, 64, SIZE[0] - MARGIN - LINK, LABEL_HEIGHT], &link(REPOSITORY_URL, REPOSITORY_URL))
        .named(RELEASE_NOTES_LINK, "SysLink", TAB_STOP, [LEFT, 78, 56, LABEL_HEIGHT], &link(RELEASE_NOTES_URL, "Release notes"))
        .named(ISSUES_LINK, "SysLink", TAB_STOP, [LEFT + 60, 78, 80, LABEL_HEIGHT], &link(ISSUES_URL, "Report a problem"))
        .control(NO_ID, STATIC, VISIBLE, [LEFT, 96, width, 2 * LABEL_HEIGHT], CREDITS)
        .control(NO_ID, STATIC, VISIBLE, [LEFT, 122, width, 2 * LABEL_HEIGHT], LICENSE)
        .named(LICENSE_LINK, "SysLink", TAB_STOP, [LEFT, 144, 80, LABEL_HEIGHT], &link(LICENSE_URL, "View license"))
        .commands(SIZE, &[(IDOK as u16, "OK")]);
    dialog.finish()
}

/// The address a clicked or keyboard-activated link stands for.
fn link_target(header: &NMHDR) -> Option<&'static str> {
    use crate::identity::*;
    if !matches!(header.code, NM_CLICK | NM_RETURN) {
        return None;
    }
    match header.idFrom as u16 {
        PUBLISHER_LINK => Some(PUBLISHER_URL),
        REPOSITORY_LINK => Some(REPOSITORY_URL),
        RELEASE_NOTES_LINK => Some(RELEASE_NOTES_URL),
        ISSUES_LINK => Some(ISSUES_URL),
        LICENSE_LINK => Some(LICENSE_URL),
        _ => None,
    }
}

unsafe extern "system" fn about_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> isize {
    match message {
        WM_INITDIALOG => {
            for id in LINKS {
                // Take the link color from the dialog skin instead of the light system color.
                let item = LITEM {
                    mask: LIF_ITEMINDEX | LIF_STATE,
                    iLink: 0,
                    state: LIS_DEFAULTCOLORS,
                    stateMask: LIS_DEFAULTCOLORS,
                    ..Default::default()
                };
                unsafe { SendDlgItemMessageW(window, id.into(), LM_SETITEM, 0, &raw const item as isize) };
            }
            crate::dark_mode::style_dialog(window);
            unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(GetDlgItem(window, IDOK)) };
            0
        }
        WM_COMMAND if matches!(wparam as i32 & 0xffff, IDOK | IDCANCEL) => {
            unsafe { EndDialog(window, 0) };
            1
        }
        // An icon static fills its background with white whatever the dialog's color is.
        WM_DRAWITEM if wparam as u16 == ICON && lparam != 0 => {
            let item = unsafe { &*(lparam as *const DRAWITEMSTRUCT) };
            let size = crate::dpi::scale(48, crate::dpi::window_dpi(window));
            let icon = crate::svg_icons::brand_handle(size);
            unsafe {
                let brush = SendMessageW(window, WM_CTLCOLORSTATIC, item.hDC as usize, item.hwndItem as isize);
                FillRect(item.hDC, &item.rcItem, brush as HBRUSH);
                DrawIconEx(item.hDC, item.rcItem.left, item.rcItem.top, icon, size, size, 0, std::ptr::null_mut(), DI_NORMAL);
            }
            1
        }
        WM_NOTIFY if lparam != 0 => {
            let Some(url) = link_target(unsafe { &*(lparam as *const NMHDR) }) else { return 0 };
            // The installed license opens in the editor, without a browser or a connection.
            if url == crate::identity::LICENSE_URL && license_file().is_some() {
                unsafe { EndDialog(window, SHOW_LICENSE) };
                return 1;
            }
            if let Err(error) = crate::url_links::open_url(window, url) {
                crate::app::show_error(window, "Could not open the page", &error);
            }
            1
        }
        _ => 0,
    }
}

pub fn arguments(owner: HWND) -> io::Result<()> {
    show(owner, "NoteX Command Line Arguments", &help())
}

pub fn loading(
    owner: HWND,
    timings: impl IntoIterator<Item = (&'static str, Duration)>,
) -> io::Result<()> {
    let mut text = String::new();
    for (label, duration) in timings {
        if label == "Plugin loading" && !crate::plugins::PLUGINS_SUPPORTED {
            continue;
        }
        let milliseconds = duration.as_millis();
        write!(
            text,
            "{} {:02}:{:02}:{:02}.{:03}\r\n",
            tr(label),
            milliseconds / 3_600_000,
            milliseconds / 60_000 % 60,
            milliseconds / 1_000 % 60,
            milliseconds % 1000
        )
        .unwrap();
    }
    show(owner, "NoteX Loading Time", &text)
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
        "NoteX {} ({arch}, {compiler})\r\n",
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
    write!(text, "Menu language {locale}\r\n").unwrap();
    if crate::plugins::PLUGINS_SUPPORTED {
        text.push_str("\r\nLoaded plugins\r\n");
        let mut plugins = plugins.peekable();
        if plugins.peek().is_none() {
            text.push_str("None\r\n");
        }
        for path in plugins {
            write!(text, "  {}\r\n", path.display()).unwrap();
        }
    }
    show(owner, "NoteX Debug Info", &text)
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
            // Focus on the report would select all of it; start on the default action.
            unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(GetDlgItem(window, IDOK)) };
            0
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
    use crate::dialog_layout::*;
    const SIZE: [u16; 2] = [386, 204];
    let commands = command_top(SIZE[1]);
    let report = TAB_STOP
        | WS_BORDER
        | WS_VSCROLL
        | WS_HSCROLL
        | (ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL | ES_AUTOHSCROLL) as u32;
    let mut dialog = Template::modal(title, SIZE, false);
    dialog
        .control(INFO as u16, EDIT, report, [MARGIN, MARGIN, SIZE[0] - 2 * MARGIN, commands - SECTION - MARGIN], "")
        .control(COPY, BUTTON, PUSH, [MARGIN, commands, BUTTON_WIDTH, BUTTON_HEIGHT], "&Copy")
        .commands(SIZE, &[(IDOK as u16, "OK")]);
    dialog.finish()
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{SetFocus, VK_RETURN};

    thread_local! { static OPENED: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) }; }

    /// Records the address instead of opening it.
    unsafe extern "system" fn recording_proc(_: HWND, message: u32, _: WPARAM, lparam: LPARAM) -> isize {
        if message == WM_NOTIFY
            && let Some(url) = link_target(unsafe { &*(lparam as *const NMHDR) })
        {
            OPENED.with_borrow_mut(|opened| opened.push(url));
        }
        0
    }

    #[test]
    fn about_links_open_their_addresses_by_mouse_and_keyboard() {
        let classes = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_LINK_CLASS };
        assert_ne!(unsafe { InitCommonControlsEx(&classes) }, 0);
        let template = about_template();
        unsafe {
            let dialog = CreateDialogIndirectParamW(GetModuleHandleW(null()), template.as_ptr().cast(), std::ptr::null_mut(), Some(recording_proc), 0);
            assert!(!dialog.is_null());
            ShowWindow(dialog, SW_SHOWNOACTIVATE);
            for id in LINKS {
                let link = GetDlgItem(dialog, id.into());
                let point = (6 << 16 | 6) as LPARAM;
                SendMessageW(link, WM_LBUTTONDOWN, 1, point);
                SendMessageW(link, WM_LBUTTONUP, 0, point);
                SetFocus(link);
                let enter = MSG { hwnd: link, message: WM_KEYDOWN, wParam: VK_RETURN as WPARAM, lParam: 1, ..Default::default() };
                IsDialogMessageW(dialog, &enter);
            }
            DestroyWindow(dialog);
        }
        use crate::identity::*;
        let expected = [PUBLISHER_URL, REPOSITORY_URL, RELEASE_NOTES_URL, ISSUES_URL, LICENSE_URL];
        assert_eq!(OPENED.take(), expected.map(|url| [url, url]).concat());
        assert!([RELEASE_NOTES_URL, ISSUES_URL, LICENSE_URL].iter().all(|url| url.starts_with(REPOSITORY_URL)));
    }
}
