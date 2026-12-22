//! The setup wizard: welcome, license, location, options, a summary, progress
//! and the result, in one window. The installer script does the work, exactly as
//! for an unattended installation; the wizard only chooses its options.
use crate::win32::*;
use crate::{Installed, Plan, affected_directories, failure_details, invoke_installer, license_text, payload_size, running, setup_version};
use std::io;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

const WIDTH: i32 = 600;
const HEIGHT: i32 = 440;
const HEADER: i32 = 72;
const FOOTER: i32 = 384;
const DONE: u32 = WM_APP + 1;
/// The running NoteX has closed; the files are being copied.
const CLOSED: u32 = WM_APP + 2;

const NEXT: i32 = IDOK;
const CANCEL: i32 = IDCANCEL;
const BACK: i32 = 10;
const WELCOME_TEXT: i32 = 100;
const UPDATE: i32 = 101;
const REMOVE: i32 = 102;
const LICENSE_INTRO: i32 = 110;
const LICENSE_TEXT: i32 = 111;
const ACCEPT: i32 = 112;
const DECLINE: i32 = 113;
const LOCATION_LABEL: i32 = 120;
const LOCATION: i32 = 121;
const BROWSE: i32 = 122;
const SPACE: i32 = 123;
const OPTIONS_LABEL: i32 = 130;
const DESKTOP: i32 = 131;
const SHELL: i32 = 132;
const SHELL_NOTE: i32 = 133;
const START_MENU_NOTE: i32 = 134;
const SUMMARY: i32 = 140;
const STATUS: i32 = 150;
const PROGRESS: i32 = 151;
const FINISH_TEXT: i32 = 160;
const LAUNCH: i32 = 161;
const DETAILS: i32 = 162;
const VERSION_LABEL: i32 = 170;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    Welcome,
    License,
    Location,
    Options,
    Ready,
    Progress,
    Finish,
    Failed,
}

struct Text {
    window: &'static str,
    back: &'static str,
    next: &'static str,
    cancel: &'static str,
    install: &'static str,
    remove: &'static str,
    finish: &'static str,
    close: &'static str,
    browse: &'static str,
    welcome_title: &'static str,
    welcome_install: &'static str,
    welcome_update: &'static str,
    welcome_same: &'static str,
    welcome_newer: &'static str,
    welcome_body: &'static str,
    update_choice: &'static str,
    repair_choice: &'static str,
    remove_choice: &'static str,
    remove_title: &'static str,
    remove_subtitle: &'static str,
    remove_body: &'static str,
    remove_missing: &'static str,
    license_title: &'static str,
    license_subtitle: &'static str,
    license_intro: &'static str,
    accept: &'static str,
    decline: &'static str,
    location_title: &'static str,
    location_subtitle: &'static str,
    location_label: &'static str,
    location_update: &'static str,
    required: &'static str,
    available: &'static str,
    browse_title: &'static str,
    invalid_location: &'static str,
    options_title: &'static str,
    options_subtitle: &'static str,
    options_label: &'static str,
    desktop: &'static str,
    shell: &'static str,
    shell_note: &'static str,
    start_menu_note: &'static str,
    ready_title: &'static str,
    ready_subtitle: &'static str,
    ready_location: &'static str,
    ready_tasks: &'static str,
    ready_start_menu: &'static str,
    ready_desktop: &'static str,
    ready_shell: &'static str,
    ready_update: &'static str,
    progress_title: &'static str,
    progress_subtitle: &'static str,
    progress_install: &'static str,
    remove_progress_title: &'static str,
    remove_progress_subtitle: &'static str,
    progress_remove: &'static str,
    finish_title: &'static str,
    finish_subtitle: &'static str,
    finish_body: &'static str,
    launch: &'static str,
    removed_title: &'static str,
    removed_subtitle: &'static str,
    removed_body: &'static str,
    failed_title: &'static str,
    failed_subtitle: &'static str,
    failed_body: &'static str,
    remove_failed_body: &'static str,
    remove_failed_title: &'static str,
    cancel_question: &'static str,
    running_question: &'static str,
    progress_close: &'static str,
    still_running: &'static str,
}

static KOREAN: Text = Text {
    window: "NoteX 설치",
    back: "< 뒤로(&B)",
    next: "다음(&N) >",
    cancel: "취소",
    install: "설치(&I)",
    remove: "제거(&R)",
    finish: "마침(&F)",
    close: "닫기",
    browse: "찾아보기(&W)...",
    welcome_title: "NoteX 설치 마법사",
    welcome_install: "이 PC에 NoteX {version} 버전을 설치합니다.",
    welcome_update: "설치된 NoteX {installed} 버전을 {version} 버전으로 업데이트합니다.",
    welcome_same: "NoteX {version} 버전이 이미 설치되어 있습니다.",
    welcome_newer: "더 새로운 NoteX {installed} 버전이 설치되어 있습니다.",
    welcome_body: "NoteX는 빠르고 가벼운 Windows용 텍스트 편집기입니다. 이 마법사는 이 PC의 모든 사용자를 위해 NoteX를 설치하며, 관리자 권한이 필요합니다.\r\n\r\nNoteX가 실행 중이면 설치 전에 닫습니다. 각 사용자의 설정과 세션은 그대로 유지됩니다.",
    update_choice: "NoteX 업데이트(&U)",
    repair_choice: "NoteX 다시 설치(&U)",
    remove_choice: "NoteX 제거(&R)",
    remove_title: "NoteX 제거",
    remove_subtitle: "이 PC에서 NoteX를 제거합니다.",
    remove_body: "다음 폴더에 설치된 NoteX를 모든 사용자에게서 제거합니다.\r\n\r\n{directory}\r\n\r\n시작 메뉴와 바탕 화면의 바로 가기, 탐색기 메뉴도 함께 제거합니다. 각 사용자의 설정과 세션(%LOCALAPPDATA%\\notex)은 지우지 않습니다.",
    remove_missing: "이 PC에서 설치된 NoteX를 찾지 못했습니다.",
    license_title: "사용권 계약",
    license_subtitle: "NoteX를 설치하기 전에 사용권 계약을 읽어 주세요.",
    license_intro: "NoteX는 GNU 일반 공중 사용 허가서(GPL) 버전 3에 따라 배포됩니다.",
    accept: "사용권 계약에 동의합니다(&A)",
    decline: "동의하지 않습니다(&D)",
    location_title: "설치 위치",
    location_subtitle: "NoteX를 설치할 폴더를 선택하세요.",
    location_label: "NoteX를 다음 폴더에 설치합니다. 다른 폴더에 설치하려면 [찾아보기]를 누르세요.",
    location_update: "업데이트는 지금 설치된 폴더에 설치합니다. 다른 폴더로 옮기려면 먼저 NoteX를 제거하세요.",
    required: "필요한 공간: {size}",
    available: "사용 가능한 공간: {size}",
    browse_title: "NoteX를 설치할 폴더를 선택하세요.",
    invalid_location: "드라이브 문자로 시작하는 전체 경로를 입력하세요. 드라이브의 최상위 폴더에는 설치할 수 없습니다.",
    options_title: "추가 작업",
    options_subtitle: "설치하면서 함께 할 작업을 선택하세요.",
    options_label: "다음 작업을 함께 합니다.",
    desktop: "바탕 화면에 바로 가기 만들기(&D)",
    shell: "탐색기 메뉴와 연결 프로그램에 NoteX 추가(&E)",
    shell_note: "파일을 오른쪽 클릭하면 'Edit with NoteX'가 나타나고, '연결 프로그램' 목록에서 NoteX를 고를 수 있습니다.",
    start_menu_note: "시작 메뉴에는 항상 NoteX 바로 가기를 만듭니다. 나중에 Windows 설정의 '설치된 앱'에서 NoteX를 제거할 수 있습니다.",
    ready_title: "설치 준비 완료",
    ready_subtitle: "아래 설정으로 NoteX를 설치합니다.",
    ready_location: "설치 위치",
    ready_tasks: "함께 할 작업",
    ready_start_menu: "시작 메뉴 바로 가기",
    ready_desktop: "바탕 화면 바로 가기",
    ready_shell: "탐색기 메뉴와 연결 프로그램",
    ready_update: "지금 설치된 NoteX {installed} 버전을 업데이트합니다.",
    progress_title: "설치하는 중",
    progress_subtitle: "NoteX를 설치하는 동안 잠시 기다려 주세요.",
    progress_install: "파일을 복사하고 NoteX를 등록하는 중입니다...",
    remove_progress_title: "제거하는 중",
    remove_progress_subtitle: "NoteX를 제거하는 동안 잠시 기다려 주세요.",
    progress_remove: "파일과 등록 정보를 지우는 중입니다...",
    finish_title: "설치 완료",
    finish_subtitle: "NoteX를 사용할 준비가 되었습니다.",
    finish_body: "NoteX {version} 설치를 마쳤습니다.\r\n\r\n시작 메뉴에서 NoteX를 열 수 있습니다.",
    launch: "NoteX 실행(&L)",
    removed_title: "제거 완료",
    removed_subtitle: "NoteX를 제거했습니다.",
    removed_body: "이 PC에서 NoteX를 제거했습니다.\r\n\r\n각 사용자의 설정과 세션은 %LOCALAPPDATA%\\notex에 남아 있습니다. 다시 설치하면 그대로 이어서 쓸 수 있습니다.",
    failed_title: "설치하지 못했습니다",
    failed_subtitle: "아래 내용을 확인한 뒤 다시 시도하세요.",
    failed_body: "NoteX를 설치하지 못했습니다. 이미 설치된 NoteX가 있었다면 그대로 남아 있습니다. 설치 프로그램이 알려 준 내용은 다음과 같습니다.",
    remove_failed_body: "NoteX를 제거하지 못했습니다. 설치 프로그램이 알려 준 내용은 다음과 같습니다.",
    remove_failed_title: "제거하지 못했습니다",
    cancel_question: "NoteX 설치를 취소할까요?",
    running_question: "NoteX가 실행 중입니다. 계속하면 설치 프로그램이 NoteX를 닫습니다.\r\n\r\n저장하지 않은 문서가 있으면 NoteX가 저장할지 묻습니다. 계속할까요?",
    progress_close: "NoteX를 닫는 중입니다. NoteX가 저장할지 물으면 답해 주세요...",
    still_running: "NoteX가 닫히지 않았습니다. 저장할지 묻는 창에 답하거나 NoteX를 닫은 뒤 다시 시도하세요. 다른 Windows 사용자가 실행 중인 NoteX는 그 사용자가 닫아야 합니다.",
};

static ENGLISH: Text = Text {
    window: "NoteX Setup",
    back: "< &Back",
    next: "&Next >",
    cancel: "Cancel",
    install: "&Install",
    remove: "&Remove",
    finish: "&Finish",
    close: "Close",
    browse: "Bro&wse...",
    welcome_title: "Welcome to NoteX Setup",
    welcome_install: "Setup will install NoteX {version} on this PC.",
    welcome_update: "Setup will update NoteX {installed} to {version}.",
    welcome_same: "NoteX {version} is already installed.",
    welcome_newer: "A newer NoteX, {installed}, is installed.",
    welcome_body: "NoteX is a fast, lightweight text editor for Windows. This wizard installs NoteX for all users of this PC and needs administrator approval.\r\n\r\nIf NoteX is running, Setup closes it first. Each user's settings and sessions are kept.",
    update_choice: "&Update NoteX",
    repair_choice: "Reinstall NoteX (&U)",
    remove_choice: "&Remove NoteX",
    remove_title: "Remove NoteX",
    remove_subtitle: "Setup will remove NoteX from this PC.",
    remove_body: "NoteX installed in the folder below will be removed for all users.\r\n\r\n{directory}\r\n\r\nIts Start Menu and desktop shortcuts and Explorer commands are removed too. Each user's settings and sessions (%LOCALAPPDATA%\\notex) are kept.",
    remove_missing: "No installed copy of NoteX was found on this PC.",
    license_title: "License Agreement",
    license_subtitle: "Please read the license agreement before installing NoteX.",
    license_intro: "NoteX is distributed under the GNU General Public License, version 3.",
    accept: "I &accept the license agreement",
    decline: "I &do not accept the license agreement",
    location_title: "Installation Folder",
    location_subtitle: "Choose the folder to install NoteX in.",
    location_label: "Setup will install NoteX in the folder below. To use another folder, click Browse.",
    location_update: "An update is installed in the current folder. To move NoteX, remove it first.",
    required: "Space required: {size}",
    available: "Space available: {size}",
    browse_title: "Choose the folder to install NoteX in.",
    invalid_location: "Enter a full path that starts with a drive letter. NoteX cannot be installed at the root of a drive.",
    options_title: "Additional Tasks",
    options_subtitle: "Choose what else Setup should do.",
    options_label: "Setup will also:",
    desktop: "Create a &desktop shortcut",
    shell: "Add NoteX to the &Explorer menu and Open with",
    shell_note: "Right-clicking a file shows 'Edit with NoteX', and NoteX appears in the Open with list.",
    start_menu_note: "Setup always creates a NoteX shortcut in the Start Menu. You can remove NoteX later from Installed apps in Windows Settings.",
    ready_title: "Ready to Install",
    ready_subtitle: "Setup will install NoteX with these settings.",
    ready_location: "Installation folder",
    ready_tasks: "Tasks",
    ready_start_menu: "Start Menu shortcut",
    ready_desktop: "Desktop shortcut",
    ready_shell: "Explorer menu and Open with",
    ready_update: "The installed NoteX {installed} will be updated.",
    progress_title: "Installing",
    progress_subtitle: "Please wait while Setup installs NoteX.",
    progress_install: "Copying files and registering NoteX...",
    remove_progress_title: "Removing",
    remove_progress_subtitle: "Please wait while Setup removes NoteX.",
    progress_remove: "Removing files and registration...",
    finish_title: "Setup Complete",
    finish_subtitle: "NoteX is ready to use.",
    finish_body: "NoteX {version} has been installed.\r\n\r\nYou can open NoteX from the Start Menu.",
    launch: "&Launch NoteX",
    removed_title: "NoteX Removed",
    removed_subtitle: "NoteX has been removed.",
    removed_body: "NoteX has been removed from this PC.\r\n\r\nEach user's settings and sessions remain in %LOCALAPPDATA%\\notex, so a new installation continues where they left off.",
    failed_title: "Setup Failed",
    failed_subtitle: "Review the details below, then try again.",
    failed_body: "NoteX was not installed. An installation that was already there is left as it was. Setup reported the following.",
    remove_failed_body: "NoteX was not removed. Setup reported the following.",
    remove_failed_title: "NoteX Was Not Removed",
    cancel_question: "Cancel NoteX Setup?",
    running_question: "NoteX is running. If you continue, Setup closes it.\r\n\r\nNoteX asks whether to save documents with unsaved changes. Continue?",
    progress_close: "Closing NoteX. If NoteX asks whether to save, answer it...",
    still_running: "NoteX did not close. Answer its question about unsaved documents or close it, then try again. A NoteX that another Windows user runs must be closed by that user.",
};

fn text() -> &'static Text {
    // LANG_KOREAN
    if unsafe { GetUserDefaultUILanguage() } & 0x3ff == 0x12 { &KOREAN } else { &ENGLISH }
}

/// The pages a control is shown on.
fn pages(id: i32) -> &'static [Page] {
    use Page::*;
    match id {
        WELCOME_TEXT | UPDATE | REMOVE => &[Welcome],
        LICENSE_INTRO | LICENSE_TEXT | ACCEPT | DECLINE => &[License],
        LOCATION_LABEL | LOCATION | BROWSE | SPACE => &[Location],
        OPTIONS_LABEL | DESKTOP | SHELL | SHELL_NOTE | START_MENU_NOTE => &[Options],
        SUMMARY => &[Ready],
        STATUS | PROGRESS => &[Progress],
        FINISH_TEXT => &[Finish, Failed],
        LAUNCH => &[Finish],
        DETAILS => &[Failed],
        _ => &[Welcome, License, Location, Options, Ready, Progress, Finish, Failed],
    }
}

struct Control {
    id: i32,
    window: H,
    bounds: [i32; 4],
}

struct Colors {
    surface: u32,
    footer: u32,
    border: u32,
    text: u32,
    muted: u32,
}

impl Colors {
    fn current() -> (Self, bool) {
        let mut contrast = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, dwFlags: 0, lpszDefaultScheme: null_mut() };
        let high = unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, contrast.cbSize, (&raw mut contrast).cast(), 0) } != 0
            && contrast.dwFlags & HCF_HIGHCONTRASTON != 0;
        if high {
            let color = |index| unsafe { GetSysColor(index) };
            return (
                Self {
                    surface: color(COLOR_WINDOW),
                    footer: color(COLOR_BTNFACE),
                    border: color(COLOR_BTNSHADOW),
                    text: color(COLOR_WINDOWTEXT),
                    muted: color(COLOR_GRAYTEXT),
                },
                true,
            );
        }
        // The light palette of rust-port/src/ui_design.rs: surface, sidebar, border, text, muted.
        (
            Self { surface: rgb(0xffffff), footer: rgb(0xf4f4f2), border: rgb(0xdadadd), text: rgb(0x242428), muted: rgb(0x64646e) },
            false,
        )
    }
}

struct Wizard {
    window: H,
    text: &'static Text,
    page: Page,
    /// Started with --uninstall: only the removal pages.
    removal_only: bool,
    removing: bool,
    installed: Option<Installed>,
    newer_installed: bool,
    version: String,
    directory: Option<PathBuf>,
    controls: Vec<Control>,
    dpi: u32,
    body: H,
    title: H,
    icon: H,
    colors: Colors,
    high_contrast: bool,
    surface_brush: H,
    footer_brush: H,
    border_brush: H,
    busy: bool,
    payload: u64,
}

pub fn run(removal_only: bool, directory: Option<PathBuf>) -> io::Result<()> {
    unsafe {
        let _ = CoInitializeEx(null(), COINIT_APARTMENTTHREADED);
        let init = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_PROGRESS_CLASS | ICC_STANDARD_CLASSES };
        InitCommonControlsEx(&init);
    }
    let instance = unsafe { crate::GetModuleHandleW(null()) };
    let class_name = wide("NoteXSetupWizard");
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(window_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance,
        hIcon: null_mut(),
        hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW as *const u16) },
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: class_name.as_ptr(),
        hIconSm: null_mut(),
    };
    if unsafe { RegisterClassExW(&class) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let text = text();
    let title = wide(text.window);
    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
    let window = unsafe {
        CreateWindowExW(WS_EX_CONTROLPARENT, class_name.as_ptr(), title.as_ptr(), style, CW_USEDEFAULT, CW_USEDEFAULT, 640, 480, null_mut(), null_mut(), instance, null())
    };
    if window.is_null() {
        return Err(io::Error::last_os_error());
    }
    let installed = Installed::find();
    let version = setup_version();
    let newer_installed = installed.as_ref().is_some_and(|installed| version_parts(&installed.version) > version_parts(&version));
    let (colors, high_contrast) = Colors::current();
    let mut wizard = Box::new(Wizard {
        window,
        text,
        page: Page::Welcome,
        removal_only,
        removing: removal_only,
        directory: directory.or_else(|| installed.as_ref().map(|installed| installed.directory.clone())),
        installed,
        newer_installed,
        version,
        controls: Vec::new(),
        dpi: unsafe { GetDpiForWindow(window) }.max(96),
        body: null_mut(),
        title: null_mut(),
        icon: null_mut(),
        colors,
        high_contrast,
        surface_brush: null_mut(),
        footer_brush: null_mut(),
        border_brush: null_mut(),
        busy: false,
        payload: payload_size(),
    });
    wizard.create_resources();
    wizard.create_controls();
    wizard.place_window();
    wizard.layout();
    wizard.show_page(Page::Welcome);
    let pointer = Box::into_raw(wizard);
    unsafe {
        SetWindowLongPtrW(window, GWLP_USERDATA, pointer as isize);
        ShowWindow(window, SW_SHOW);
        SetForegroundWindow(window);
        (*pointer).focus_first();
    }
    let mut message = MSG { hwnd: null_mut(), message: 0, wParam: 0, lParam: 0, time: 0, pt: [0; 2] };
    while unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } > 0 {
        if unsafe { IsDialogMessageW(window, &mut message) } != 0 {
            continue;
        }
        unsafe {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    let mut wizard = unsafe { Box::from_raw(pointer) };
    wizard.release_resources();
    Ok(())
}

fn version_parts(version: &str) -> Vec<u32> {
    let mut parts = version.split('.').map(|part| part.parse().unwrap_or(0)).collect::<Vec<u32>>();
    parts.resize(4, 0);
    parts
}

/// Installed apps records four parts; the product shows three.
fn display_version(version: &str) -> &str {
    match version.strip_suffix(".0") {
        Some(short) if version.split('.').count() == 4 => short,
        _ => version,
    }
}

fn format_size(bytes: u64) -> String {
    let megabytes = bytes as f64 / (1024.0 * 1024.0);
    if megabytes >= 1024.0 { format!("{:.1} GB", megabytes / 1024.0) } else { format!("{megabytes:.1} MB") }
}

fn default_directory() -> PathBuf {
    // Matches the installer script's default. A 32-bit host reports the x86 folder in ProgramFiles.
    std::env::var_os("ProgramW6432")
        .or_else(|| std::env::var_os("ProgramFiles"))
        .map_or_else(|| PathBuf::from(r"C:\Program Files\NoteX"), |root| Path::new(&root).join("NoteX"))
}

impl Wizard {
    fn scale(&self, value: i32) -> i32 {
        (value as i64 * self.dpi as i64 / 96) as i32
    }

    fn create_resources(&mut self) {
        let face = wide("Segoe UI");
        let semibold = wide("Segoe UI Semibold");
        unsafe {
            self.body = CreateFontW(-self.scale(12), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
            self.title = CreateFontW(-self.scale(16), 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, semibold.as_ptr());
            let instance = crate::GetModuleHandleW(null());
            self.icon = LoadImageW(instance, 101 as *const u16, IMAGE_ICON, self.scale(40), self.scale(40), 0);
            let small = LoadImageW(instance, 101 as *const u16, IMAGE_ICON, self.scale(16), self.scale(16), 0);
            let big = LoadImageW(instance, 101 as *const u16, IMAGE_ICON, self.scale(32), self.scale(32), 0);
            for (kind, icon) in [(ICON_SMALL, small), (ICON_BIG, big)] {
                let previous = SendMessageW(self.window, WM_SETICON, kind, icon as isize) as H;
                if !previous.is_null() {
                    DestroyIcon(previous);
                }
            }
            if !self.high_contrast {
                self.surface_brush = CreateSolidBrush(self.colors.surface);
                self.footer_brush = CreateSolidBrush(self.colors.footer);
                self.border_brush = CreateSolidBrush(self.colors.border);
            }
        }
    }

    fn release_resources(&mut self) {
        unsafe {
            for object in [&mut self.body, &mut self.title, &mut self.surface_brush, &mut self.footer_brush, &mut self.border_brush] {
                if !object.is_null() {
                    DeleteObject(*object);
                }
                *object = null_mut();
            }
            if !self.icon.is_null() {
                DestroyIcon(self.icon);
            }
            self.icon = null_mut();
        }
    }

    fn brush(&self, surface: bool) -> H {
        match (self.high_contrast, surface) {
            (true, true) => unsafe { GetSysColorBrush(COLOR_WINDOW) },
            (true, false) => unsafe { GetSysColorBrush(COLOR_BTNFACE) },
            (false, true) => self.surface_brush,
            (false, false) => self.footer_brush,
        }
    }

    fn add(&mut self, id: i32, class: &str, text: &str, style: u32, ex_style: u32, bounds: [i32; 4]) -> H {
        let (class, text) = (wide(class), wide(text));
        let window = unsafe {
            CreateWindowExW(ex_style, class.as_ptr(), text.as_ptr(), WS_CHILD | style, 0, 0, 0, 0, self.window, id as usize as H, crate::GetModuleHandleW(null()), null())
        };
        unsafe { SendMessageW(window, WM_SETFONT, self.body as usize, 0) };
        self.controls.push(Control { id, window, bounds });
        window
    }

    fn create_controls(&mut self) {
        let t = self.text;
        let label = SS_NOPREFIX;
        let check = WS_TABSTOP | WS_GROUP | BS_AUTOCHECKBOX | BS_MULTILINE;
        // Creation order is the tab order: the page, then Back, Next and Cancel.
        self.add(WELCOME_TEXT, "STATIC", "", label, 0, [32, 92, 536, 112]);
        self.add(UPDATE, "BUTTON", t.update_choice, WS_TABSTOP | WS_GROUP | BS_AUTORADIOBUTTON, 0, [32, 236, 536, 24]);
        self.add(REMOVE, "BUTTON", t.remove_choice, BS_AUTORADIOBUTTON, 0, [32, 264, 536, 24]);
        self.add(LICENSE_INTRO, "STATIC", t.license_intro, label | WS_GROUP, 0, [32, 88, 536, 20]);
        let license = self.add(LICENSE_TEXT, "EDIT", &license_text(), WS_TABSTOP | WS_VSCROLL | ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY, WS_EX_CLIENTEDGE, [32, 112, 536, 192]);
        unsafe { SendMessageW(license, EM_SETSEL, 0, 0) };
        self.add(ACCEPT, "BUTTON", t.accept, WS_TABSTOP | WS_GROUP | BS_AUTORADIOBUTTON, 0, [32, 314, 536, 24]);
        let decline = self.add(DECLINE, "BUTTON", t.decline, BS_AUTORADIOBUTTON, 0, [32, 340, 536, 24]);
        unsafe { SendMessageW(decline, BM_SETCHECK, 1, 0) };
        self.add(LOCATION_LABEL, "STATIC", t.location_label, label | WS_GROUP, 0, [32, 92, 536, 40]);
        let directory = self.directory.clone().unwrap_or_else(default_directory);
        self.add(LOCATION, "EDIT", &directory.display().to_string(), WS_TABSTOP | WS_GROUP | ES_AUTOHSCROLL, WS_EX_CLIENTEDGE, [32, 140, 428, 26]);
        self.add(BROWSE, "BUTTON", t.browse, WS_TABSTOP | WS_GROUP | BS_PUSHBUTTON, 0, [468, 139, 100, 28]);
        self.add(SPACE, "STATIC", "", label | WS_GROUP, 0, [32, 184, 536, 96]);
        self.add(OPTIONS_LABEL, "STATIC", t.options_label, label | WS_GROUP, 0, [32, 92, 536, 20]);
        let desktop = self.add(DESKTOP, "BUTTON", t.desktop, check, 0, [32, 120, 536, 24]);
        let shell = self.add(SHELL, "BUTTON", t.shell, check, 0, [32, 150, 536, 24]);
        self.add(SHELL_NOTE, "STATIC", t.shell_note, label | WS_GROUP, 0, [52, 176, 516, 40]);
        self.add(START_MENU_NOTE, "STATIC", t.start_menu_note, label, 0, [32, 300, 536, 44]);
        // A new installation adds the Explorer commands; an update keeps what it has.
        let (want_desktop, want_shell) = match &self.installed {
            Some(installed) => (installed.desktop_shortcut, installed.shell_integration),
            None => (false, true),
        };
        unsafe {
            SendMessageW(desktop, BM_SETCHECK, want_desktop as usize, 0);
            SendMessageW(shell, BM_SETCHECK, want_shell as usize, 0);
        }
        self.add(SUMMARY, "STATIC", "", label | WS_GROUP, 0, [32, 92, 536, 280]);
        self.add(STATUS, "STATIC", "", label | WS_GROUP, 0, [32, 124, 536, 20]);
        self.add(PROGRESS, "msctls_progress32", "", PBS_MARQUEE, 0, [32, 152, 536, 16]);
        self.add(FINISH_TEXT, "STATIC", "", label | WS_GROUP, 0, [32, 92, 536, 84]);
        let launch = self.add(LAUNCH, "BUTTON", t.launch, check, 0, [32, 188, 536, 24]);
        unsafe { SendMessageW(launch, BM_SETCHECK, 1, 0) };
        self.add(DETAILS, "EDIT", "", WS_TABSTOP | WS_GROUP | WS_VSCROLL | ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY, WS_EX_CLIENTEDGE, [32, 160, 536, 210]);
        self.add(VERSION_LABEL, "STATIC", &format!("NoteX {}", self.version), label | WS_GROUP, 0, [24, 404, 200, 20]);
        self.add(BACK, "BUTTON", t.back, WS_TABSTOP | WS_GROUP | BS_PUSHBUTTON, 0, [288, 398, 92, 28]);
        self.add(NEXT, "BUTTON", t.next, WS_TABSTOP | WS_GROUP | BS_DEFPUSHBUTTON, 0, [384, 398, 92, 28]);
        self.add(CANCEL, "BUTTON", t.cancel, WS_TABSTOP | WS_GROUP | BS_PUSHBUTTON, 0, [484, 398, 92, 28]);
        let remove = self.removal_only || self.newer_installed;
        unsafe {
            SendMessageW(self.item(if remove { REMOVE } else { UPDATE }), BM_SETCHECK, 1, 0);
            EnableWindow(self.item(UPDATE), (!self.newer_installed) as i32);
        }
        if let Some(installed) = &self.installed
            && version_parts(&installed.version) == version_parts(&self.version)
        {
            self.set_text(UPDATE, self.text.repair_choice);
        }
    }

    fn item(&self, id: i32) -> H {
        self.controls.iter().find(|control| control.id == id).map_or(null_mut(), |control| control.window)
    }

    fn checked(&self, id: i32) -> bool {
        unsafe { SendMessageW(self.item(id), BM_GETCHECK, 0, 0) == 1 }
    }

    fn set_text(&self, id: i32, text: &str) {
        let text = wide(text);
        unsafe { SetWindowTextW(self.item(id), text.as_ptr()) };
    }

    fn enable(&self, id: i32, enabled: bool) {
        unsafe { EnableWindow(self.item(id), enabled as i32) };
    }

    fn window_text(&self, id: i32) -> String {
        let window = self.item(id);
        let length = unsafe { GetWindowTextLengthW(window) }.max(0) as usize;
        let mut buffer = vec![0u16; length + 1];
        let copied = unsafe { GetWindowTextW(window, buffer.as_mut_ptr(), buffer.len() as i32) }.max(0) as usize;
        String::from_utf16_lossy(&buffer[..copied])
    }

    fn place_window(&self) {
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let mut frame = RECT { left: 0, top: 0, right: self.scale(WIDTH), bottom: self.scale(HEIGHT) };
        unsafe { AdjustWindowRectExForDpi(&mut frame, style, 0, WS_EX_CONTROLPARENT, self.dpi) };
        let (width, height) = (frame.right - frame.left, frame.bottom - frame.top);
        let mut monitor = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, rcMonitor: RECT::default(), rcWork: RECT::default(), dwFlags: 0 };
        unsafe { GetMonitorInfoW(MonitorFromWindow(self.window, MONITOR_DEFAULTTONEAREST), &mut monitor) };
        let work = monitor.rcWork;
        let x = work.left + ((work.right - work.left) - width).max(0) / 2;
        let y = work.top + ((work.bottom - work.top) - height).max(0) / 2;
        unsafe { SetWindowPos(self.window, null_mut(), x, y, width, height, SWP_NOZORDER | SWP_NOACTIVATE) };
    }

    fn layout(&self) {
        for control in &self.controls {
            let [x, y, width, height] = control.bounds;
            unsafe {
                SetWindowPos(control.window, null_mut(), self.scale(x), self.scale(y), self.scale(width), self.scale(height), SWP_NOZORDER | SWP_NOACTIVATE);
                SendMessageW(control.window, WM_SETFONT, self.body as usize, 1);
            }
        }
    }

    fn dpi_changed(&mut self, dpi: u32, suggested: &RECT) {
        self.release_resources();
        self.dpi = dpi.max(96);
        self.create_resources();
        unsafe {
            SetWindowPos(self.window, null_mut(), suggested.left, suggested.top, suggested.right - suggested.left, suggested.bottom - suggested.top, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        self.layout();
        unsafe { InvalidateRect(self.window, null(), 1) };
    }

    fn removing_choice(&self) -> bool {
        self.removal_only || self.checked(REMOVE)
    }

    fn install_directory(&self) -> Option<PathBuf> {
        match &self.installed {
            Some(installed) if !self.removal_only => Some(installed.directory.clone()),
            _ if self.removal_only => self.directory.clone(),
            _ => Some(PathBuf::from(self.window_text(LOCATION).trim())),
        }
    }

    fn header(&self) -> (String, String) {
        let t = self.text;
        let version = |text: &str| {
            text.replace("{version}", &self.version)
                .replace("{installed}", self.installed.as_ref().map_or("", |installed| display_version(&installed.version)))
        };
        let (title, subtitle) = match self.page {
            Page::Welcome if self.removal_only => (t.remove_title, t.remove_subtitle.to_owned()),
            Page::Welcome => {
                let subtitle = match &self.installed {
                    _ if self.newer_installed => t.welcome_newer,
                    Some(installed) if version_parts(&installed.version) == version_parts(&self.version) => t.welcome_same,
                    Some(_) => t.welcome_update,
                    None => t.welcome_install,
                };
                (t.welcome_title, version(subtitle))
            }
            Page::License => (t.license_title, t.license_subtitle.to_owned()),
            Page::Location => (t.location_title, t.location_subtitle.to_owned()),
            Page::Options => (t.options_title, t.options_subtitle.to_owned()),
            Page::Ready => (t.ready_title, t.ready_subtitle.to_owned()),
            Page::Progress if self.removing => (t.remove_progress_title, t.remove_progress_subtitle.to_owned()),
            Page::Progress => (t.progress_title, t.progress_subtitle.to_owned()),
            Page::Finish if self.removing => (t.removed_title, t.removed_subtitle.to_owned()),
            Page::Finish => (t.finish_title, t.finish_subtitle.to_owned()),
            Page::Failed if self.removing => (t.remove_failed_title, t.failed_subtitle.to_owned()),
            Page::Failed => (t.failed_title, t.failed_subtitle.to_owned()),
        };
        (title.to_owned(), subtitle)
    }

    fn show_page(&mut self, page: Page) {
        self.page = page;
        let t = self.text;
        for control in &self.controls {
            let visible = pages(control.id).contains(&page)
                && !(page == Page::Welcome && matches!(control.id, UPDATE | REMOVE) && (self.installed.is_none() || self.removal_only));
            unsafe { ShowWindow(control.window, if visible { SW_SHOW } else { SW_HIDE }) };
        }
        match page {
            Page::Welcome => {
                let body = if self.removal_only {
                    match &self.directory {
                        Some(directory) => t.remove_body.replace("{directory}", &directory.display().to_string()),
                        None => t.remove_missing.to_owned(),
                    }
                } else {
                    t.welcome_body.to_owned()
                };
                self.set_text(WELCOME_TEXT, &body);
            }
            Page::Location => {
                let updating = self.installed.is_some();
                unsafe { SendMessageW(self.item(LOCATION), EM_SETREADONLY, updating as usize, 0) };
                self.enable(BROWSE, !updating);
                if updating {
                    self.set_text(LOCATION_LABEL, t.location_update);
                }
                self.update_space();
            }
            Page::Ready => {
                let mut summary = String::new();
                if let Some(installed) = &self.installed {
                    summary += &t.ready_update.replace("{installed}", display_version(&installed.version));
                    summary += "\r\n\r\n";
                }
                let directory = self.install_directory().unwrap_or_default();
                summary += &format!("{}:\r\n      {}\r\n\r\n{}:", t.ready_location, directory.display(), t.ready_tasks);
                let tasks = [(true, t.ready_start_menu), (self.checked(DESKTOP), t.ready_desktop), (self.checked(SHELL), t.ready_shell)];
                for (_, task) in tasks.iter().filter(|(chosen, _)| *chosen) {
                    summary += &format!("\r\n      {task}");
                }
                self.set_text(SUMMARY, &summary);
            }
            Page::Progress => {
                self.set_text(STATUS, if self.removing { t.progress_remove } else { t.progress_install });
                unsafe { SendMessageW(self.item(PROGRESS), PBM_SETMARQUEE, 1, 30) };
            }
            Page::Finish => {
                let body = if self.removing { t.removed_body.to_owned() } else { t.finish_body.replace("{version}", &self.version) };
                self.set_text(FINISH_TEXT, &body);
                unsafe { ShowWindow(self.item(LAUNCH), if self.removing { SW_HIDE } else { SW_SHOW }) };
            }
            _ => {}
        }
        // Buttons.
        let next = match page {
            Page::Welcome if self.removing_choice() => t.remove,
            Page::Ready => t.install,
            Page::Finish => t.finish,
            Page::Failed => t.close,
            _ => t.next,
        };
        self.set_text(NEXT, next);
        let back = matches!(page, Page::License | Page::Location | Page::Options | Page::Ready);
        let footer = !matches!(page, Page::Finish | Page::Failed);
        // Finish and Close stand alone at the right, where Cancel was.
        let x = if footer { 384 } else { 484 };
        if let Some(control) = self.controls.iter_mut().find(|control| control.id == NEXT) {
            control.bounds[0] = x;
        }
        unsafe {
            SetWindowPos(self.item(NEXT), null_mut(), self.scale(x), self.scale(398), self.scale(92), self.scale(28), SWP_NOZORDER | SWP_NOACTIVATE);
            ShowWindow(self.item(BACK), if footer { SW_SHOW } else { SW_HIDE });
            ShowWindow(self.item(CANCEL), if footer { SW_SHOW } else { SW_HIDE });
            EnableMenuItem(GetSystemMenu(self.window, 0), SC_CLOSE, MF_BYCOMMAND | if page == Page::Progress { MF_GRAYED } else { MF_ENABLED });
        }
        self.enable(BACK, back && !self.removal_only);
        self.enable(CANCEL, page != Page::Progress);
        self.update_next();
        unsafe { InvalidateRect(self.window, null(), 1) };
    }

    fn update_next(&self) {
        let enabled = match self.page {
            Page::Welcome if self.removal_only => self.directory.is_some(),
            Page::Welcome => !(self.newer_installed && !self.checked(REMOVE)),
            Page::License => self.checked(ACCEPT),
            Page::Location => !self.window_text(LOCATION).trim().is_empty(),
            Page::Progress => false,
            _ => true,
        };
        self.enable(NEXT, enabled);
    }

    fn focus_first(&self) {
        let first = match self.page {
            Page::Welcome if !self.removal_only && self.installed.is_some() => if self.checked(REMOVE) { REMOVE } else { UPDATE },
            Page::License => ACCEPT,
            Page::Location if self.installed.is_none() => LOCATION,
            Page::Options => DESKTOP,
            Page::Finish if !self.removing => LAUNCH,
            _ => NEXT,
        };
        let window = self.item(first);
        let window = if unsafe { IsWindowEnabled(window) } != 0 && unsafe { IsWindowVisible(window) } != 0 { window } else { self.item(NEXT) };
        unsafe { SetFocus(window) };
    }

    fn go(&mut self, page: Page) {
        self.show_page(page);
        self.focus_first();
    }

    fn update_space(&self) {
        let t = self.text;
        let mut text = t.required.replace("{size}", &format_size(self.payload));
        if let Some(directory) = self.install_directory() {
            // The nearest folder that exists, since the installation folder may not yet.
            let existing = directory.ancestors().find(|path| path.is_dir());
            if let Some(existing) = existing {
                let mut available = 0u64;
                let path = wide(existing);
                if unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut available, null_mut(), null_mut()) } != 0 {
                    text += "\r\n";
                    text += &t.available.replace("{size}", &format_size(available));
                }
            }
        }
        self.set_text(SPACE, &text);
    }

    fn browse(&self) {
        let title = wide(self.text.browse_title);
        let mut name = [0u16; 260];
        let info = BROWSEINFOW {
            hwndOwner: self.window,
            pidlRoot: null(),
            pszDisplayName: name.as_mut_ptr(),
            lpszTitle: title.as_ptr(),
            ulFlags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE,
            lpfn: 0,
            lParam: 0,
            iImage: 0,
        };
        let list = unsafe { SHBrowseForFolderW(&info) };
        if list.is_null() {
            return;
        }
        let mut path = [0u16; 32768];
        let found = unsafe { SHGetPathFromIDListW(list, path.as_mut_ptr()) } != 0;
        unsafe { CoTaskMemFree(list) };
        if !found {
            return;
        }
        let length = path.iter().position(|&unit| unit == 0).unwrap_or(0);
        let mut folder = PathBuf::from(String::from_utf16_lossy(&path[..length]));
        // Like other installers, a chosen parent folder gets its own NoteX folder.
        if !folder.file_name().is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("NoteX")) {
            folder.push("NoteX");
        }
        self.set_text(LOCATION, &folder.display().to_string());
        self.update_space();
    }

    fn valid_location(&self) -> bool {
        let text = self.window_text(LOCATION);
        let path = Path::new(text.trim());
        let bytes = text.trim().as_bytes();
        let drive = bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && matches!(bytes[2], b'\\' | b'/');
        drive && path.parent().is_some() && path.file_name().is_some() && !text.contains(['*', '?', '"', '<', '>', '|'])
    }

    fn next(&mut self) {
        if self.busy {
            return;
        }
        match self.page {
            Page::Welcome if self.removing_choice() => {
                if self.may_close_running(true) {
                    self.start(true);
                }
            }
            Page::Welcome => self.go(Page::License),
            Page::License => self.go(Page::Location),
            Page::Location => {
                if self.installed.is_none() && !self.valid_location() {
                    let (message, title) = (wide(self.text.invalid_location), wide(self.text.window));
                    unsafe { MessageBoxW(self.window, message.as_ptr(), title.as_ptr(), MB_ICONWARNING) };
                    unsafe { SetFocus(self.item(LOCATION)) };
                    return;
                }
                self.go(Page::Options)
            }
            Page::Options => self.go(Page::Ready),
            Page::Ready => {
                if self.may_close_running(false) {
                    self.start(false);
                }
            }
            Page::Finish => {
                if !self.removing && self.checked(LAUNCH)
                    && let Some(directory) = self.install_directory()
                {
                    launch(&directory.join("NoteX.exe"));
                }
                unsafe { DestroyWindow(self.window) };
            }
            Page::Failed => unsafe {
                DestroyWindow(self.window);
            },
            Page::Progress => {}
        }
    }

    fn back(&mut self) {
        let page = match self.page {
            Page::License => Page::Welcome,
            Page::Location => Page::License,
            Page::Options => Page::Location,
            Page::Ready => Page::Options,
            page => page,
        };
        self.go(page);
    }

    fn cancel(&mut self) {
        match self.page {
            Page::Progress => {}
            Page::Finish | Page::Failed => unsafe {
                DestroyWindow(self.window);
            },
            _ => {
                let (message, title) = (wide(self.text.cancel_question), wide(self.text.window));
                if unsafe { MessageBoxW(self.window, message.as_ptr(), title.as_ptr(), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) } == IDYES {
                    unsafe { DestroyWindow(self.window) };
                }
            }
        }
    }

    fn plan(&self, uninstall: bool) -> Plan {
        Plan {
            uninstall,
            directory: self.install_directory(),
            desktop_shortcut: self.checked(DESKTOP),
            shell_integration: self.checked(SHELL),
        }
    }

    /// Asks before closing a running NoteX. True to go on: none runs, or the user agreed.
    fn may_close_running(&self, uninstall: bool) -> bool {
        if running::find(&affected_directories(&self.plan(uninstall))).is_empty() {
            return true;
        }
        let (message, title) = (wide(self.text.running_question), wide(self.text.window));
        unsafe { MessageBoxW(self.window, message.as_ptr(), title.as_ptr(), MB_YESNO | MB_ICONQUESTION) == IDYES }
    }

    fn start(&mut self, uninstall: bool) {
        self.removing = uninstall;
        self.busy = true;
        let plan = self.plan(uninstall);
        self.go(Page::Progress);
        let window = self.window as usize;
        let running = running::find(&affected_directories(&plan));
        if !running.is_empty() {
            self.set_text(STATUS, self.text.progress_close);
        }
        let still_running = self.text.still_running;
        std::thread::spawn(move || {
            if !running.is_empty() {
                // NoteX asks about unsaved documents itself, in its own window.
                if !running::close(&running, crate::CLOSE_WAIT) {
                    let result = Box::into_raw(Box::new(Err::<(), String>(still_running.to_owned())));
                    if unsafe { PostMessageW(window as H, DONE, 0, result as isize) } == 0 {
                        drop(unsafe { Box::from_raw(result) });
                    }
                    return;
                }
                unsafe { PostMessageW(window as H, CLOSED, 0, 0) };
            }
            let result = match invoke_installer(&plan) {
                Ok(output) if output.status.success() => Ok(()),
                Ok(output) => Err(failure_details(&output)),
                Err(error) => Err(error.to_string()),
            };
            let result = Box::into_raw(Box::new(result));
            if unsafe { PostMessageW(window as H, DONE, 0, result as isize) } == 0 {
                drop(unsafe { Box::from_raw(result) });
            }
        });
    }

    fn finished(&mut self, result: Result<(), String>) {
        self.busy = false;
        match result {
            Ok(()) => self.go(Page::Finish),
            Err(details) => {
                self.set_text(DETAILS, &details.replace("\r\n", "\n").replace('\n', "\r\n"));
                let message = if self.removing { self.text.remove_failed_body } else { self.text.failed_body };
                self.set_text(FINISH_TEXT, message);
                self.go(Page::Failed);
            }
        }
    }

    fn paint(&self, dc: H) {
        unsafe {
            let (width, header) = (self.scale(WIDTH), self.scale(HEADER));
            let left = self.scale(24);
            let size = self.scale(40);
            DrawIconEx(dc, left, (header - size) / 2, self.icon, size, size, 0, null_mut(), DI_NORMAL);
            SetBkMode(dc, TRANSPARENT);
            let (title, subtitle) = self.header();
            let text_left = left + size + self.scale(16);
            let previous = SelectObject(dc, self.title);
            SetTextColor(dc, self.colors.text);
            let mut area = RECT { left: text_left, top: self.scale(14), right: width - self.scale(24), bottom: self.scale(38) };
            let title = wide(title);
            DrawTextW(dc, title.as_ptr(), -1, &mut area, DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
            SelectObject(dc, self.body);
            SetTextColor(dc, self.colors.muted);
            let mut area = RECT { left: text_left, top: self.scale(40), right: width - self.scale(24), bottom: self.scale(60) };
            let subtitle = wide(subtitle);
            DrawTextW(dc, subtitle.as_ptr(), -1, &mut area, DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
            SelectObject(dc, previous);
        }
    }

    fn erase(&self, dc: H) {
        let mut client = RECT::default();
        unsafe { GetClientRect(self.window, &mut client) };
        let footer = self.scale(FOOTER);
        let line = self.scale(1).max(1);
        let border = if self.high_contrast { unsafe { GetSysColorBrush(COLOR_BTNSHADOW) } } else { self.border_brush };
        unsafe {
            FillRect(dc, &RECT { bottom: footer, ..client }, self.brush(true));
            FillRect(dc, &RECT { top: footer, ..client }, self.brush(false));
            let header = self.scale(HEADER);
            FillRect(dc, &RECT { top: header, bottom: header + line, ..client }, border);
            FillRect(dc, &RECT { top: footer, bottom: footer + line, ..client }, border);
        }
    }

    fn control_color(&self, dc: H, control: H) -> isize {
        let id = self.controls.iter().find(|item| item.window == control).map_or(0, |item| item.id);
        let surface = !matches!(id, VERSION_LABEL | BACK | NEXT | CANCEL);
        let muted = matches!(id, SHELL_NOTE | START_MENU_NOTE | VERSION_LABEL);
        unsafe {
            SetTextColor(dc, if muted { self.colors.muted } else { self.colors.text });
            SetBkColor(dc, if surface { self.colors.surface } else { self.colors.footer });
        }
        self.brush(surface) as isize
    }
}

/// Starts NoteX as the signed-in user rather than with the administrator rights
/// of setup: Explorer opens the program it is given in its own session.
pub fn launch(executable: &Path) {
    let mut windows = [0u16; 260];
    let length = unsafe { GetWindowsDirectoryW(windows.as_mut_ptr(), windows.len() as u32) } as usize;
    if length == 0 || length >= windows.len() {
        return;
    }
    let explorer = PathBuf::from(String::from_utf16_lossy(&windows[..length])).join("explorer.exe");
    let _ = std::process::Command::new(explorer).arg(executable).spawn();
}

unsafe extern "system" fn window_proc(window: H, message: u32, w: usize, l: isize) -> isize {
    let wizard = unsafe { (GetWindowLongPtrW(window, GWLP_USERDATA) as *mut Wizard).as_mut() };
    let Some(wizard) = wizard else {
        return unsafe { DefWindowProcW(window, message, w, l) };
    };
    match message {
        WM_COMMAND => {
            let (id, code) = ((w & 0xffff) as i32, w >> 16);
            match (id, code) {
                (NEXT, BN_CLICKED) if unsafe { IsWindowEnabled(wizard.item(NEXT)) } != 0 => wizard.next(),
                (BACK, BN_CLICKED) => wizard.back(),
                (CANCEL, BN_CLICKED) => wizard.cancel(),
                (BROWSE, BN_CLICKED) => wizard.browse(),
                (ACCEPT | DECLINE | UPDATE | REMOVE, BN_CLICKED) => {
                    if wizard.page == Page::Welcome {
                        wizard.set_text(NEXT, if wizard.removing_choice() { wizard.text.remove } else { wizard.text.next });
                    }
                    wizard.update_next();
                }
                (LOCATION, EN_CHANGE) => {
                    wizard.update_next();
                    if wizard.page == Page::Location {
                        wizard.update_space();
                    }
                }
                _ => {}
            }
            0
        }
        DM_GETDEFID => ((DC_HASDEFID << 16) | NEXT as usize) as isize,
        WM_ERASEBKGND => {
            wizard.erase(w as H);
            1
        }
        WM_PRINTCLIENT => {
            wizard.erase(w as H);
            wizard.paint(w as H);
            0
        }
        WM_PAINT => {
            let mut paint = PAINTSTRUCT { hdc: null_mut(), fErase: 0, rcPaint: RECT::default(), fRestore: 0, fIncUpdate: 0, rgbReserved: [0; 32] };
            let dc = unsafe { BeginPaint(window, &mut paint) };
            wizard.paint(dc);
            unsafe { EndPaint(window, &paint) };
            0
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN if !wizard.high_contrast => wizard.control_color(w as H, l as H),
        WM_CTLCOLOREDIT => unsafe { DefWindowProcW(window, message, w, l) },
        WM_DPICHANGED => {
            let suggested = unsafe { *(l as *const RECT) };
            wizard.dpi_changed(((w >> 16) & 0xffff) as u32, &suggested);
            0
        }
        WM_SYSCOLORCHANGE | WM_SETTINGCHANGE => {
            let (colors, high_contrast) = Colors::current();
            if high_contrast != wizard.high_contrast || colors.surface != wizard.colors.surface {
                wizard.release_resources();
                wizard.colors = colors;
                wizard.high_contrast = high_contrast;
                wizard.create_resources();
                wizard.layout();
                unsafe { InvalidateRect(window, null(), 1) };
            }
            unsafe { DefWindowProcW(window, message, w, l) }
        }
        CLOSED => {
            let text = if wizard.removing { wizard.text.progress_remove } else { wizard.text.progress_install };
            wizard.set_text(STATUS, text);
            0
        }
        DONE => {
            let result = unsafe { Box::from_raw(l as *mut Result<(), String>) };
            wizard.finished(*result);
            0
        }
        WM_CLOSE => {
            wizard.cancel();
            0
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => unsafe { DefWindowProcW(window, message, w, l) },
    }
}
