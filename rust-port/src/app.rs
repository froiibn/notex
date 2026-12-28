use std::cell::{Cell, RefCell};
use std::ffi::{OsStr, OsString, c_void};
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::rc::Rc;
use std::sync::{
    Mutex,
    atomic::{AtomicBool, AtomicPtr, Ordering},
};
use std::time::Instant;

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, ClientToScreen, EndPaint, GetSysColorBrush, HDC, InvalidateRect, PAINTSTRUCT,
    ScreenToClient,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Controls::Dialogs::{
    CommDlgExtendedError, GetOpenFileNameW, GetSaveFileNameW, OFN_ALLOWMULTISELECT, OFN_EXPLORER,
    OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows_sys::Win32::UI::Controls::{
    CDDS_ITEMPREPAINT, CDDS_PREPAINT, CDIS_SELECTED, CDRF_DODEFAULT, CDRF_NEWFONT,
    CDRF_NOTIFYITEMDRAW, DRAWITEMSTRUCT, ICC_LISTVIEW_CLASSES, ICC_TAB_CLASSES,
    ICC_TREEVIEW_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx, LVIS_SELECTED,
    LVM_INSERTITEMW, LVM_SETITEMW, LVN_ITEMCHANGED, NM_CLICK, NM_CUSTOMDRAW, NM_DBLCLK, NM_RCLICK, NM_RETURN,
    NMHDR, NMITEMACTIVATE, NMLISTVIEW, NMLVCUSTOMDRAW, NMMOUSE, NMTBCUSTOMDRAW, NMTREEVIEWW,
    NMTVKEYDOWN, TVE_EXPAND, TVN_ITEMEXPANDEDW, TVN_ITEMEXPANDINGW, TVN_KEYDOWN,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetCapture, GetFocus, IsWindowEnabled, ReleaseCapture, SetCapture, SetFocus, VK_DELETE,
    GetKeyState, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_F2, VK_SPACE, VK_UP,
};
use windows_sys::Win32::UI::Shell::{
    DragAcceptFiles, DragFinish, DragQueryFileW, DragQueryPoint, HDROP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

use crate::app_info;
use crate::auto_indent::{self, Mode as IndentMode};
use crate::change_history;
use crate::encrypted_file;
use crate::password_prompt;
use crate::updater;
use crate::character_panel::{self, CharacterPanel};
use crate::cli::Startup;
use crate::clipboard_formats;
use crate::clipboard_history::{self, ClipboardHistory};
use crate::column_editor::{self, ColumnEditor};
use crate::comments;
use crate::compare::{self, Compare};
use crate::completion::{self, Completion, CompletionMode};
use crate::dark_mode::{self, Theme as AppTheme};
use crate::divider;
use crate::document::{self, Encoding};
use crate::document_info;
use crate::document_list::{self, DocumentKey, DocumentList};
use crate::document_map::{self, DocumentMap};
use crate::document_switcher::{self, Switcher};
use crate::dpi::Metrics;
use crate::edge_guides;
use crate::edit_ops;
use crate::editor::{
    DocumentRef, Editor, SCN_FOCUSIN, SCN_MODIFIED, SCN_PAINTED, SCN_SAVEPOINTLEFT,
    SCN_SAVEPOINTREACHED, SCN_UPDATEUI, SCN_ZOOM, Theme, UserLanguage, ViewState,
};
use crate::editor_settings::{self, Settings};
use crate::external_reload::{self, Action as ReloadAction};
use crate::file_backup;
use crate::file_dialog_settings::{Purpose as FileDialogPurpose, Selection as FileSelection};
use crate::file_load;
use crate::file_ops::{self, OpenWith};
use crate::find_char::{self, FindChar};
use crate::folding;
use crate::function_list::{self, FunctionList};
use crate::hash_tools::{self, HashTools};
use crate::identity::{APP_NAME, APP_NAME_W, WINDOW_CLASS};
use crate::incremental_search::{self, IncrementalSearch};
use crate::instance::{self, Instance, StartupRequest};
use crate::editing_engine::OwnedDocument;
use crate::large_utf8_loader;
use crate::localization::{self, Locale};
use crate::ui_text::{tr, tr_w, translate_menu};
use crate::macros;
use crate::panel_widths::PreviewDrop;
use crate::markdown_preview::{self, Preview as MarkdownPreview};
use crate::matching_pairs;
use crate::navigation;
use crate::plugin_admin;
use crate::plugin_api::{self, PluginHost};
use crate::plugin_encoding::Mode as PluginEncoding;
use crate::plugin_lexer::{ExternalIndent, ExternalLexer};
use crate::plugin_session;
use crate::plugins::*;
use crate::preferences;
use crate::printing::Printing;
use crate::projects::{self, ProjectPanels};
use crate::recent::{self, RecentFiles};
use crate::recovery_settings::{self, BackupMode};
use crate::run_commands::{self, RunCommands};
use crate::search::{
    self, FIND, FIND_ALL_CURRENT, FIND_ALL_OPEN, FIND_NEXT, FIND_PREVIOUS, OPEN_DOCUMENT_MATCH,
    REPLACE, Search, SearchDocument,
};
use crate::search_files::{self, FIND_IN_FILES, FindInFiles, OPEN_FILE_MATCH};
use crate::session::{self, FileStamp, Pane, Session, Snapshot, ThemeSource, valid_untitled_name};
use crate::session_xml;
use crate::shortcut_mapper::{self, Mapper as ShortcutMapper};
use crate::split_layout;
use crate::status_bar::{self, StatusBar};
use crate::style_configurator;
use crate::toolbar::Toolbar;
use crate::toolbar_band::ToolbarBand;
use crate::toolbar_icons::Choice as ToolbarIcons;
use crate::tray::{self, Tray};
use crate::udl_manager;
use crate::udl_manager::catalog::Catalog;
use crate::url_links;
use crate::view_mode::{self, WindowView};
use crate::view_settings::{self, CharacterDisplay, ScrollSync};
use crate::window_manager;
use crate::workbench;
use crate::workspace::Workspace;
use crate::builtin_panels::{Panel as BuiltinPanel, Region as BuiltinRegion};
use crate::{tab_colors, tab_drag};

const STATUS_HEIGHT: i32 = 27;
const DOCUMENT_SIDEBAR_WIDTH: i32 = 216;
const SPLITTER_WIDTH: i32 = workbench::DIVIDER_WIDTH;
const SCI_GETCURRENTPOS: u32 = 2008;
const SCI_GETANCHOR: u32 = 2009;
const SCI_SCROLLCARET: u32 = 2169;
const SESSION_TIMER: usize = 1;
const FUNCTION_LIST_TIMER: usize = 2;
const FILE_CHANGE_TIMER: usize = 3;
const STARTUP_RELAY_TIMER: usize = 4;
const URL_TIMER: usize = 5;
const END_SESSION_TIMER: usize = 6;
/// Offers a found update once no dialog is open.
const UPDATE_TIMER: usize = 10;
// The main window's timers, its features' included, need distinct IDs: one handler
// takes the WM_TIMER of another with the same ID. 0.1.24 gave the update timer the ID
// of the Markdown preview refresh, which then never rendered.
const _: () = {
    let ids = [
        SESSION_TIMER,
        FUNCTION_LIST_TIMER,
        FILE_CHANGE_TIMER,
        STARTUP_RELAY_TIMER,
        URL_TIMER,
        END_SESSION_TIMER,
        UPDATE_TIMER,
        markdown_preview::REFRESH_TIMER,
        markdown_preview::IMAGE_TIMER,
        compare::TIMER,
    ];
    let mut index = 0;
    while index < ids.len() {
        let mut other = index + 1;
        while other < ids.len() {
            assert!(ids[index] != ids[other], "two main window timers share an ID");
            other += 1;
        }
        index += 1;
    }
};
const WM_STARTUP_RELAY: u32 = WM_APP + 1;
const WM_SWITCH_DOCUMENT: u32 = WM_APP + 3;
/// Asks for the password of the active tab if it is locked, after the switch to it is done.
const WM_UNLOCK_ACTIVE: u32 = WM_APP + 5;
/// The automatic check found a newer release, which `UPDATE_FOUND` holds.
const WM_UPDATE_FOUND: u32 = WM_APP + 6;
static UPDATE_FOUND: Mutex<Option<updater::Release>> = Mutex::new(None);
static PRIMARY_WINDOW: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
static STARTUP_ACCEPTING: AtomicBool = AtomicBool::new(false);
static STARTUP_REQUESTS: Mutex<Vec<StartupRequest>> = Mutex::new(Vec::new());

struct FileNotice {
    window: HWND,
    id: usize,
    path: Vec<u16>,
    current: usize,
    pane: Pane,
    current_index: usize,
    current_language: isize,
    current_path: Vec<u16>,
    other_paths: Vec<(usize, OsString)>,
}

unsafe fn reply_buffer_path(path: &[u16], lparam: LPARAM) -> LRESULT {
    let output = lparam as *mut u16;
    if !output.is_null() {
        if !output.is_aligned() {
            return -1;
        }
        unsafe { std::ptr::copy_nonoverlapping(path.as_ptr(), output, path.len()) };
    }
    (path.len() - 1) as isize
}

impl FileNotice {
    fn query(&self, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        match message {
            NPPM_GETCURRENTBUFFERID => Some(self.current as isize),
            NPPM_GETCURRENTVIEW => Some(self.pane as isize),
            NPPM_GETCURRENTSCINTILLA | NPPM_GETCURRENTLANGTYPE => {
                let output = lparam as *mut i32;
                let valid = !output.is_null() && output.is_aligned();
                if valid {
                    let value = if message == NPPM_GETCURRENTSCINTILLA {
                        self.pane as i32
                    } else {
                        self.current_language as i32
                    };
                    unsafe { output.write(value) };
                }
                Some(valid as isize)
            }
            NPPM_GETCURRENTDOCINDEX if lparam == self.pane as isize => {
                Some(self.current_index as isize)
            }
            NPPM_GETFULLCURRENTPATH
            | NPPM_GETCURRENTDIRECTORY
            | NPPM_GETFILENAME
            | plugin_api::NPPM_GETNAMEPART
            | plugin_api::NPPM_GETEXTPART => Some(unsafe {
                plugin_api::current_path_message(
                    message,
                    &OsString::from_wide(&self.current_path[..self.current_path.len() - 1]),
                    wparam,
                    lparam,
                )
            }),
            NPPM_GETFULLPATHFROMBUFFERID => {
                let path = if self.id != 0 && wparam == self.id {
                    &self.path
                } else if wparam == self.current {
                    &self.current_path
                } else if let Some((_, path)) =
                    self.other_paths.iter().find(|entry| entry.0 == wparam)
                {
                    return Some(unsafe { reply_buffer_path(&wide(path), lparam) });
                } else {
                    return Some(-1);
                };
                Some(unsafe { reply_buffer_path(path, lparam) })
            }
            _ => None,
        }
    }
}

thread_local! {
    #[allow(clippy::missing_const_for_thread_local)] // GNU Windows lowers this to dynamic TLS.
    static FILE_NOTICE: RefCell<Option<FileNotice>> = const { RefCell::new(None) };
}
const NEW: u16 = 100;
const OPEN: u16 = 101;
const SAVE: u16 = 102;
const SAVE_AS: u16 = 103;
const EXIT: u16 = 104;
const CLOSE_TAB: u16 = 105;
const SAVE_ALL: u16 = 106;
const NEXT_TAB: u16 = 107;
const PREVIOUS_TAB: u16 = 108;
const SWITCH_NEXT: u16 = 50004;
const SWITCH_PREVIOUS: u16 = 50003;
const TAB_TO_START: u16 = 10005;
const TAB_TO_END: u16 = 10006;
const TAB_FORWARD: u16 = 44098;
const TAB_BACKWARD: u16 = 44099;
const RELOAD: u16 = 109;
const CLOSE_ALL: u16 = 110;
const CLOSE_OTHERS: u16 = 111;
const REOPEN_TAB: u16 = 112;
const SAVE_COPY_AS: u16 = 113;
const RENAME_FILE: u16 = 114;
const DELETE_FILE: u16 = 115;
const OPEN_CONTAINING_FOLDER: u16 = 116;
const OPEN_DEFAULT_VIEWER: u16 = 117;
const OPEN_COMMAND_PROMPT: u16 = 118;
const OPEN_POWERSHELL: u16 = 119;
const CLOSE_TABS_LEFT: u16 = 120;
const CLOSE_TABS_RIGHT: u16 = 121;
const CLOSE_UNCHANGED: u16 = 122;
const CLOSE_UNPINNED: u16 = 123;
const PIN_TAB: u16 = 124;
const PRINT: u16 = 125;
const PAGE_SETUP: u16 = 126;
const PRINT_NOW: u16 = 127;
const LOAD_SESSION: u16 = 128;
const SAVE_SESSION: u16 = 129;
const PRINT_SELECTION: u16 = 130;
const OPEN_FOLDER_WORKSPACE: u16 = 131;
const CONTAINING_FOLDER_WORKSPACE: u16 = 132;
const SET_PASSWORD: u16 = 133;
const REMOVE_PASSWORD: u16 = 134;
const UNLOCK_DOCUMENT: u16 = 135;
const RECENT_OPEN_ALL: u16 = 42040;
const RECENT_CLEAR: u16 = 42041;
const RECENT_PATH_START: u16 = 9000;
const RECENT_LIMIT_START: u16 = 9040;
const RECENT_LIMIT_CUSTOM: u16 = 9047;
const RECENT_LIMITS: [usize; 7] = [0, 5, recent::DEFAULT_LIMIT, 15, 20, 25, recent::MAX_LIMIT];
const RECOVERY_REMEMBER: u16 = 9080;
const RECOVERY_SNAPSHOT: u16 = 9081;
const RECOVERY_INTERVAL: u16 = 9082;
const BACKUP_NONE: u16 = 9083;
const BACKUP_SIMPLE: u16 = 9084;
const BACKUP_VERBOSE: u16 = 9085;
const BACKUP_DIRECTORY: u16 = 9086;
const BACKUP_ADJACENT: u16 = 9087;
const UI_LANGUAGE: u16 = 9088;
const UNDO: u16 = 200;
const REDO: u16 = 201;
const CUT: u16 = 202;
const COPY: u16 = 203;
const PASTE: u16 = 204;
const SELECT_ALL: u16 = 205;
const TOGGLE_READ_ONLY: u16 = 206;
const TOGGLE_FILE_READ_ONLY: u16 = 207;
const ALL_READ_ONLY: u16 = 208;
const ALL_WRITABLE: u16 = 209;
const EOL_CRLF: u16 = 400;
const EOL_LF: u16 = 401;
const EOL_CR: u16 = 402;
const TOGGLE_WRAP: u16 = 403;
const TOGGLE_WHITESPACE: u16 = 404;
const MOVE_TO_OTHER_VIEW: u16 = 405;
const FOCUS_OTHER_VIEW: u16 = 406;
const CLONE_TO_OTHER_VIEW: u16 = 407;
const MOVE_TO_NEW_INSTANCE: u16 = 10003;
const OPEN_IN_NEW_INSTANCE: u16 = 10004;
const TOGGLE_FUNCTION_LIST: u16 = 408;
const TOGGLE_TAB_BARS: u16 = 409;
const TOGGLE_ALWAYS_ON_TOP: u16 = 410;
const TOGGLE_WORKSPACE: u16 = 411;
const REFRESH_WORKSPACE: u16 = 412;
const REMOVE_WORKSPACE_ROOT: u16 = 413;
const REVEAL_WORKSPACE_FILE: u16 = 414;
const TOGGLE_MONITORING: u16 = 415;
const TOGGLE_STATUS_BAR: u16 = 416;
const TOGGLE_TOOLBAR: u16 = 417;
const TOGGLE_MENU_BAR: u16 = 418;
const TOOLBAR_ICONS_FIRST: u16 = 9177;
const TOOLBAR_ICONS_LAST: u16 = TOOLBAR_ICONS_FIRST + ToolbarIcons::CHOICES.len() as u16 - 1;
const FOCUS_OPEN_EDITORS: u16 = 420;
const COPY_TAB_PATH: u16 = 421;
const COPY_TAB_NAME: u16 = 422;
const COPY_TAB_DIRECTORY: u16 = 423;
const QUICK_SWITCH: u16 = 44174;
const OPEN_SELECTED_FILE: u16 = 42073;
const REVEAL_SELECTED_PATH: u16 = 42074;
const COPY_OPEN_NAMES: u16 = 42087;
const COPY_OPEN_PATHS: u16 = 42088;
const ZOOM_IN: u16 = 44023;
const ZOOM_OUT: u16 = 44024;
const SYNC_ZOOM: u16 = 44027;
const RESTORE_ZOOM: u16 = 44033;
const SCI_GETZOOM: u32 = 2374;
const SCI_SETZOOM: u32 = 2373;
const CONVERT_ENCODING: u16 = 500;
const REOPEN_ENCODING: u16 = 520;
const REOPEN_CODE_PAGE: u16 = 45020;
const CONVERT_CODE_PAGE: u16 = 45100;
const AUTO_LANGUAGE: u16 = 600;
const LANGUAGE_MENU_POSITION: u32 = 5;
const FIRST_LANGUAGE: u16 = 601;
const LOAD_THEME: u16 = 999;
const EXPORT_SHORTCUTS: u16 = 906;
const FIRST_THEME: u16 = 1000;
const IMPORT_USER_LANGUAGE: u16 = 800;
const MANAGE_USER_LANGUAGES: u16 = 46250;
const FIRST_USER_LANGUAGE: u16 = 1100;
const MAX_USER_LANGUAGES: usize = 256;
const MAX_USER_LANGUAGE_BYTES: usize = 4 * 1024 * 1024;
const NPPM_SETBUFFERLANGTYPE: u32 = NPPM_GETBUFFERLANGTYPE + 1;
const NPPM_GETBOOKMARKID: u32 = WM_USER + 1_111;
const SCN_MARGINCLICK: u32 = 2010;
const COMPLETE_API: u16 = 50000;
const COMPLETE_DOCUMENT: u16 = 50001;
const SHOW_CALL_TIP: u16 = 50002;
const COMPLETE_PATH: u16 = 50006;
const PREVIOUS_CALL_TIP: u16 = 50010;
const NEXT_CALL_TIP: u16 = 50011;
const NPPMSG: u32 = WM_USER + 1_000;
const NPPM_GETCURRENTLANGTYPE: u32 = NPPMSG + 5;
const NPPM_SETCURRENTLANGTYPE: u32 = NPPMSG + 6;
const NPPM_ACTIVATEDOC: u32 = NPPMSG + 28;
const NPPM_RELOADFILE: u32 = NPPMSG + 36;
const NPPM_SWITCHTOFILE: u32 = NPPMSG + 37;
const NPPM_SAVECURRENTFILE: u32 = NPPMSG + 38;
const NPPM_SAVEALLFILES: u32 = NPPMSG + 39;
const NPPM_SETMENUITEMCHECK: u32 = NPPMSG + 40;
const NPPM_SETSTATUSBAR: u32 = NPPMSG + 24;
const NPPM_ENCODESCI: u32 = NPPMSG + 26;
const NPPM_DECODESCI: u32 = NPPMSG + 27;
const NPPM_GETENABLETHEMETEXTUREFUNC_DEPRECATED: u32 = NPPMSG + 45;
const NPPM_TRIGGERTABBARCONTEXTMENU: u32 = NPPMSG + 49;
const NPPM_REMOVESHORTCUTBYCMDID: u32 = NPPMSG + 96;
const NPPM_GETTOOLBARICONSETCHOICE: u32 = NPPMSG + 118;
const NPPM_RELOADBUFFERID: u32 = NPPMSG + 61;
const NPPM_SAVECURRENTFILEAS: u32 = NPPMSG + 78;
const NPPM_GETLANGUAGENAME: u32 = NPPMSG + 83;
const NPPM_GETLANGUAGEDESC: u32 = NPPMSG + 84;
const NPPM_SAVEFILE: u32 = NPPMSG + 94;
const NPPM_DISABLEAUTOUPDATE: u32 = NPPMSG + 95;
const NPPM_SETBUFFERENCODING: u32 = NPPM_GETBUFFERENCODING + 1;
const NPPM_SETBUFFERFORMAT: u32 = NPPM_GETBUFFERFORMAT + 1;
const ENCODINGS: [Encoding; 8] = [
    Encoding::Utf8,
    Encoding::Utf8Bom,
    Encoding::Utf16Le,
    Encoding::Utf16Be,
    Encoding::Utf16LeNoBom,
    Encoding::Utf16BeNoBom,
    Encoding::Windows1252,
    Encoding::Windows949,
];

struct ComparisonView {
    pair: [usize; 2],
    temporary: Vec<(usize, Pane)>,
    selected: [Option<usize>; 2],
    active: (usize, Pane),
}

struct App {
    window: HWND,
    ui_locale: &'static Locale,
    native_language_filename: Option<String>,
    metrics: Metrics,
    panes: [PaneControls; 2],
    pane_order: [Vec<usize>; 2],
    switcher: Switcher,
    shortcut_mapper: Option<ShortcutMapper>,
    startup_relay_ready: bool,
    close_after_startup_relay: bool,
    restart_for_plugins: bool,
    worker: Editor,
    toolbar: Toolbar,
    toolbar_band: ToolbarBand,
    header: workbench::Header,
    hide_toolbar: bool,
    status: StatusBar,
    tabs: Vec<Tab>,
    closed_tabs: Vec<PathBuf>,
    recent: Option<RecentFiles>,
    recent_menu: HMENU,
    recent_menu_layout: crate::preferences_recent_menu::RecentMenu,
    run_commands: RunCommands,
    run_menu: HMENU,
    window_menu: HMENU,
    active: usize,
    active_pane: Pane,
    hide_tab_bars: bool,
    hide_status_bar: bool,
    window_view: WindowView,
    app_theme: AppTheme,
    tray: Tray,
    sync_zoom: bool,
    scroll_sync: ScrollSync,
    character_display: CharacterDisplay,
    editor_settings: Settings,
    default_user_language: Option<String>,
    url_schemes: String,
    edge_guides: edge_guides::Settings,
    file_dialog_settings: crate::file_dialog_settings::Settings,
    external_changes: external_reload::Watcher,
    read_only_on_open: bool,
    forbid_saving: bool,
    title_suffix: String,
    split_ratio: u16,
    split_direction: split_layout::Direction,
    split_layout: Cell<Option<split_layout::Layout>>,
    splitter_drag: Option<SplitDrag>,
    side_panel_widths: crate::panel_widths::Widths,
    builtin_panels: Option<crate::builtin_panels::BuiltinPanels>,
    builtin_legacy: Cell<[bool; 10]>,
    builtin_restore_pending: Cell<bool>,
    side_panel_bounds: Cell<RECT>,
    side_panel_splitters: Cell<[Option<RECT>; 3]>,
    side_panel_drag: Option<crate::panel_widths::Drag>,
    theme: Option<Theme>,
    theme_source: ThemeSource,
    user_languages: Vec<UserLanguage>,
    user_language_sources: Vec<String>,
    user_language_catalog: Option<Catalog>,
    catalog_overrides_session: bool,
    user_language_menu: HMENU,
    language_menu_compact: bool,
    next_tab_id: usize,
    startup_document_id: Option<usize>,
    session: Option<Session>,
    session_disabled: bool,
    recovery_settings: recovery_settings::Settings,
    session_changed: bool,
    /// The locked tab whose password was asked for when it was last shown.
    unlock_prompted: Option<usize>,
    /// Whether the automatic update check of this run has started.
    update_check_started: bool,
    /// A newer release found by the automatic check, offered when NoteX closes.
    pending_update: Option<updater::Release>,
    /// Setup waits for this process to end to install an update.
    update_waiting: bool,
    session_error: bool,
    session_restore_failed: bool,
    search: Search,
    incremental_search: IncrementalSearch,
    find_char: FindChar,
    find_files: FindInFiles,
    completion: Completion,
    column_editor: ColumnEditor,
    function_list: FunctionList,
    markdown_preview: MarkdownPreview,
    /// Tab, caret, anchor and split state seen last while the source was hidden.
    preview_source: Cell<Option<(usize, [isize; 2], bool)>>,
    compare: Compare,
    comparison_view: Option<ComparisonView>,
    show_function_list: bool,
    workspace: Workspace,
    show_workspace: bool,
    document_list: DocumentList,
    show_document_list: bool,
    document_map: DocumentMap,
    show_document_map: bool,
    clipboard_history: ClipboardHistory,
    show_clipboard_history: bool,
    character_panel: CharacterPanel,
    show_character_panel: bool,
    projects: ProjectPanels,
    hash_tools: HashTools,
    printing: Printing,
    plugins: Rc<Plugins>,
    plugin_host: PluginHost,
    plugin_menu: HMENU,
    plugin_events: RefCell<Vec<PluginEvent>>,
    closing: bool,
    shutdown_pending: bool,
}

#[derive(Clone, Copy)]
struct SplitDrag {
    offset: i32,
    origin: i32,
    ratio: u16,
}

struct PaneControls {
    editor: Editor,
    scrollbars: crate::editor_scrollbars::Bars,
    tabs: HWND,
    selected: Option<usize>, // Stable tab ID.
}

impl PaneControls {
    fn new(window: HWND, instance: HINSTANCE) -> io::Result<Self> {
        let editor = Editor::create(window, instance)?;
        unsafe {
            SendMessageW(editor.hwnd(), 2280, 0, 0); // SCI_SETVSCROLLBAR
            SendMessageW(editor.hwnd(), 2130, 0, 0); // SCI_SETHSCROLLBAR
        }
        let scrollbars = crate::editor_scrollbars::Bars::new(window, instance, editor.hwnd())?;
        navigation::configure_editor(editor.hwnd(), true);
        search::configure_mark_editor(editor.hwnd(), None);
        search::configure_multi_select(editor.hwnd());
        let tabs = tab_drag::create(window, instance)?;
        Ok(Self {
            editor,
            scrollbars,
            tabs,
            selected: None,
        })
    }
}

struct Tab {
    id: usize,
    document: DocumentRef,
    path: Option<PathBuf>,
    untitled_name: Option<String>,
    untitled_caption: Option<String>,
    untitled_number: u32,
    untitled_prefix: &'static str,
    tab_color: Option<u8>,
    encoding: Encoding,
    encoding_provenance: session::EncodingProvenance,
    raw_mode: Option<PluginEncoding>,
    plugin_mode: Option<PluginEncoding>,
    views: [Option<ViewState>; 2],
    folded_lines: [Vec<usize>; 2],
    pending_save: bool,
    modified: bool,
    stamp: Option<FileStamp>,
    large_file: bool,
    language: Option<String>,
    language_hint: Option<&'static str>,
    user_language: Option<String>,
    pinned: bool,
    read_only: bool,
    rtl: bool,
    /// This document's Markdown preview is open. Every document has its own.
    preview: bool,
    /// The preview takes the whole document area.
    preview_full: bool,
    /// The preview changes the document instead of only showing it. Not saved.
    preview_edit: bool,
    monitoring: bool,
    observed_stamp: Option<Option<FileStamp>>,
    unavailable_bookmarks: Option<Vec<usize>>,
    /// The key of a password-protected document, which every save encrypts with.
    protection: Option<encrypted_file::Key>,
    /// A protected document restored from the session and not yet opened with its password.
    locked: Option<Locked>,
    /// The name of this protected document's encrypted recovery copy in the profile.
    recovery_name: Option<String>,
}

/// What a locked tab needs to open: its encrypted recovery copy, if it had unsaved changes.
#[derive(Clone)]
struct Locked {
    recovery: Option<String>,
    bookmarks: Vec<usize>,
}

struct TabContent {
    path: Option<PathBuf>,
    untitled_name: Option<String>,
    untitled_number: Option<u32>,
    tab_color: Option<u8>,
    eol_mode: Option<u8>,
    encoding: Encoding,
    encoding_provenance: session::EncodingProvenance,
    raw_recovery: Option<session::RawRecovery>,
    view: ViewState,
    folded_lines: Vec<usize>,
    pending_save: bool,
    stamp: Option<FileStamp>,
    language: Option<String>,
    user_language: Option<String>,
    pinned: bool,
    read_only: bool,
    rtl: bool,
    unavailable_bookmarks: Option<Vec<usize>>,
    protection: Option<encrypted_file::Key>,
    locked: Option<Locked>,
}

impl Tab {
    fn effective_read_only(&self) -> bool {
        self.unavailable_bookmarks.is_some()
            || self.locked.is_some()
            || self.read_only
            || self.monitoring
            || is_read_only_file(self.path.as_deref())
    }

    fn recent_close_path(&self) -> Option<&Path> {
        let path = self.path.as_deref()?;
        if self.unavailable_bookmarks.is_some() {
            return None;
        }
        match session_xml::local_absolute(path, None)
            .and_then(|local| session_xml::local_metadata(&local))
        {
            Ok(metadata) => metadata
                .is_some_and(|metadata| metadata.is_file())
                .then_some(path),
            // UNC, mapped and reparse targets use background observations
            // instead of synchronously resolving their targets at close.
            Err(error) if error.raw_os_error().is_none() => {
                (self.observed_stamp != Some(None)).then_some(path)
            }
            Err(_) => None,
        }
    }

    fn require_available(&self) -> io::Result<()> {
        if self.unavailable_bookmarks.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "Reopen the original file to continue",
            ));
        }
        if self.locked.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Enter the password of the document to open it first",
            ));
        }
        Ok(())
    }

    fn visible_in(&self, pane: Pane) -> bool {
        self.views[pane as usize].is_some()
    }

    fn first_pane(&self) -> Pane {
        if self.visible_in(Pane::Primary) {
            Pane::Primary
        } else {
            Pane::Secondary
        }
    }

    fn name(&self) -> String {
        self.path.as_deref().and_then(Path::file_name).map_or_else(
            || {
                self.untitled_name
                    .clone()
                    .unwrap_or_else(|| format!("{}{}", self.untitled_prefix, self.untitled_number))
            },
            |name| name.to_string_lossy().into_owned(),
        )
    }

    fn display_name(&self) -> String {
        self.untitled_caption.clone().unwrap_or_else(|| self.name())
    }

    fn label(&self) -> String {
        self.decorate_label(&self.display_name())
    }

    fn decorate_label(&self, name: &str) -> String {
        let marker = if self.modified { "*" } else { "" };
        let pinned = if self.pinned { "[Pinned] " } else { "" };
        format!("{marker}{pinned}{name}")
    }

    fn finder_saved_source(&self) -> Option<search::SavedSource> {
        if self.pending_save || self.raw_mode.is_some() || self.unavailable_bookmarks.is_some() {
            return None;
        }
        Some(search::SavedSource {
            stamp: self.stamp?,
            encoding: self.encoding,
        })
    }

    fn search_label(&self) -> String {
        self.path.as_deref().map_or_else(
            || self.display_name(),
            |path| path.to_string_lossy().into_owned(),
        )
    }

    fn clipboard_name(&self, full: bool) -> OsString {
        self.path.as_deref().map_or_else(
            || OsString::from(self.name()),
            |path| {
                if full {
                    path.as_os_str().to_os_string()
                } else {
                    path.file_name().unwrap_or(path.as_os_str()).to_os_string()
                }
            },
        )
    }
}

impl App {
    fn new(
        window: HWND,
        instance: HINSTANCE,
        session: Option<Session>,
        prelaunch: bool,
        locale: &'static localization::Locale,
        editor_settings: Settings,
    ) -> io::Result<Self> {
        let mut primary = PaneControls::new(window, instance)?;
        let secondary = PaneControls::new(window, instance)?;
        let worker = Editor::create(window, instance)?;
        let plugin_host = PluginHost::default();
        plugin_host.initialize_scintilla_notifications(
            [primary.editor.hwnd(), secondary.editor.hwnd()],
            worker.hwnd(),
        );
        let metrics = Metrics::for_window(window);
        let app_theme = AppTheme::new(editor_settings.appearance)?;
        let toolbar = Toolbar::create(
            window,
            instance,
            metrics.dpi(),
            editor_settings.toolbar_choice(app_theme.dark()),
        )?;
        use crate::toolbar_icons::Builtin;
        for (index, group) in [
            &[
                (NEW, Builtin::New, "New"),
                (OPEN, Builtin::Open, "Open"),
                (SAVE, Builtin::Save, "Save"),
                (SAVE_ALL, Builtin::SaveAll, "Save All"),
                (CLOSE_TAB, Builtin::Close, "Close"),
                (CLOSE_ALL, Builtin::CloseAll, "Close All"),
                (PRINT, Builtin::Print, "Print"),
            ][..],
            &[
                (CUT, Builtin::Cut, "Cut"),
                (COPY, Builtin::Copy, "Copy"),
                (PASTE, Builtin::Paste, "Paste"),
            ],
            &[(UNDO, Builtin::Undo, "Undo"), (REDO, Builtin::Redo, "Redo")],
            &[
                (FIND, Builtin::Find, "Find"),
                (REPLACE, Builtin::Replace, "Replace"),
            ],
            &[
                (ZOOM_IN, Builtin::ZoomIn, "Zoom In"),
                (ZOOM_OUT, Builtin::ZoomOut, "Zoom Out"),
            ],
            &[
                (
                    view_settings::SYNC_VERTICAL,
                    Builtin::SyncVertical,
                    "Synchronize Vertical Scrolling",
                ),
                (
                    view_settings::SYNC_HORIZONTAL,
                    Builtin::SyncHorizontal,
                    "Synchronize Horizontal Scrolling",
                ),
            ],
            &[
                (view_settings::WORD_WRAP, Builtin::Wrap, "Word Wrap"),
                (
                    view_settings::SHOW_ALL_CHARACTERS,
                    Builtin::AllCharacters,
                    "Show All Characters",
                ),
                (
                    view_settings::SHOW_INDENT_GUIDES,
                    Builtin::IndentGuide,
                    "Show Indentation Guides",
                ),
            ],
            &[
                (
                    MANAGE_USER_LANGUAGES,
                    Builtin::UserLanguage,
                    "User Defined Languages",
                ),
                (
                    document_map::DOCUMENT_MAP,
                    Builtin::DocumentMap,
                    "Document Map",
                ),
                (
                    document_list::DOCUMENT_LIST,
                    Builtin::DocumentList,
                    "Document List",
                ),
                (TOGGLE_FUNCTION_LIST, Builtin::FunctionList, "Function List"),
                (TOGGLE_WORKSPACE, Builtin::Workspace, "Folder as Workspace"),
            ],
            &[(
                TOGGLE_MONITORING,
                Builtin::Monitoring,
                "Monitor Current File",
            )],
            &[
                (
                    macros::START_RECORDING,
                    Builtin::StartRecord,
                    "Start Recording",
                ),
                (
                    macros::STOP_RECORDING,
                    Builtin::StopRecord,
                    "Stop Recording",
                ),
                (macros::PLAY, Builtin::PlayRecord, "Playback"),
                (
                    macros::PLAY_MULTIPLE,
                    Builtin::RunMultiple,
                    "Run a Macro Multiple Times",
                ),
                (
                    macros::SAVE_NAMED,
                    Builtin::SaveRecord,
                    "Save Current Macro",
                ),
            ],
        ]
        .into_iter()
        .enumerate()
        {
            if index != 0 {
                toolbar.separator()?;
            }
            for &(id, image, label) in group {
                toolbar.append(
                    id,
                    image as i32,
                    label,
                    id == view_settings::SHOW_ALL_CHARACTERS,
                )?;
            }
        }
        let toolbar_band = ToolbarBand::create(
            window,
            instance,
            toolbar.hwnd(),
            metrics.scale(toolbar.choice().button_size() + 3),
        )?;
        let header = workbench::Header::new(
            window,
            instance,
            [
                FIND,
                CLONE_TO_OTHER_VIEW,
                TOGGLE_TAB_BARS,
                TOGGLE_WORKSPACE,
                TOGGLE_FUNCTION_LIST,
            ],
            [NEW, OPEN],
        )?;
        let function_list = FunctionList::create(window, instance)?;
        let workspace = Workspace::create(window, instance)?;
        let document_list = DocumentList::create(window, instance)?;
        let document_map = DocumentMap::create(window, instance)?;
        let clipboard_history = ClipboardHistory::create(window, instance)?;
        let character_panel = CharacterPanel::create(window, instance)?;
        let mut incremental_search = IncrementalSearch::create(window, instance)?;
        let window_view = WindowView::new(window, instance)?;
        header.add_tooltip(window_view.restore_button(), tr_w(w!("Restore window")));
        let mut character_display = CharacterDisplay::default();
        character_display.initialize(
            [primary.editor.hwnd(), secondary.editor.hwnd()],
            editor_settings.word_wrap,
            editor_settings.character_marks,
        );
        for (editor, zoom) in [&primary.editor, &secondary.editor]
            .into_iter()
            .zip(editor_settings.zoom.offsets)
        {
            unsafe { SendMessageW(editor.hwnd(), SCI_SETZOOM, zoom as usize, 0) };
        }
        let file_dialog_settings =
            crate::file_dialog_settings::Settings::load().unwrap_or_else(|error| {
                show_error(window, "Could not load file dialog settings", &error);
                crate::file_dialog_settings::Settings::default()
            });
        incremental_search.apply_settings(editor_settings.incremental_search);
        let run_commands = RunCommands::load(crate::identity::profile_dir().as_deref())
            .unwrap_or_else(|error| {
                show_error(window, "Could not load saved Run commands", &error);
                RunCommands::default()
            });
        for editor in [&primary.editor, &secondary.editor] {
            auto_indent::configure(editor, editor_settings.indent_mode, 0)?;
            matching_pairs::configure(editor, editor_settings.pairs, 0)?;
        }
        unsafe {
            ShowWindow(worker.hwnd(), SW_HIDE);
            ShowWindow(secondary.editor.hwnd(), SW_HIDE);
            ShowWindow(secondary.tabs, SW_HIDE);
        };
        primary.selected = Some(1);
        let status = StatusBar::create(window, instance)?;
        let first = Tab {
            id: 1,
            document: primary.editor.retain_current_document(),
            path: None,
            untitled_name: None,
            untitled_caption: None,
            untitled_number: 1,
            untitled_prefix: locale.untitled_prefix,
            tab_color: None,
            encoding: editor_settings.new_document.encoding,
            encoding_provenance: Default::default(),
            raw_mode: None,
            plugin_mode: None,
            views: [Some(ViewState::default()), None],
            folded_lines: Default::default(),
            pending_save: false,
            modified: false,
            stamp: None,
            large_file: false,
            language: editor_settings.new_document.language(),
            language_hint: None,
            user_language: None,
            pinned: false,
            read_only: false,
            rtl: false,
            preview: false,
            preview_full: false,
            preview_edit: false,
            monitoring: false,
            observed_stamp: None,
            unavailable_bookmarks: None,
            protection: None,
            locked: None,
            recovery_name: None,
        };
        if let Err(error) = tab_item(
            primary.tabs,
            LVM_INSERTITEMW,
            0,
            &first,
            editor_settings.tab_label_limit,
        ) {
            primary.editor.release_document(first.document);
            return Err(error);
        }
        Ok(Self {
            window,
            ui_locale: locale,
            native_language_filename: None,
            metrics,
            panes: [primary, secondary],
            pane_order: [vec![0], Vec::new()],
            switcher: Switcher::default(),
            shortcut_mapper: None,
            startup_relay_ready: false,
            close_after_startup_relay: false,
            restart_for_plugins: false,
            worker,
            toolbar,
            toolbar_band,
            header,
            hide_toolbar: editor_settings.bars.hide_toolbar,
            status,
            tabs: vec![first],
            closed_tabs: Vec::new(),
            recent: crate::identity::profile_dir()
                .map(|path| RecentFiles::load(&path).unwrap_or_else(|_| RecentFiles::new(&path))),
            recent_menu: null_mut(),
            recent_menu_layout: crate::preferences_recent_menu::RecentMenu::default(),
            run_commands,
            run_menu: null_mut(),
            window_menu: null_mut(),
            active: 0,
            active_pane: Pane::Primary,
            hide_tab_bars: false,
            hide_status_bar: editor_settings.bars.hide_status,
            window_view,
            sync_zoom: editor_settings.zoom.synchronized,
            scroll_sync: ScrollSync::default(),
            character_display,
            editor_settings,
            default_user_language: Settings::default_udl().unwrap_or_default(),
            url_schemes: crate::url_scheme_settings::load(
                crate::identity::profile_dir().as_deref(),
            )
            .unwrap_or_else(|error| {
                eprintln!("Could not load link schemes: {error}");
                url_links::DEFAULT_SCHEMES.to_owned()
            }),
            edge_guides: edge_guides::Settings::load().unwrap_or_else(|error| {
                show_error(window, "Could not load column guide settings", &error);
                edge_guides::Settings::default()
            }),
            file_dialog_settings,
            external_changes: external_reload::Watcher::default(),
            app_theme,
            tray: Tray::new(window, prelaunch, editor_settings.tray_mode),
            read_only_on_open: false,
            forbid_saving: false,
            title_suffix: String::new(),
            split_ratio: session::default_split_ratio(),
            split_direction: split_layout::Direction::default(),
            split_layout: Cell::new(None),
            splitter_drag: None,
            side_panel_widths: crate::panel_widths::Widths::load(),
            builtin_panels: None,
            builtin_legacy: Cell::new([false; 10]),
            builtin_restore_pending: Cell::new(false),
            side_panel_bounds: Cell::new(RECT::default()),
            side_panel_splitters: Cell::new([None; 3]),
            side_panel_drag: None,
            theme: None,
            theme_source: ThemeSource::Default,
            user_languages: Vec::new(),
            user_language_sources: Vec::new(),
            user_language_catalog: None,
            catalog_overrides_session: false,
            user_language_menu: null_mut(),
            language_menu_compact: editor_settings.language_menu.compact,
            next_tab_id: 2,
            startup_document_id: None,
            session,
            session_disabled: false,
            recovery_settings: recovery_settings::Settings::default(),
            session_changed: false,
            unlock_prompted: None,
            update_check_started: false,
            pending_update: None,
            update_waiting: false,
            session_error: false,
            session_restore_failed: false,
            search: Search::default(),
            incremental_search,
            find_char: FindChar::default(),
            find_files: FindInFiles::default(),
            completion: Completion::default(),
            column_editor: ColumnEditor::default(),
            function_list,
            markdown_preview: MarkdownPreview::default(),
            preview_source: Cell::new(None),
            compare: Compare::default(),
            comparison_view: None,
            show_function_list: false,
            workspace,
            show_workspace: false,
            document_list,
            show_document_list: false,
            document_map,
            show_document_map: false,
            clipboard_history,
            show_clipboard_history: false,
            character_panel,
            show_character_panel: false,
            projects: ProjectPanels::default(),
            hash_tools: HashTools::default(),
            printing: Printing::default(),
            plugins: Rc::new(Plugins::default()),
            plugin_host,
            plugin_menu: null_mut(),
            plugin_events: RefCell::new(Vec::new()),
            closing: false,
            shutdown_pending: false,
        })
    }

    fn builtin_legacy_state(&self) -> [bool; 10] {
        [self.show_workspace, self.show_document_list, self.show_function_list,
         self.tabs.iter().any(|tab| tab.preview), self.show_document_map, self.show_clipboard_history,
         self.show_character_panel, self.projects.is_visible(0), self.projects.is_visible(1), self.projects.is_visible(2)]
    }

    fn initialize_builtin_panels(&mut self, restore: bool) -> io::Result<()> {
        let values = self.builtin_legacy_state();
        let initial: Vec<_> = BuiltinPanel::ALL.into_iter().map(|panel| (panel, values[panel.index()])).collect();
        let panels = crate::builtin_panels::BuiltinPanels::create(self.window, &initial, restore)
            .or_else(|error| {
                show_error(self.window, "Could not restore built-in panel groups", &error);
                crate::builtin_panels::BuiltinPanels::create_in(self.window, None, &initial, false)
            })?;
        self.builtin_restore_pending.set(panels.had_restored_visibility());
        self.builtin_legacy.set(values);
        // The font of the window was given out before these tabs existed.
        for tab in panels.tabs() { self.metrics.apply_font(tab); }
        self.builtin_panels = Some(panels);
        self.sync_builtin_panels()
    }

    fn reconcile_builtin_panels(&self) {
        let Some(panels) = &self.builtin_panels else { return; };
        panels.set_available(BuiltinPanel::Markdown, self.markdown_preview_visible());
        self.sync_preview_controls();
        // Documents released at exit must not save their panel as closed.
        if self.builtin_restore_pending.get() || self.tabs.is_empty() { return; }
        let current = self.builtin_legacy_state();
        let previous = self.builtin_legacy.replace(current);
        for panel in BuiltinPanel::ALL {
            if current[panel.index()] != previous[panel.index()]
                && let Err(error) = panels.set_open(panel, current[panel.index()])
            {
                show_error(self.window, "Could not save built-in panel state", &error);
                unsafe { PostMessageW(self.window, crate::builtin_panels::CHANGED, 0, 0); }
            }
        }
    }

    fn sync_builtin_panels(&mut self) -> io::Result<()> {
        let Some(panels) = &self.builtin_panels else { return Ok(()); };
        let mut next = BuiltinPanel::ALL.map(|panel| panels.is_open(panel));
        // The panel is open while any document has a preview. Closing it from its own tab
        // closes the preview of the document on screen only.
        if !next[3] && self.markdown_preview.enabled() {
            let tab = &mut self.tabs[self.active];
            (tab.preview, tab.preview_full, tab.preview_edit) = (false, false, false);
        }
        let previews = self.tabs.iter().any(|tab| tab.preview);
        if !self.builtin_restore_pending.get() && next[3] != previews
            && let Err(error) = panels.set_open(BuiltinPanel::Markdown, previews)
            && previews
        {
            // An open panel without a preview is not shown, so only this case matters.
            return Err(error);
        }
        next[3] = previews;
        let refresh_functions = next[2] && !self.show_function_list;
        self.clipboard_history.set_tracking(next[5])?;
        for index in 0..3 { self.projects.ensure_visibility(self.window, index, next[7 + index])?; }
        if next[3] && !self.markdown_preview.enabled() {
            self.markdown_preview.open(self.window)?;
            self.markdown_preview.appearance(workbench::Palette::new(&self.app_theme));
        } else if !next[3] && self.markdown_preview.enabled() {
            self.markdown_preview.close();
            markdown_preview::cancel_refresh(self.window);
            unsafe { KillTimer(self.window, markdown_preview::IMAGE_TIMER); }
        }
        self.show_workspace = next[0]; self.show_document_list = next[1]; self.show_function_list = next[2];
        self.show_document_map = next[4]; self.show_clipboard_history = next[5]; self.show_character_panel = next[6];
        self.builtin_legacy.set(self.builtin_legacy_state());
        for (id, value) in [(TOGGLE_WORKSPACE,next[0]), (document_list::DOCUMENT_LIST,next[1]),
            (TOGGLE_FUNCTION_LIST,next[2]), (document_map::DOCUMENT_MAP,next[4]),
            (clipboard_history::TOGGLE,next[5]), (character_panel::CHARACTER_PANEL,next[6])] {
            self.check_view_command(id, value);
        }
        for index in 0..3 { self.check_view_command(projects::FIRST_PANEL + index as u16, next[7 + index]); }
        self.sync_preview_controls();
        if refresh_functions { self.refresh_function_list()?; }
        // Panel groups are the durable source of visibility. The legacy setting
        // remains an in-memory compatibility value rather than a second commit.
        self.editor_settings.show_function_list = next[2];
        self.session_changed = true;
        self.apply_dark_controls();
        Ok(())
    }

    fn layout_builtin_contents(&self, groups: [Option<(BuiltinPanel, RECT)>; 3]) {
        let bounds = |panel| groups.iter().flatten().find(|(selected,_)| *selected == panel)
            .map_or((RECT::default(),false), |(_,rect)| (*rect,true));
        for (panel, hwnd) in [(BuiltinPanel::Workspace,self.workspace.hwnd()), (BuiltinPanel::Documents,self.document_list.hwnd())] {
            let (rect, visible) = bounds(panel);
            unsafe { show_child(hwnd, visible) };
            if visible { workbench::move_child(hwnd, rect.left,rect.top,rect.right-rect.left,rect.bottom-rect.top); }
        }
        let (rect,visible)=bounds(BuiltinPanel::Functions); self.function_list.layout(rect,self.metrics.dpi(),visible);
        let (rect,visible)=bounds(BuiltinPanel::DocumentMap); self.document_map.layout(rect,visible,self.metrics.dpi());
        let (rect,visible)=bounds(BuiltinPanel::Clipboard); unsafe { show_child(self.clipboard_history.hwnd(),visible) };
        if visible { self.clipboard_history.layout(rect,self.metrics.dpi()); }
        let (rect,visible)=bounds(BuiltinPanel::Characters); self.character_panel.layout(rect,visible,self.metrics.dpi());
        for (index,panel) in [BuiltinPanel::Project1,BuiltinPanel::Project2,BuiltinPanel::Project3].into_iter().enumerate() {
            let (rect,visible)=bounds(panel);self.projects.layout_panel(index,rect,self.metrics.dpi(),visible);
        }
        let (rect,visible)=bounds(BuiltinPanel::Markdown);
        let rect=self.header.layout_format(rect,self.metrics.dpi(),visible&&self.preview_editing());
        if self.markdown_preview.layout(rect,self.metrics.dpi(),visible,self.preview_full()) { self.schedule_markdown_preview(); }
    }

    fn layout(&self) {
        self.reconcile_builtin_panels();
        self.split_layout.set(None);
        self.side_panel_splitters.set([None; 3]);
        let mut rect = RECT::default();
        unsafe {
            if GetClientRect(self.window, &mut rect) != 0 {
                let client = rect;
                let mut children = workbench::ChildLayout::new(self.window);
                let distracted = self.window_view.distraction_free();
                let upper = self.header.layout(
                    &mut children,
                    rect,
                    self.metrics.dpi(),
                    !self.window_view.hides_toolbar(),
                    !self.window_view.menu_hidden(),
                    self.hide_tab_bars,
                );
                show_child(self.toolbar_band.hwnd(), false);
                let status_visible = !self.hide_status_bar && !self.window_view.post_it();
                let status_height = if status_visible {
                    self.metrics.scale(STATUS_HEIGHT)
                } else {
                    0
                };
                let main_rect = self.header.layout_rail(
                    &mut children,
                    RECT {
                        bottom: (upper.bottom - status_height).max(upper.top),
                        ..upper
                    },
                    self.metrics.dpi(),
                    !self.toolbar_hidden() && !distracted,
                );
                let mut rect = self.plugin_host.layout_docks(
                    main_rect,
                    !distracted,
                    self.metrics.dpi(),
                );
                // Docked tabs/captions must stay above the global status bar.
                // The legacy editor/result layout subtracts status_height
                // itself, so restore only its virtual reservation after docks.
                rect.bottom = rect.bottom.saturating_add(status_height).min(upper.bottom);
                let (rect, _) = self.incremental_search.layout(
                    rect,
                    status_height,
                    self.metrics.dpi(),
                    distracted,
                );
                let rect = self.search.layout_results(
                    rect,
                    status_height,
                    &self.metrics,
                    !distracted,
                    self.find_files.results_panel(),
                );
                let tabs_visible = !self.hide_tab_bars && !self.window_view.post_it();
                self.header.activity(
                    tabs_visible && !distracted,
                    self.show_workspace && !distracted,
                    self.show_function_list && !distracted,
                );
                let side_bounds = RECT {
                    bottom: (rect.bottom - status_height).max(rect.top),
                    ..rect
                };
                self.side_panel_bounds.set(side_bounds);
                let (workspace_rect, left_splitter) = self.reserve_workspace(rect, tabs_visible);
                let panels_count = usize::from(!distracted && self.builtin_panels.as_ref().is_some_and(|panels| panels.has_tabs(BuiltinRegion::Left)));
                let panel_right = left_splitter.map_or(workspace_rect.left, |bounds| bounds.left);
                let explorer_height = self.header.layout_explorer(
                    &mut children,
                    RECT {
                        right: panel_right,
                        bottom: side_bounds.bottom,
                        ..rect
                    },
                    self.metrics.dpi(),
                    !distracted && (tabs_visible || panels_count != 0),
                );
                let sidebar_top = rect.top + explorer_height;
                let total_height = (rect.bottom - sidebar_top - status_height).max(0);
                let comparing = self.comparison_view.is_some();
                let pane_count = Pane::ALL
                    .into_iter()
                    .filter(|&pane| {
                        self.controls(pane).selected.is_some()
                            && (!comparing || pane == Pane::Primary)
                    })
                    .count();
                let sidebar_height = if tabs_visible && !distracted {
                    if panels_count == 0 {
                        total_height
                    } else {
                        let group_height = Pane::ALL
                            .into_iter()
                            .filter(|&pane| {
                                self.controls(pane).selected.is_some()
                                    && (!comparing || pane == Pane::Primary)
                            })
                            .map(|pane| {
                                tab_drag::preferred_height(
                                    self.controls(pane).tabs,
                                    self.pane_order[pane as usize].len(),
                                    self.metrics.dpi(),
                                )
                            })
                            .max()
                            .unwrap_or(0);
                        (group_height * pane_count as i32).min(total_height * 3 / 5)
                    }
                } else {
                    0
                };
                let mut tab_titles = [None; 2];
                for pane in Pane::ALL {
                    let controls = self.controls(pane);
                    let show = sidebar_height > 0
                        && controls.selected.is_some()
                        && (!comparing || pane == Pane::Primary);
                    let (top, bottom, title) = match (pane_count, pane) {
                        (2, Pane::Primary) => (0, sidebar_height / 2, w!("Primary Editors")),
                        (2, _) => (sidebar_height / 2, sidebar_height, w!("Secondary Editors")),
                        _ => (0, sidebar_height, w!("Open Editors")),
                    };
                    let title = tr_w(title);
                    children.position(
                        controls.tabs,
                        rect.left,
                        sidebar_top + top,
                        panel_right - rect.left,
                        bottom - top,
                        show,
                        false,
                    );
                    tab_titles[pane as usize] = show.then_some(title);
                }
                let left_group = self.builtin_panels.as_ref().and_then(|panels| panels.layout_group(BuiltinRegion::Left,
                    RECT { left:rect.left, top:sidebar_top+sidebar_height, right:panel_right, bottom:side_bounds.bottom }, self.metrics.dpi(), !distracted));
                let rect = workspace_rect;
                let (document_area, right_splitter) = self.reserve_right_panels(rect);
                let comparison_title = self.comparison_view.as_ref().map(|view| {
                    let names = view.pair.map(|id| {
                        self.tabs
                            .iter()
                            .find(|tab| tab.id == id)
                            .map_or_else(String::new, Tab::display_name)
                    });
                    format!("DIFF  {} ↔ {}", names[0], names[1])
                });
                let document_area = self.header.layout_comparison(
                    &mut children,
                    document_area,
                    self.metrics.dpi(),
                    comparison_title.as_deref(),
                );
                let markdown_visible = self.builtin_panels.as_ref().is_some_and(|panels| panels.has_tabs(BuiltinRegion::Preview));
                let full_preview = self.preview_full();
                let (editor_rect, markdown_splitter) = self.reserve_side_panel(
                    document_area,
                    crate::panel_widths::Edge::Markdown,
                    markdown_visible && !full_preview,
                    450,
                    right_splitter.is_some(),
                );
                self.check_view_command(markdown_preview::FULL_COMMAND, full_preview);
                let panel_left = right_splitter.map_or(rect.right, |bounds| bounds.right);
                let bottom = (rect.bottom-status_height).max(rect.top);
                let right_group = self.builtin_panels.as_ref().and_then(|panels| panels.layout_group(BuiltinRegion::Right,
                    RECT {left:panel_left,top:rect.top,right:rect.right,bottom},self.metrics.dpi(),!distracted));
                let map_visible = !distracted && self.builtin_panels.as_ref().is_some_and(|panels| panels.visible(BuiltinPanel::DocumentMap));
                let rect = editor_rect;
                let area = RECT {
                    bottom: (rect.bottom - status_height).max(rect.top),
                    ..rect
                };
                let split = (!distracted && !full_preview && self.panes.iter().all(|pane| pane.selected.is_some()))
                    .then(|| {
                        self.split_direction.layout(
                            area,
                            self.metrics.scale(SPLITTER_WIDTH),
                            self.splitter_drag
                                .map_or(self.split_ratio, |drag| drag.ratio),
                        )
                    });
                self.split_layout.set(split);
                let mut markdown_top = area.top;
                let mut editor_visible = [false; 2];
                for pane in Pane::ALL {
                    let controls = self.controls(pane);
                    let visible =
                        controls.selected.is_some() && (!(distracted || full_preview) || pane == self.active_pane);
                    // The path of the document stays above a preview that hides its source.
                    let source_visible = visible && !full_preview;
                    editor_visible[pane as usize] = source_visible;
                    let pane_rect = split.map_or(area, |split| split.panes[pane as usize]);
                    let file_actions =
                        visible && pane_rect.right == area.right && pane_rect.top == area.top;
                    // Keep the file action row above both the source and its preview.
                    let header_rect = RECT {
                        right: if file_actions {
                            document_area.right
                        } else {
                            pane_rect.right
                        },
                        ..pane_rect
                    };
                    let content_rect = self.header.layout_file(
                        &mut children,
                        pane as usize,
                        header_rect,
                        self.metrics.dpi(),
                        visible && !self.window_view.hides_toolbar(),
                        file_actions,
                    );
                    if file_actions {
                        markdown_top = content_rect.top;
                    }
                    let pane_rect = RECT {
                        right: pane_rect.right,
                        ..content_rect
                    };
                    let pane_rect = controls.scrollbars.layout(
                        &mut children,
                        pane_rect,
                        self.metrics.dpi(),
                        source_visible,
                    );
                    let inset = if self.hide_tab_bars { 0 } else {
                        self.metrics.scale(i32::from(preferences::extra::with_current(|s| s.border_width)))
                    };
                    let inset_x = inset.min((pane_rect.right-pane_rect.left).max(0)/2);
                    let inset_y = inset.min((pane_rect.bottom-pane_rect.top).max(0)/2);
                    let pane_rect = RECT { left: pane_rect.left+inset_x, top: pane_rect.top+inset_y,
                        right: pane_rect.right-inset_x, bottom: pane_rect.bottom-inset_y };
                    let prefix = compare::leading_padding(controls.editor.hwnd()) as isize;
                    let line_height = SendMessageW(controls.editor.hwnd(), 2279, 0, 0).max(1);
                    compare::set_viewport(
                        controls.editor.hwnd(),
                        ((pane_rect.bottom - pane_rect.top).max(0) as isize / line_height).max(1)
                            as usize,
                    );
                    let padding = prefix
                        .saturating_mul(line_height)
                        .min((pane_rect.bottom - pane_rect.top - 1).max(0) as isize)
                        as i32;
                    children.position(
                        controls.editor.hwnd(),
                        pane_rect.left,
                        pane_rect.top + padding,
                        pane_rect.right - pane_rect.left,
                        pane_rect.bottom - pane_rect.top - padding,
                        source_visible,
                        false,
                    );
                }
                self.side_panel_splitters.set([
                    left_splitter,
                    right_splitter,
                    markdown_splitter.map(|gap| RECT {
                        top: markdown_top,
                        ..gap
                    }),
                ]);
                let preview_left = if full_preview { document_area.left } else {
                    markdown_splitter.map_or(document_area.right,|gap|gap.right) };
                let preview_group = self.builtin_panels.as_ref().and_then(|panels| panels.layout_group(BuiltinRegion::Preview,
                    RECT { left:preview_left, top:markdown_top, right:document_area.right,bottom },self.metrics.dpi(),!distracted));
                self.header.layout_preview_expand(&mut children,
                    RECT { left:preview_left, top:markdown_top, right:document_area.right,bottom },
                    markdown_splitter, self.metrics.dpi(), !distracted && self.preview_expandable());
                self.layout_builtin_contents([left_group,right_group,preview_group]);
                let status_top = (client.bottom - status_height).max(client.top);
                children.position(
                    self.status.hwnd(),
                    client.left,
                    status_top,
                    client.right - client.left,
                    client.bottom - status_top,
                    status_visible,
                    false,
                );
                children.apply();
                for pane in Pane::ALL {
                    let controls = self.controls(pane);
                    if let Some(title) = tab_titles[pane as usize] {
                        tab_drag::fit_column(controls.tabs, title);
                    }
                    if !editor_visible[pane as usize] {
                        continue;
                    }
                    controls.scrollbars.update();
                    self.editor_settings.view_options.text_padding.apply(
                        controls.editor.hwnd(),
                        distracted.then(|| {
                            let mut client = RECT::default();
                            GetClientRect(controls.editor.hwnd(), &mut client);
                            client.right - client.left
                        }),
                    );
                }
                self.status.size_parts(client.right - client.left);
                self.window_view.layout(client, self.metrics.dpi());
                if map_visible {
                    self.document_map.sync(self.active_editor().hwnd());
                }
                InvalidateRect(self.window, null(), 1);
                self.schedule_urls();
            }
        }
    }

    fn reserve_workspace(&self, rect: RECT, tabs_visible: bool) -> (RECT, Option<RECT>) {
        let visible = tabs_visible || self.builtin_panels.as_ref().is_some_and(|panels| panels.has_tabs(BuiltinRegion::Left));
        self.reserve_side_panel(
            rect,
            crate::panel_widths::Edge::Left,
            visible,
            DOCUMENT_SIDEBAR_WIDTH,
            false,
        )
    }

    fn toolbar_hidden(&self) -> bool {
        self.hide_toolbar || self.window_view.hides_toolbar()
    }

    fn reserve_right_panels(&self, rect: RECT) -> (RECT, Option<RECT>) {
        let selected = self.builtin_panels.as_ref().and_then(|panels| panels.selected(BuiltinRegion::Right));
        let visible = selected.is_some();
        let preferred = if selected == Some(BuiltinPanel::Characters) {
            450
        } else if selected != Some(BuiltinPanel::DocumentMap) {
            300
        } else {
            180
        };
        self.reserve_side_panel(
            rect,
            crate::panel_widths::Edge::Right,
            visible,
            preferred,
            false,
        )
    }

    fn reserve_side_panel(
        &self,
        mut rect: RECT,
        edge: crate::panel_widths::Edge,
        visible: bool,
        preferred: i32,
        half_width: bool,
    ) -> (RECT, Option<RECT>) {
        use crate::panel_widths::Edge;
        if !visible || self.window_view.distraction_free() {
            return (rect, None);
        }
        let available = (rect.right - rect.left).max(0);
        let gap = match edge {
            Edge::Markdown => workbench::PREVIEW_DIVIDER_WIDTH,
            _ => SPLITTER_WIDTH,
        };
        let gap = self.metrics.scale(gap).min(available / 8);
        let requested = self
            .side_panel_drag
            .filter(|drag| drag.edge == edge)
            .and_then(|drag| drag.width)
            .or(self.side_panel_widths.get(edge));
        let limit = match requested {
            Some(_) => edge.limit(available, self.metrics.dpi()),
            None if half_width => available / 2,
            None => available / 3,
        };
        let width = limit.min(self.metrics.scale(requested.unwrap_or(preferred)));
        let [left, right] = match edge {
            Edge::Left => {
                let left = rect.left + width;
                rect.left = left + gap;
                [left, rect.left]
            }
            Edge::Right | Edge::Markdown => {
                let right = rect.right - width;
                rect.right = right - gap;
                [rect.right, right]
            }
        };
        let bounds = self.side_panel_bounds.get();
        (
            rect,
            Some(RECT {
                left,
                right,
                ..bounds
            }),
        )
    }

    fn side_panel_at(&self, point: POINT) -> Option<crate::panel_widths::Edge> {
        use crate::panel_widths::Edge;
        Edge::ALL
            .into_iter()
            .zip(self.side_panel_splitters.get())
            .find_map(|(edge, bounds)| {
                bounds
                    .filter(|bounds| {
                        (bounds.left..bounds.right).contains(&point.x)
                            && (bounds.top..bounds.bottom).contains(&point.y)
                    })
                    .map(|_| edge)
            })
    }

    /// Starts moving the divider in `gap`, which the pointer took hold of at `origin`.
    fn drag_side_panel(&mut self, edge: crate::panel_widths::Edge, gap: RECT, origin: i32) {
        use crate::panel_widths::Edge;
        unsafe { SetCapture(self.window) };
        if unsafe { GetCapture() } != self.window {
            return;
        }
        let mut bounds = self.side_panel_bounds.get();
        if edge == Edge::Markdown
            && let Some(dock) = self.side_panel_splitters.get()[Edge::Right.index()]
        {
            bounds.right = dock.left;
        }
        let expanded = edge == Edge::Markdown && self.preview_full();
        self.side_panel_drag = Some(crate::panel_widths::Drag { edge, origin, bounds, gap, width: None, expanded });
    }

    /// The button on the preview's divider was pulled from `origin`. A preview that is
    /// alone has no divider, so the one that comes back starts under the pointer.
    fn drag_preview_button(&mut self, origin: i32) {
        use crate::panel_widths::Edge;
        let gap = self.side_panel_splitters.get()[Edge::Markdown.index()].or_else(|| {
            let width = self.metrics.scale(workbench::PREVIEW_DIVIDER_WIDTH);
            let left = origin - width / 2;
            self.preview_full().then(|| RECT { left, right: left + width, ..self.side_panel_bounds.get() })
        });
        if let Some(gap) = gap {
            self.drag_side_panel(Edge::Markdown, gap, origin);
        }
    }

    fn side_panel_target(&self, drag: crate::panel_widths::Drag, point: POINT) -> Option<i32> {
        if point.x == drag.origin {
            return None;
        }
        use crate::panel_widths::Edge;
        let left = drag.edge == Edge::Left;
        let anchor = if left { drag.gap.left } else { drag.gap.right };
        let pointer = POINT {
            x: anchor + point.x - drag.origin,
            ..point
        };
        let width = drag.edge.width(drag.bounds, pointer, self.metrics.dpi());
        let start = if left {
            drag.bounds.left
        } else {
            self.side_panel_splitters.get()[0].map_or(drag.bounds.left, |gap| gap.right)
        };
        let physical = self
            .metrics
            .scale(width)
            .min(drag.edge.limit((drag.bounds.right - start).max(0), self.metrics.dpi()));
        let target = if left {
            start + physical
        } else {
            drag.bounds.right - physical
        };
        (target != anchor).then_some(width)
    }

    fn split_target(&self, drag: SplitDrag, mut point: POINT) -> Option<u16> {
        let layout = self.split_layout.get()?;
        let axis = if self.split_direction.horizontal() {
            point.y
        } else {
            point.x
        };
        if axis == drag.origin {
            return Some(self.split_ratio);
        }
        if self.split_direction.horizontal() {
            point.y -= drag.offset;
        } else {
            point.x -= drag.offset;
        }
        Some(self.split_direction.drag_ratio(layout, point))
    }

    /// What releasing the preview's divider at `point` does. Other dividers only resize.
    fn preview_drop(&self, drag: crate::panel_widths::Drag, point: POINT) -> PreviewDrop {
        if drag.edge != crate::panel_widths::Edge::Markdown || !self.preview_expandable() {
            return PreviewDrop::Beside;
        }
        if point.x == drag.origin {
            // The document keeps its view until the drag ends.
            return if self.tab().preview_full { PreviewDrop::Expanded } else { PreviewDrop::Beside };
        }
        let left = self.side_panel_splitters.get()[0].map_or(drag.bounds.left, |gap| gap.right);
        crate::panel_widths::preview_drop(left, drag.bounds.right, point.x, self.metrics.dpi())
    }

    fn resize_divider(&mut self, point: POINT) -> bool {
        if let Some(mut drag) = self.side_panel_drag {
            let expanded = self.preview_drop(drag, point) == PreviewDrop::Expanded;
            // The width from before the source is hidden is the one to come back to.
            let width = if expanded { drag.width } else { self.side_panel_target(drag, point) };
            if drag.width != width || drag.expanded != expanded {
                drag.width = width;
                drag.expanded = expanded;
                self.side_panel_drag = Some(drag);
                self.layout();
                return true;
            }
        } else if let Some(mut drag) = self.splitter_drag
            && let Some(ratio) = self.split_target(drag, point)
            && drag.ratio != ratio
        {
            drag.ratio = ratio;
            self.splitter_drag = Some(drag);
            self.layout();
            return true;
        }
        false
    }

    fn finish_divider_drag(&mut self, point: POINT) -> io::Result<()> {
        self.resize_divider(point);
        let panel = self.side_panel_drag.take();
        let split = self.splitter_drag.take();
        if unsafe { GetCapture() } == self.window {
            unsafe { ReleaseCapture() };
        }
        match panel.map(|drag| self.preview_drop(drag, point)) {
            Some(PreviewDrop::Expanded) => {
                self.set_preview_full(true);
                return Ok(());
            }
            Some(PreviewDrop::Closed) => return self.toggle_markdown_preview(),
            _ => {}
        }
        let source_returns = panel.is_some_and(|drag| drag.edge == crate::panel_widths::Edge::Markdown)
            && std::mem::take(&mut self.tabs[self.active].preview_full);
        if let Some(drag) = panel
            && let Some(width) = drag.width
        {
            let mut widths = self.side_panel_widths;
            widths.set(drag.edge, width);
            if let Err(error) = widths.save(drag.edge) {
                self.layout();
                return Err(error);
            }
            self.side_panel_widths = widths;
        } else if let Some(drag) = split.filter(|drag| drag.ratio != self.split_ratio) {
            self.split_ratio = drag.ratio;
            self.session_changed = true;
        }
        if source_returns {
            self.set_preview_full(false);
        }
        Ok(())
    }

    fn cancel_divider_drag(&mut self) -> bool {
        let panel = self.side_panel_drag.take();
        let split = self.splitter_drag.take();
        if panel.is_some_and(|drag| drag.width.is_some() || drag.expanded != self.preview_full())
            || split.is_some_and(|drag| drag.ratio != self.split_ratio)
        {
            self.layout();
            return true;
        }
        false
    }

    fn paint_dividers(&self, dc: HDC) {
        let palette = workbench::Palette::new(&self.app_theme);
        if let Some(split) = self.split_layout.get() {
            workbench::fill(dc, split.gap, palette.surface);
            workbench::fill(
                dc,
                divider::line(split.gap, self.split_direction.horizontal()),
                palette.border,
            );
        }
        for (index, gap) in self.side_panel_splitters.get().into_iter().enumerate() {
            if let Some(gap) = gap {
                workbench::fill(dc, gap, palette.surface);
                let (line, color) = if index == crate::panel_widths::Edge::Markdown.index() {
                    self.header.preview_divider_line(gap, palette, self.metrics.dpi())
                } else {
                    (side_panel_line(gap, index == 0), palette.border)
                };
                workbench::fill(dc, line, color);
            }
        }
    }

    /// Lights up the preview's divider while the pointer is on it or drags it.
    fn track_preview_divider(&self, point: Option<POINT>) {
        use crate::panel_widths::Edge;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
        let hot = match (self.side_panel_drag, self.splitter_drag) {
            (Some(drag), _) => drag.edge == Edge::Markdown,
            (None, Some(_)) => false,
            _ => point.is_some_and(|point| self.side_panel_at(point) == Some(Edge::Markdown)),
        };
        self.header.set_preview_divider_hot(hot);
        // A drag holds the mouse. Asking then would bring the answer at once, over and over.
        if hot && self.side_panel_drag.is_none() {
            let mut events = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.window,
                dwHoverTime: 0,
            };
            unsafe { TrackMouseEvent(&mut events) };
        }
    }

    fn hits_splitter(&self, point: POINT) -> bool {
        self.split_layout
            .get()
            .is_some_and(|layout| layout.hits(point))
    }

    fn show_splitter_menu(&mut self, mut point: POINT) -> io::Result<()> {
        if unsafe { ClientToScreen(self.window, &mut point) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let menu = Menu::new(crate::dark_mode::create_popup_menu())?;
        menu.append(MF_STRING, 2, w!("Rotate to Right"))?;
        menu.append(MF_STRING, 1, w!("Rotate to Left"))?;
        translate_menu(menu.0);
        let command = unsafe {
            TrackPopupMenu(
                menu.0,
                TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
                point.x,
                point.y,
                0,
                self.window,
                null(),
            )
        };
        if command != 0 {
            self.split_direction = self.split_direction.rotate(command == 2);
            self.session_changed = true;
            self.layout();
        }
        Ok(())
    }

    fn apply_window_font(&self, metrics: &Metrics) {
        for panel in [self.character_panel.hwnd(),self.clipboard_history.hwnd(),self.document_map.hwnd()]
            .into_iter().chain(self.projects.dialogs()) {
            metrics.apply_child_fonts(panel);
        }
        self.incremental_search.apply_font(metrics);
        if let Some(panels) = &self.builtin_panels { for tab in panels.tabs() { metrics.apply_font(tab); } }
        self.header.apply_font(metrics);
        for child in [
            self.panes[0].tabs,
            self.panes[1].tabs,
            self.status.hwnd(),
            self.toolbar.hwnd(),
            self.workspace.hwnd(),
            self.document_list.hwnd(),
            self.document_map.hwnd(),
            self.clipboard_history.hwnd(),
            self.character_panel.hwnd(),
            self.window_view.restore_button(),
        ] {
            metrics.apply_font(child);
        }
        for child in self.function_list.controls() {
            metrics.apply_font(child);
        }
    }

    fn change_dpi(&mut self, dpi: u32, bounds: Option<RECT>) {
        if self.metrics.dpi() != dpi && (48..=960).contains(&dpi) {
            let metrics = Metrics::new(dpi);
            self.apply_window_font(&metrics);
            self.toolbar.scale(dpi);
            self.workspace
                .appearance(workbench::Palette::new(&self.app_theme), dpi);
            self.metrics = metrics;
            self.configure_tab_input();
        }
        if let Some(bounds) = bounds {
            unsafe {
                SetWindowPos(
                    self.window,
                    null_mut(),
                    bounds.left,
                    bounds.top,
                    bounds.right - bounds.left,
                    bounds.bottom - bounds.top,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                )
            };
        }
        self.layout();
    }

    fn controls(&self, pane: Pane) -> &PaneControls {
        &self.panes[pane as usize]
    }

    fn active_editor(&self) -> &Editor {
        &self.controls(self.active_pane).editor
    }

    fn indices_in(&self, pane: Pane) -> impl Iterator<Item = usize> + '_ {
        self.pane_order[pane as usize].iter().copied()
    }

    fn local_index(&self, index: usize, pane: Pane) -> usize {
        self.indices_in(pane)
            .position(|item| item == index)
            .expect("tab is visible in the pane")
    }

    fn set_pane_order(&mut self, pane: Pane, order: Vec<usize>) -> io::Result<()> {
        let tab_bar = self.controls(pane).tabs;
        let write = |order: &[usize]| -> io::Result<()> {
            for (position, &index) in order.iter().enumerate() {
                tab_item(
                    tab_bar,
                    LVM_SETITEMW,
                    position,
                    &self.tabs[index],
                    self.editor_settings.tab_label_limit,
                )?;
            }
            Ok(())
        };
        if let Err(error) = write(&order) {
            let _ = write(&self.pane_order[pane as usize]);
            return Err(error);
        }
        self.pane_order[pane as usize] = order;
        if let Some(index) = self.selected_index(pane) {
            tab_drag::select(tab_bar, self.local_index(index, pane));
        }
        self.refresh_document_list();
        self.session_changed = true;
        Ok(())
    }

    fn reorder_tab(&mut self, pane: Pane, from: usize, to: usize) -> io::Result<()> {
        let mut order = self.pane_order[pane as usize].clone();
        if from == to || from >= order.len() || to >= order.len() {
            return Ok(());
        }
        let pinned = self.tabs[order[from]].pinned;
        if order[from.min(to)..=from.max(to)]
            .iter()
            .any(|&index| self.tabs[index].pinned != pinned)
        {
            return Ok(());
        }
        let tab = order.remove(from);
        order.insert(to, tab);
        self.set_pane_order(pane, order)?;
        self.plugin_events.borrow_mut().push(PluginEvent::source(
            NPPN_DOCORDERCHANGED,
            self.tabs[tab].id,
            to,
        ));
        Ok(())
    }

    fn toggle_tab_pin(&mut self, index: usize) -> io::Result<()> {
        let pinned = !self.tabs[index].pinned;
        let before = self.pane_order.clone();
        self.tabs[index].pinned = pinned;
        for pane in Pane::ALL {
            if !self.tabs[index].visible_in(pane) {
                continue;
            }
            let mut order = before[pane as usize].clone();
            order.remove(self.local_index(index, pane));
            let position = order
                .iter()
                .take_while(|&&candidate| self.tabs[candidate].pinned)
                .count();
            order.insert(position, index);
            if let Err(error) = self.set_pane_order(pane, order) {
                self.tabs[index].pinned = !pinned;
                for (pane, order) in Pane::ALL.into_iter().zip(before) {
                    let _ = self.set_pane_order(pane, order);
                }
                return Err(error);
            }
        }
        self.refresh(true);
        Ok(())
    }

    fn move_tab_in_group(&mut self, command: u16) -> io::Result<()> {
        let pane = self.active_pane;
        let from = self.local_index(self.active, pane);
        let order = &self.pane_order[pane as usize];
        let pinned = self.tab().pinned;
        let same_group = |&position: &usize| self.tabs[order[position]].pinned == pinned;
        let to = match command {
            TAB_TO_START => (0..from).rev().take_while(same_group).last(),
            TAB_TO_END => (from + 1..order.len()).take_while(same_group).last(),
            TAB_FORWARD => Some(from + 1),
            _ => from.checked_sub(1),
        };
        if let Some(to) = to {
            self.reorder_tab(pane, from, to)?;
        }
        Ok(())
    }

    fn document_switcher_entries(
        &self,
    ) -> (document_switcher::Target, Vec<document_switcher::Entry>) {
        let current = document_switcher::Target {
            pane: self.active_pane as usize,
            buffer_id: self.tab().id,
        };
        let mut entries = Vec::new();
        for pane in [self.active_pane, self.active_pane.other()] {
            entries.extend(self.indices_in(pane).map(|index| {
                let tab = &self.tabs[index];
                document_switcher::Entry {
                    target: document_switcher::Target {
                        pane: pane as usize,
                        buffer_id: tab.id,
                    },
                    label: tab
                        .path
                        .as_ref()
                        .map_or_else(|| tab.label().into(), |path| path.as_os_str().to_owned()),
                }
            }));
        }
        (current, entries)
    }

    fn open_document_switcher(&mut self, reverse: bool) -> io::Result<()> {
        let (current, entries) = self.document_switcher_entries();
        if !preferences::extra::with_current(|settings| settings.document_switcher) {
            if let Some(target) = self.switcher.immediate_target(current, entries, reverse) {
                self.activate_switcher_target(target);
            }
            return Ok(());
        }
        self.switcher.open(self.window, current, entries, reverse)
    }

    fn activate_switcher_target(&mut self, target: document_switcher::Target) {
        if let Some(pane) = Pane::ALL.get(target.pane).copied() {
            let index = self
                .indices_in(pane)
                .find(|&index| self.tabs[index].id == target.buffer_id);
            if let Some(index) = index {
                self.activate_in(index, pane);
            }
        }
    }

    fn window_manager_snapshot(&self, pane: Pane) -> window_manager::Snapshot {
        let rows = self
            .indices_in(pane)
            .map(|index| {
                let tab = &self.tabs[index];
                let (name, folder) = tab.path.as_deref().map_or_else(
                    || (OsString::from(tab.display_name()), OsString::new()),
                    |path| {
                        (
                            path.file_name().unwrap_or(path.as_os_str()).to_owned(),
                            path.parent()
                                .map_or_else(OsString::new, |folder| folder.as_os_str().to_owned()),
                        )
                    },
                );
                let language = if let Some(language) = self.user_language_at(index) {
                    language.name()
                } else if let Some(lexer) = self.external_lexer_at(index) {
                    lexer.description()
                } else {
                    self.effective_language(index)
                        .and_then(|id| Editor::supported_languages().find(|(key, _)| *key == id))
                        .map_or("Normal Text", |(_, name)| name)
                };
                self.worker.attach_document(tab.document);
                window_manager::Row {
                    id: tab.id,
                    name,
                    folder,
                    language: tr(language).into_owned(),
                    length: self.worker.len(),
                    modified_at: tab.stamp.map(FileStamp::last_write),
                    modified: tab.modified,
                    read_only: tab.effective_read_only(),
                }
            })
            .collect();
        window_manager::Snapshot {
            rows,
            active: self.panes[pane as usize].selected,
            pane_label: match pane {
                Pane::Primary => "Main View",
                Pane::Secondary => "Sub View",
            },
            can_sort_tabs: true,
        }
    }

    fn open_window_manager(&mut self) -> io::Result<()> {
        let pane = self.active_pane;
        let snapshot = self.window_manager_snapshot(pane);
        let chosen = window_manager::show(self.window, snapshot, |owner, action| {
            let active = self.tab().id;
            let result = self.window_manager_action(owner, pane, action);
            let restore = self
                .indices_in(pane)
                .find(|&index| self.tabs[index].id == active);
            if let Some(index) = restore {
                self.activate_in(index, pane);
            }
            if let Err(error) = result {
                show_error(owner, "Could not manage the selected documents", &error);
            }
            Ok(self.window_manager_snapshot(pane))
        })?;
        let activate = chosen.and_then(|id| {
            self.indices_in(pane)
                .find(|&index| self.tabs[index].id == id)
        });
        if let Some(index) = activate {
            self.activate_in(index, pane);
        }
        unsafe { SetFocus(self.active_editor().hwnd()) };
        Ok(())
    }

    fn window_manager_action(
        &mut self,
        owner: HWND,
        pane: Pane,
        action: window_manager::Action,
    ) -> io::Result<()> {
        let by_id: std::collections::HashMap<_, _> = self
            .indices_in(pane)
            .map(|index| (self.tabs[index].id, index))
            .collect();
        let resolve = |ids: Vec<usize>| -> Vec<usize> {
            ids.into_iter()
                .filter_map(|id| by_id.get(&id).copied())
                .collect()
        };
        match action {
            window_manager::Action::Save(ids) => {
                for index in resolve(ids) {
                    self.activate_in(index, pane);
                    if !self.save_in(owner, false)? {
                        break;
                    }
                }
            }
            window_manager::Action::Close(ids) => {
                let mut indices = resolve(ids);
                indices.sort_unstable();
                self.close_matching_in(owner, indices, Some(pane))?;
            }
            window_manager::Action::SortTabs(ids) => {
                let mut order = resolve(ids);
                let before = &self.pane_order[pane as usize];
                if order.len() == before.len() {
                    order.sort_by_key(|&index| !self.tabs[index].pinned);
                    let moved: Vec<_> = order
                        .iter()
                        .zip(before)
                        .enumerate()
                        .filter_map(|(position, (&index, &previous))| {
                            (index != previous).then_some(PluginEvent::source(
                                NPPN_DOCORDERCHANGED,
                                self.tabs[index].id,
                                position,
                            ))
                        })
                        .collect();
                    if !moved.is_empty() {
                        self.set_pane_order(pane, order)?;
                        self.plugin_events.borrow_mut().extend(moved);
                    }
                }
            }
        }
        Ok(())
    }

    fn sort_window_tabs(&mut self, command: u16) -> io::Result<()> {
        let pane = self.active_pane;
        let ids = window_manager::sort_tabs(command, self.window_manager_snapshot(pane));
        self.window_manager_action(self.window, pane, window_manager::Action::SortTabs(ids))
    }

    fn refresh_window_menu(&self) {
        let documents = self.indices_in(self.active_pane).map(|index| {
            let tab = &self.tabs[index];
            (
                tab.clipboard_name(false),
                tab.modified,
                index == self.active,
            )
        });
        let _ = window_manager::refresh_menu(self.window_menu, documents);
    }

    fn selected_index(&self, pane: Pane) -> Option<usize> {
        let id = self.controls(pane).selected?;
        self.indices_in(pane)
            .find(|&index| self.tabs[index].id == id)
    }

    fn save_view(&mut self, pane: Pane) {
        if let Some(index) = self.selected_index(pane)
            && self.tabs[index].unavailable_bookmarks.is_none()
        {
            let editor = &self.panes[pane as usize].editor;
            self.tabs[index].views[pane as usize] = Some(editor.view_state());
            self.tabs[index].folded_lines[pane as usize] = folding::capture(editor);
        }
    }

    fn tab(&self) -> &Tab {
        &self.tabs[self.active]
    }

    fn refresh_tab(&mut self, index: usize, pane: Pane, name_changed: bool) {
        let editor = &self.controls(pane).editor;
        editor.refresh_line_number_margin();
        let modified = editor.is_modified() || self.tabs[index].pending_save;
        let caption_changed = self.update_untitled_caption(index, Some(pane));
        if caption_changed || name_changed || self.tabs[index].modified != modified {
            self.update_tab_label(index, modified);
        }
    }

    fn update_untitled_caption(&mut self, index: usize, pane: Option<Pane>) -> bool {
        let tab = &self.tabs[index];
        if !self.editor_settings.new_document.use_first_line_as_name
            || tab.path.is_some()
            || tab.untitled_name.is_some()
        {
            return self.tabs[index].untitled_caption.take().is_some();
        }
        let editor = pane.map_or(&self.worker, |pane| &self.controls(pane).editor);
        let line = editor.first_line_text(editor_settings::TAB_CAPTION_SCAN_BYTES);
        let Some(caption) = editor_settings::untitled_caption(&line) else {
            return false;
        };
        if tab.untitled_caption.as_deref() == Some(caption.as_str()) {
            return false;
        }
        let folded = caption.to_lowercase();
        if self.tabs.iter().enumerate().any(|(other, tab)| {
            other != index
                && tab.path.is_none()
                && (tab.name().to_lowercase() == folded
                    || tab
                        .untitled_caption
                        .as_deref()
                        .is_some_and(|caption| caption.to_lowercase() == folded))
        }) {
            return false;
        }
        self.tabs[index].untitled_caption = Some(caption);
        true
    }

    fn reserve_untitled_name(&mut self, index: usize) {
        if self.tabs[index].path.is_some()
            || !self.editor_settings.new_document.use_first_line_as_name
        {
            return;
        }
        let reserved = self.tabs[index].name().to_lowercase();
        if let Some(other) = self.tabs.iter().position(|tab| {
            tab.untitled_caption
                .as_deref()
                .is_some_and(|caption| caption.to_lowercase() == reserved)
        }) {
            self.tabs[other].untitled_caption = None;
            self.update_tab_label(other, self.tabs[other].modified);
        }
    }

    fn update_tab_label(&mut self, index: usize, modified: bool) {
        self.tabs[index].modified = modified;
        self.update_tab_strip_label(index);
        if index == self.active {
            let tab = &self.tabs[index];
            let name = if preferences::extra::with_current(|settings| settings.short_title) {
                tab.display_name()
            } else {
                tab.path.as_ref().map_or_else(|| tab.display_name(), |path| path.to_string_lossy().into_owned())
            };
            let label = tab.decorate_label(&name);
            let title = wide(format!("{label} - {APP_NAME}{}", self.title_suffix));
            unsafe { SetWindowTextW(self.window, title.as_ptr()) };
        }
        self.refresh_document_list();
    }

    fn update_tab_strip_label(&self, index: usize) {
        let tab = &self.tabs[index];
        for view in Pane::ALL.into_iter().filter(|&pane| tab.visible_in(pane)) {
            let _ = tab_item(
                self.controls(view).tabs,
                LVM_SETITEMW,
                self.local_index(index, view),
                tab,
                self.editor_settings.tab_label_limit,
            );
        }
    }

    fn refresh(&mut self, name_changed: bool) {
        self.refresh_tab(self.active, self.active_pane, name_changed);
        if name_changed && (self.sync_preview_controls() || self.markdown_preview.enabled()) {
            self.layout();
            self.schedule_markdown_preview();
        }
        for pane in Pane::ALL {
            if let Some(index) = self.selected_index(pane) {
                let tab = &self.tabs[index];
                let name = tab.display_name();
                let directory = tab
                    .path
                    .as_deref()
                    .and_then(Path::parent)
                    .and_then(Path::file_name);
                let prefix = if tab.modified { "●  " } else { "" };
                let label = match directory {
                    Some(directory) => {
                        format!("{prefix}{}  /  {name}", directory.to_string_lossy())
                    }
                    None => format!("{prefix}{name}"),
                };
                let protected = tab.protection.is_some() || tab.locked.is_some();
                self.header.file(pane as usize, &label, protected);
            }
        }
        let editor = self.active_editor();
        if self.show_character_panel {
            self.character_panel
                .sync(editor.hwnd(), self.tab().encoding);
        }
        let (line, column) = editor.caret_line_column();
        let encoding = self.tab().encoding.label();
        let eol = match editor.eol_mode() {
            1 => "CR",
            2 => "LF",
            _ => "CRLF",
        };
        // Notes that follow the document size; a warning starts with `status_bar::WARNING`.
        let mut notes = String::new();
        let mut note = |text: &str, warning: bool| {
            notes.push(status_bar::NOTE);
            if warning {
                notes.push(status_bar::WARNING);
            }
            notes.push_str(&tr(text));
        };
        let typing = if editor.is_read_only() {
            tr("Read only")
        } else if unsafe { SendMessageW(editor.hwnd(), 2187, 0, 0) } != 0 {
            tr("OVR")
        } else {
            tr("INS")
        };
        if self.tab().unavailable_bookmarks.is_some() {
            note("File unavailable", true);
        } else {
            match self.tab().observed_stamp {
                Some(None) => note("File missing", true),
                Some(Some(_)) => note("File changed on disk", true),
                None => {}
            }
        }
        if self.tab().monitoring {
            note("Monitoring", false);
        }
        if self.session_restore_failed {
            note("Session recovery paused", true);
        } else if self.session_error {
            note("Recovery snapshot failed", true);
        }
        let plain_text = tr("Plain Text");
        let language = self.user_language_at(self.active).map_or_else(
            || {
                self.external_lexer_at(self.active).map_or_else(
                    || {
                        Editor::language_id_from_legacy(self.language_type(self.active))
                            .and_then(|id| {
                                Editor::supported_languages().find(|(key, _)| *key == id)
                            })
                            .map_or_else(|| plain_text.as_ref(), |(key, label)| if key == "normal" { plain_text.as_ref() } else { label })
                    },
                    ExternalLexer::description,
                )
            },
            UserLanguage::name,
        );
        let lines = unsafe { SendMessageW(editor.hwnd(), 2154, 0, 0) };
        let compare_status = self
            .compare
            .status(self.active_pane as usize, line.saturating_sub(1));
        let size = if compare_status.is_empty() {
            let count = |value: u64, one: &str, many: &str| {
                format!("{} {}", status_bar::grouped(value), if value == 1 { one } else { many })
            };
            format!(
                "{} · {}",
                count(lines.max(0) as u64, "line", "lines"),
                count(editor.len() as u64, "byte", "bytes")
            )
        } else {
            compare_status
        };
        let caret = match selected_text(editor.hwnd()) {
            Selected::None => format!("Ln {line}, Col {column}"),
            Selected::Characters(count) => {
                format!("Ln {line}, Col {column} ({} selected)", status_bar::grouped(count))
            }
            Selected::Bytes(count) => {
                format!("Ln {line}, Col {column} ({} bytes selected)", status_bar::grouped(count))
            }
        };
        self.status.update([
            language.to_owned(),
            format!("{}{notes}", tr(&size)),
            tr(&caret).into_owned(),
            eol.to_owned(),
            encoding.to_owned(),
            typing.into_owned(),
            tr(if self
                .character_display
                .enabled(view_settings::WORD_WRAP, editor.hwnd())
            {
                "Wrap"
            } else {
                "No Wrap"
            })
            .into_owned(),
        ]);
        self.refresh_toolbar();
    }

    fn refresh_toolbar(&self) {
        const SCI_CAN_REDO: u32 = 2016;
        const SCI_CAN_PASTE: u32 = 2173;
        const SCI_CAN_UNDO: u32 = 2174;
        const SCI_SELECTION_EMPTY: u32 = 2650;
        let editor = self.active_editor().hwnd();
        let query = |message| unsafe { SendMessageW(editor, message, 0, 0) } != 0;
        let can_copy =
            self.editor_settings.view_options.line_copy_cut || !query(SCI_SELECTION_EMPTY);
        let split = Pane::ALL
            .into_iter()
            .all(|pane| self.selected_index(pane).is_some());
        for (command, enabled) in [
            (SAVE, self.tab().modified),
            (SAVE_ALL, self.tabs.iter().any(|tab| tab.modified)),
            (CUT, can_copy),
            (COPY, can_copy),
            (PASTE, query(SCI_CAN_PASTE)),
            (UNDO, query(SCI_CAN_UNDO)),
            (REDO, query(SCI_CAN_REDO)),
            (view_settings::SYNC_VERTICAL, split),
            (view_settings::SYNC_HORIZONTAL, split),
            (TOGGLE_MONITORING, self.tab().path.is_some()),
        ]
        .into_iter()
        .chain(macros::toolbar_commands())
        {
            self.toolbar.enable(command, enabled);
        }
    }

    fn activate(&mut self, index: usize) {
        let Some(tab) = self.tabs.get(index) else {
            return;
        };
        let comparing_pane = self.comparison_view.as_ref().and_then(|_| {
            Pane::ALL
                .into_iter()
                .find(|&pane| self.selected_index(pane) == Some(index))
        });
        let pane = if let Some(pane) = comparing_pane {
            pane
        } else if tab.visible_in(self.active_pane) {
            self.active_pane
        } else {
            tab.first_pane()
        };
        self.activate_in(index, pane);
    }

    fn activate_in(&mut self, index: usize, pane: Pane) {
        if self.selected_index(pane) != Some(index) {
            self.display(index, pane);
        }
        if index == self.active && pane == self.active_pane {
            return;
        }
        self.active = index;
        self.active_pane = pane;
        if self.window_view.distraction_free() || self.selected_index(pane.other()).is_some() {
            self.layout();
        }
        self.announce_active();
        unsafe { SetFocus(self.active_editor().hwnd()) };
    }

    fn navigate_tab(&mut self, command: u16) {
        if self.comparison_view.is_some()
            && let Err(error) = self.close_comparison_view()
        {
            show_error(self.window, "Could not close the comparison", &error);
            return;
        }
        let pane = self.active_pane;
        let count = self.indices_in(pane).count();
        let current = self.local_index(self.active, pane);
        let position = match command {
            macros::TAB_FIRST..=macros::TAB_LAST => {
                usize::from(command - macros::TAB_FIRST).min(count - 1)
            }
            macros::TAB_NEXT => (current + 1) % count,
            macros::TAB_PREVIOUS => (current + count - 1) % count,
            _ => return,
        };
        let target = self.indices_in(pane).nth(position);
        if let Some(index) = target {
            self.activate_in(index, pane);
        }
    }

    fn display(&mut self, index: usize, pane: Pane) {
        if self.selected_index(pane) != Some(index) {
            self.clear_comparison();
            if self.incremental_search.is_open() {
                search::clear_incremental(self.controls(pane).editor.hwnd());
            }
            self.completion.cancel(&self.panes[pane as usize].editor);
            self.save_view(pane);
        }
        let tab = &self.tabs[index];
        self.panes[pane as usize].selected = Some(tab.id);
        let controls = self.controls(pane);
        if controls.editor.attach_document(tab.document) {
            self.character_display
                .apply_representations(controls.editor.hwnd());
        }
        crate::text_direction::apply(controls.editor.hwnd(), tab.rtl);
        if self.selected_index(pane.other()) == Some(index) {
            self.sync_shared_language(index, pane);
        } else {
            self.configure_language(index, pane);
        }
        folding::restore(&controls.editor, &tab.folded_lines[pane as usize]);
        controls
            .editor
            .restore_view(tab.views[pane as usize].expect("tab in pane"));
        tab_drag::select(controls.tabs, self.local_index(index, pane));
    }

    fn announce_active(&mut self) {
        if self.comparison_view.is_some() && self.tab().visible_in(Pane::Primary) {
            tab_drag::select(
                self.controls(Pane::Primary).tabs,
                self.local_index(self.active, Pane::Primary),
            );
        }
        navigation::update_go_to_editor(self.active_editor().hwnd());
        crate::selection_mark::sync_menu(self.window_view.menu(), self.active_editor().hwnd());
        self.file_dialog_settings
            .note_current_file(self.tabs[self.active].path.as_deref());
        self.update_tab_color_menu();
        self.redraw_tab_colors();
        self.switcher.remember(document_switcher::Target {
            pane: self.active_pane as usize,
            buffer_id: self.tab().id,
        });
        if self.incremental_search.is_open() {
            for editor in self.editor_handles() {
                search::clear_incremental(editor);
            }
            self.incremental_search.feedback("");
        }
        self.refresh(true);
        self.session_changed = true;
        if self.tab().locked.is_none() {
            self.unlock_prompted = None;
        } else if self.unlock_prompted != Some(self.tab().id) {
            unsafe { PostMessageW(self.window, WM_UNLOCK_ACTIVE, 0, 0) };
        }
        self.plugin_events
            .borrow_mut()
            .push(PluginEvent::window(NPPN_BUFFERACTIVATED, self.tab().id));
        self.schedule_function_list();
        self.search.schedule_preview();
        self.schedule_urls();
        if self.show_document_map {
            self.document_map.sync(self.active_editor().hwnd());
        }
    }

    fn schedule_function_list(&self) {
        if self.show_function_list {
            unsafe { SetTimer(self.window, FUNCTION_LIST_TIMER, 200, None) };
        }
    }

    fn can_preview_markdown(&self) -> bool {
        let path = self.tab().path.as_deref();
        path.is_none()
            || self.effective_language(self.active) == Some("markdown")
            || Editor::detect_language(path, None, None) == Some("markdown")
    }

    /// The active document, or none once the documents are released at exit.
    fn shown_tab(&self) -> Option<&Tab> {
        self.tabs.get(self.active)
    }

    /// Whether the preview of the active document is open.
    fn preview_open(&self) -> bool {
        self.shown_tab().is_some_and(|tab| tab.preview) && self.can_preview_markdown()
    }

    fn markdown_preview_visible(&self) -> bool {
        self.markdown_preview.enabled() && !self.window_view.distraction_free() && self.preview_open()
    }

    /// Shows the state of the active document's preview in the menu and the buttons, which
    /// are there for a `.md` file and for any other document whose preview is open. An HTML
    /// file has a button for the browser instead, unless a password keeps it from others.
    /// Returns whether the buttons appeared or disappeared.
    fn sync_preview_controls(&self) -> bool {
        let open = self.preview_open();
        self.check_view_command(markdown_preview::COMMAND, open);
        self.header.set_file_preview_open(open);
        let editing = self.preview_editing();
        self.check_view_command(markdown_preview::EDIT_COMMAND, editing);
        self.header.set_preview_editing(editing);
        let markdown_file = self.shown_tab().and_then(|tab| tab.path.as_deref()).and_then(Path::extension)
            .is_some_and(|extension| extension.eq_ignore_ascii_case("md"));
        let browser = !open && self.shown_tab().is_some_and(|tab| {
            tab.protection.is_none() && tab.locked.is_none() && tab.path.as_deref().is_some_and(file_ops::is_html)
        });
        self.header.set_protection(match self.shown_tab() {
            Some(tab) if tab.locked.is_some() => workbench::Protection::Locked,
            Some(tab) if tab.protection.is_some() => workbench::Protection::Password,
            _ => workbench::Protection::None,
        });
        self.header.set_file_preview_available(open || markdown_file) | self.header.set_browser_available(browser)
    }

    /// Shows the active document in the default browser, which reads the saved file.
    fn view_in_browser(&mut self) -> io::Result<()> {
        unsafe { SetFocus(self.active_editor().hwnd()) };
        self.tab().require_available()?;
        if self.tab().protection.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "A browser cannot read a file with a password.",
            ));
        }
        if self.tab().path.is_none() || self.active_editor().is_modified() || self.tab().pending_save {
            let prompt = wide(format!(
                "Save changes to {} first?\n\nThe browser shows the saved file.",
                self.tab().display_name()
            ));
            // An untitled document has no older file to show.
            let choices = if self.tab().path.is_some() { MB_YESNOCANCEL } else { MB_OKCANCEL };
            match unsafe {
                crate::confirmation::message_box(self.window, prompt.as_ptr(), w!("View in Browser"), choices | MB_ICONQUESTION)
            } {
                IDYES | IDOK => {
                    let new = self.tab().path.is_none();
                    if !self.save(new)? {
                        return Ok(());
                    }
                }
                IDNO => {}
                _ => return Ok(()),
            }
        }
        match self.tab().path.as_deref() {
            Some(path) => file_ops::open_in_default_browser(self.window, path),
            None => Ok(()),
        }
    }

    /// Whether the preview of the active document changes it.
    fn preview_editing(&self) -> bool {
        self.preview_open() && self.tab().preview_edit && MarkdownPreview::editable(self.active_editor())
    }

    fn toggle_preview_editing(&mut self) -> io::Result<()> {
        if !self.can_preview_markdown() || self.window_view.distraction_free() {
            return Ok(());
        }
        let edit = !self.preview_editing();
        if edit && !MarkdownPreview::editable(self.active_editor()) {
            let text = wide(&*crate::ui_text::tr("This document can only be edited in the source: it is read-only, larger than 1 MB, or not Unicode text."));
            unsafe { crate::confirmation::message_box(self.window, text.as_ptr(), APP_NAME_W, MB_OK | MB_ICONINFORMATION) };
            return Ok(());
        }
        if edit {
            if !self.preview_open() {
                self.toggle_markdown_preview()?;
            }
            if let Some(panels) = &self.builtin_panels {
                panels.show_beside_document(BuiltinPanel::Markdown)?;
            }
        }
        self.tabs[self.active].preview_edit = edit;
        self.layout();
        self.update_markdown_preview();
        if edit || self.preview_full() {
            unsafe { SetFocus(self.markdown_preview.hwnd()) };
        } else {
            unsafe { SetFocus(self.active_editor().hwnd()) };
        }
        Ok(())
    }

    /// A command of the tools above the preview.
    fn format_preview(&mut self, command: u16) -> io::Result<()> {
        if !self.markdown_preview.live() {
            return Ok(());
        }
        let done = match command {
            markdown_preview::STYLE_MENU | markdown_preview::MORE_MENU => {
                let more = command == markdown_preview::MORE_MENU;
                let menu = Menu::new(crate::dark_mode::create_popup_menu())?;
                let items = if more {
                    self.header.hidden_formats()
                } else {
                    let current = u16::from(self.markdown_preview.format().heading);
                    (0..).zip(workbench::PARAGRAPH_STYLES)
                        .map(|(level, label)| (markdown_preview::FIRST_STYLE + level, label, level == current))
                        .collect()
                };
                for (command, label, on) in items {
                    menu.append(MF_STRING | if on { MF_CHECKED } else { 0 }, usize::from(command), label)?;
                }
                translate_menu(menu.0);
                let anchor = self.header.format_anchor(more);
                let chosen = unsafe {
                    TrackPopupMenuEx(menu.0, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, anchor.x, anchor.y, self.window, null())
                };
                if chosen != 0 {
                    return self.format_preview(chosen as u16);
                }
                true
            }
            markdown_preview::FORMAT_LINK => match self.markdown_preview.link() {
                Some((range, address)) => {
                    let input = crate::prompt::Input::Text { initial: &address, numeric: false };
                    let answer = crate::prompt::prompt_with_limit(self.window, "Link", "Address (empty to remove the link):", input, 2048)?;
                    match answer {
                        Some(crate::prompt::InputValue::Text(address)) => self.markdown_preview.set_link(range, &address),
                        _ => true,
                    }
                }
                None => false,
            },
            _ => self.markdown_preview.run(command),
        };
        if !done {
            crate::preferences::extra::sound::feedback(crate::preferences::extra::with_current(|settings| settings.mute_sounds), "", true);
        }
        self.session_changed = true;
        unsafe { SetFocus(self.markdown_preview.hwnd()) };
        Ok(())
    }

    /// The preview is in front beside a document it can replace.
    fn preview_expandable(&self) -> bool {
        self.comparison_view.is_none()
            && self.builtin_panels.as_ref()
                .is_some_and(|panels| panels.selected(BuiltinRegion::Preview) == Some(BuiltinPanel::Markdown))
    }

    /// Whether the preview hides the source of the active document.
    fn preview_full(&self) -> bool {
        self.side_panel_drag.filter(|drag| drag.edge == crate::panel_widths::Edge::Markdown)
            .map_or_else(|| self.shown_tab().is_some_and(|tab| tab.preview_full), |drag| drag.expanded)
            && self.preview_expandable()
    }

    fn set_preview_full(&mut self, full: bool) {
        self.tabs[self.active].preview_full = full;
        self.preview_source.set(None);
        self.layout();
        let focus = if self.preview_full() { self.markdown_preview.hwnd() } else { self.active_editor().hwnd() };
        markdown_preview::focus(focus, self.markdown_preview.hwnd());
    }

    fn toggle_full_preview(&mut self) -> io::Result<()> {
        if self.preview_full() {
            self.set_preview_full(false);
            return Ok(());
        }
        if !self.can_preview_markdown() || self.comparison_view.is_some() || self.window_view.distraction_free() {
            return Ok(());
        }
        if !self.preview_open() {
            self.toggle_markdown_preview()?;
        }
        if let Some(panels) = &self.builtin_panels {
            panels.show_beside_document(BuiltinPanel::Markdown)?;
        }
        self.set_preview_full(true);
        Ok(())
    }

    /// Runs between messages while the preview hides the source. The keyboard belongs to
    /// the preview then, and a command that moved the caret, changed the text or split the
    /// view brings the source back, so that nothing is edited out of sight. Returns the
    /// window to focus; the caller sets it once the application is not borrowed.
    fn follow_hidden_source(&mut self) -> Option<HWND> {
        if self.side_panel_drag.is_some() || !self.preview_full() {
            self.preview_source.set(None);
            return None;
        }
        let editor = self.active_editor().hwnd();
        let caret = [SCI_GETCURRENTPOS, SCI_GETANCHOR].map(|message| unsafe { SendMessageW(editor, message, 0, 0) });
        let split = self.panes.iter().all(|pane| pane.selected.is_some());
        // What the preview itself changed is not out of sight.
        let own = self.markdown_preview.take_own_edit();
        let edited = markdown_preview::take_source_edit();
        let focused = unsafe { GetFocus() };
        let source_focused = focused == self.window || self.editor_handles().contains(&focused);
        let previous = self.preview_source.replace(Some((self.tab().id, caret, split)));
        let revealed = !own && previous.is_some_and(|(tab, old_caret, old_split)| {
            tab == self.tab().id && (edited || caret != old_caret) || split && !old_split
        });
        if !revealed {
            return source_focused.then(|| self.markdown_preview.hwnd());
        }
        self.tabs[self.active].preview_full = false;
        self.preview_source.set(None);
        self.layout();
        unsafe { SendMessageW(editor, SCI_SCROLLCARET, 0, 0) };
        (source_focused || focused.is_null() || focused == self.markdown_preview.hwnd()).then_some(editor)
    }

    /// Opens or closes the preview of the active document. Other documents keep theirs.
    fn toggle_markdown_preview(&mut self) -> io::Result<()> {
        if self.preview_open() {
            if unsafe { GetFocus() } == self.markdown_preview.hwnd() {
                unsafe { SetFocus(self.window) };
            }
            let tab = &mut self.tabs[self.active];
            (tab.preview, tab.preview_full, tab.preview_edit) = (false, false, false);
            if !self.tabs.iter().any(|tab| tab.preview) {
                self.markdown_preview.close();
            }
            markdown_preview::cancel_refresh(self.window);
            unsafe { KillTimer(self.window, markdown_preview::IMAGE_TIMER) };
        } else if self.can_preview_markdown() {
            // The panel is open already when another document has a preview, but it may
            // be behind the other panels of its group.
            if let Some(panels) = &self.builtin_panels {
                panels.set_open(BuiltinPanel::Markdown, true)?;
            }
            self.markdown_preview.open(self.window)?;
            self.markdown_preview
                .appearance(workbench::Palette::new(&self.app_theme));
            self.tabs[self.active].preview = true;
        }
        self.session_changed = true;
        self.layout();
        Ok(())
    }

    fn schedule_markdown_preview(&self) {
        if self.markdown_preview.visible() {
            markdown_preview::queue_refresh(self.window);
        }
    }

    fn update_markdown_preview(&self) {
        self.markdown_preview.set_editing(self.preview_editing());
        match self.markdown_preview.update(
            self.tab().id,
            self.tab().path.as_deref(),
            self.active_editor(),
            workbench::Palette::new(&self.app_theme),
        ) {
            Ok(true) => {
                unsafe {
                    SetTimer(
                        self.window,
                        markdown_preview::IMAGE_TIMER,
                        markdown_preview::DELAY,
                        None,
                    )
                };
            }
            Ok(false) => {}
            Err(error) => eprintln!("Could not render Markdown preview: {error}"),
        }
    }

    fn clear_comparison(&mut self) {
        if self.compare.session.is_some() {
            let editors = self.editor_handles();
            self.compare.clear(self.window, editors);
            self.header.rail_selected(workbench::RAIL_COMPARE, false);
            for (command, _, _, _) in compare::ALGORITHMS {
                self.check_view_command(command, false);
            }
        }
    }

    fn compare_documents(&mut self, algorithm: similar::Algorithm) -> io::Result<()> {
        if self.compare.busy() {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "A comparison is still finishing",
            ));
        }
        let [mut old, mut new] = if let Some(first) = self.compare.first {
            let old = self
                .tabs
                .iter()
                .position(|tab| tab.id == first)
                .ok_or_else(|| io::Error::other("The first file was closed"))?;
            [old, self.active]
        } else if let (Some(old), Some(new)) = (
            self.selected_index(Pane::Primary),
            self.selected_index(Pane::Secondary),
        ) && old != new
        {
            [old, new]
        } else if self.tabs.len() == 2 {
            [0, 1]
        } else {
            return Err(io::Error::other(
                "Open two files, or use Set as First to Compare and select the second file",
            ));
        };
        if old == new {
            return Err(io::Error::other(
                "Select a different file for the second comparison pane",
            ));
        }
        let pair = [self.tabs[old].id, self.tabs[new].id];
        if self
            .comparison_view
            .as_ref()
            .is_some_and(|view| view.pair != pair)
        {
            self.close_comparison_view()?;
            [old, new] = pair.map(|id| {
                self.tabs
                    .iter()
                    .position(|tab| tab.id == id)
                    .expect("comparison file remains open")
            });
        }

        let mut snapshots = [Vec::new(), Vec::new()];
        for (snapshot, index) in snapshots.iter_mut().zip([old, new]) {
            let tab = &self.tabs[index];
            if tab.unavailable_bookmarks.is_some() {
                return Err(io::Error::other("One of the selected files is unavailable"));
            }
            self.worker.attach_document(tab.document);
            if self.worker.len() > compare::MAX_BYTES
                || unsafe { SendMessageW(self.worker.hwnd(), 2154, 0, 0) }
                    > compare::MAX_LINES as isize
            {
                return Err(io::Error::other(
                    "Each comparison file may have up to 16 MB and 100,000 lines",
                ));
            }
            *snapshot = self.worker.bytes();
        }
        for pane in Pane::ALL {
            self.save_view(pane);
        }
        if self.comparison_view.is_none() {
            self.comparison_view = Some(ComparisonView {
                pair,
                temporary: Vec::new(),
                selected: Pane::ALL
                    .map(|pane| self.selected_index(pane).map(|index| self.tabs[index].id)),
                active: (self.tab().id, self.active_pane),
            });
        }
        for (index, pane) in [
            (old, Pane::Primary),
            (new, Pane::Primary),
            (new, Pane::Secondary),
        ] {
            if !self.tabs[index].visible_in(pane) {
                let origin = self.tabs[index].first_pane() as usize;
                let view = self.tabs[index].views[origin].expect("file has an open view");
                let folds = self.tabs[index].folded_lines[origin].clone();
                if let Err(error) = self.add_view(index, pane, view, folds) {
                    let _ = self.close_comparison_view();
                    return Err(error);
                }
                self.comparison_view
                    .as_mut()
                    .expect("comparison view exists")
                    .temporary
                    .push((self.tabs[index].id, pane));
            }
        }
        self.clear_comparison();
        self.display(old, Pane::Primary);
        self.display(new, Pane::Secondary);
        self.active_pane = if self.active == old {
            Pane::Primary
        } else {
            Pane::Secondary
        };
        self.active = if self.active_pane == Pane::Primary {
            old
        } else {
            new
        };
        self.layout();
        self.announce_active();
        unsafe { SetFocus(self.active_editor().hwnd()) };
        compare::appearance(self.editor_handles(), self.app_theme.dark());
        if let Err(error) = self.compare.start(self.window, algorithm, snapshots) {
            let _ = self.close_comparison_view();
            return Err(error);
        }
        self.header.rail_selected(workbench::RAIL_COMPARE, true);
        for (command, candidate, _, _) in compare::ALGORITHMS {
            self.check_view_command(command, candidate == algorithm);
        }
        self.refresh(false);
        Ok(())
    }

    fn close_comparison_view(&mut self) -> io::Result<()> {
        let Some(view) = self.comparison_view.take() else {
            return Ok(());
        };
        self.clear_comparison();
        for pane in Pane::ALL {
            self.save_view(pane);
        }
        for (id, pane) in view.temporary.clone() {
            if let Some(index) = self.tabs.iter().position(|tab| tab.id == id)
                && self.tabs[index].visible_in(pane)
                && self.tabs[index].visible_in(pane.other())
                && let Err(error) = self.remove_view_with_history(index, pane, false)
            {
                self.comparison_view = Some(view);
                return Err(error);
            }
        }
        for (pane, selected) in Pane::ALL.into_iter().zip(view.selected) {
            if let Some(index) = self
                .tabs
                .iter()
                .position(|tab| Some(tab.id) == selected && tab.visible_in(pane))
            {
                self.display(index, pane);
            }
        }
        if let Some(index) = self.tabs.iter().position(|tab| tab.id == view.active.0) {
            let pane = if self.tabs[index].visible_in(view.active.1) {
                view.active.1
            } else {
                self.tabs[index].first_pane()
            };
            self.active = index;
            self.active_pane = pane;
            self.display(index, pane);
        }
        self.layout();
        self.announce_active();
        unsafe { SetFocus(self.active_editor().hwnd()) };
        Ok(())
    }

    fn poll_comparison(&mut self) {
        let editors = [&self.panes[0].editor, &self.panes[1].editor];
        match self.compare.poll(self.window, editors) {
            Ok(false) => return,
            Ok(true) => {}
            Err(error) => show_error(self.window, "Could not compare the files", &error),
        }
        self.refresh(false);
        self.layout();
    }

    fn schedule_urls(&self) {
        unsafe { SetTimer(self.window, URL_TIMER, 160, None) };
    }

    fn refresh_urls(&self) {
        for pane in Pane::ALL {
            if let Some(index) = self.selected_index(pane) {
                url_links::refresh(
                    &self.controls(pane).editor,
                    self.url_mode_at(index),
                    &self.url_schemes,
                );
            }
        }
    }

    fn refresh_function_list(&self) -> io::Result<()> {
        self.function_list
            .activate_document(self.tab().id, self.editor_settings.sort_function_list);
        self.worker.attach_document(self.tab().document);
        if let Some(language) = self.user_language_at(self.active) {
            self.function_list
                .refresh_user_language(&self.worker, language.name())?;
        } else {
            self.function_list
                .refresh(&self.worker, self.language_type(self.active))?;
        }
        self.function_list
            .mark_current(self.tab().id, self.active_editor().hwnd());
        Ok(())
    }

    fn change_function_list_default_order(&mut self) -> io::Result<()> {
        let previous = self.editor_settings;
        if self
            .function_list
            .choose_default_order(self.window, previous.sort_function_list)?
        {
            let mut settings = previous;
            settings.sort_function_list = !previous.sort_function_list;
            settings.save(previous)?;
            self.editor_settings = settings;
        }
        Ok(())
    }

    fn toggle_function_list(&mut self) -> io::Result<()> {
        let show = !self.show_function_list;
        if show {
            self.refresh_function_list()?;
        }
        let previous = self.editor_settings;
        if !self.session_disabled && previous.show_function_list != show {
            let mut settings = previous;
            settings.show_function_list = show;
            settings.save(previous)?;
            self.editor_settings = settings;
        }
        self.show_function_list = show;
        self.layout();
        Ok(())
    }

    fn set_workspace_visible(&mut self, visible: bool) {
        self.show_workspace = visible;
        unsafe {
            ShowWindow(
                self.workspace.hwnd(),
                if visible { SW_SHOWNA } else { SW_HIDE },
            )
        };
        self.layout();
        self.session_changed = true;
    }

    fn set_document_list_visible(&mut self, visible: bool) {
        self.show_document_list = visible;
        if visible {
            self.refresh_document_list();
        }
        self.check_view_command(document_list::DOCUMENT_LIST, visible);
        self.layout();
        self.session_changed = true;
    }

    fn refresh_document_list(&mut self) {
        if !self.show_document_list {
            return;
        }
        let mut rows = Vec::new();
        for pane in Pane::ALL {
            rows.extend(self.indices_in(pane).map(|index| {
                let tab = &self.tabs[index];
                let path = tab.path.as_deref();
                document_list::Row {
                    key: DocumentKey { id: tab.id, pane },
                    name: tab.label(),
                    tab_color: tab.tab_color,
                    extension: path
                        .and_then(Path::extension)
                        .map_or_else(String::new, |extension| {
                            extension.to_string_lossy().into_owned()
                        }),
                    folder: path
                        .and_then(Path::parent)
                        .map_or_else(String::new, |folder| folder.to_string_lossy().into_owned()),
                }
            }));
        }
        let active = DocumentKey {
            id: self.tab().id,
            pane: self.active_pane,
        };
        self.document_list.refresh(rows, active);
    }

    fn set_tab_color(&mut self, color: Option<u8>) {
        self.tabs[self.active].tab_color = color;
        self.update_tab_strip_label(self.active);
        self.update_tab_color_menu();
        self.refresh_document_list();
        self.redraw_tab_colors();
        self.session_changed = true;
    }

    fn update_tab_color_menu(&self) {
        let current = self
            .tab()
            .tab_color
            .map_or(tab_colors::CLEAR, |id| tab_colors::FIRST + u16::from(id));
        for command in tab_colors::CLEAR..=tab_colors::LAST {
            self.check_view_command(command, command == current);
        }
    }

    fn redraw_tab_colors(&self) {
        let dark = self.app_theme.dark();
        let high_contrast = self.app_theme.high_contrast();
        let colors = std::array::from_fn(|index| {
            tab_colors::background(self.theme.as_ref(), index as u8, dark)
        });
        for pane in Pane::ALL {
            tab_drag::set_paint_style(
                self.controls(pane).tabs,
                tab_drag::PaintStyle {
                    dark,
                    high_contrast,
                    focused: self.active_pane == pane,
                    colors,
                },
            );
        }
        unsafe { InvalidateRect(self.document_list.hwnd(), null(), 0) };
    }

    fn tab_background(&self, color: Option<u8>) -> Option<u32> {
        color
            .filter(|_| !self.app_theme.high_contrast())
            .map(|id| tab_colors::background(self.theme.as_ref(), id, self.app_theme.dark()))
    }

    fn draw_document_list_colors(&self, draw: &mut NMLVCUSTOMDRAW) -> LRESULT {
        if self.app_theme.high_contrast() {
            return CDRF_DODEFAULT as LRESULT;
        }
        match draw.nmcd.dwDrawStage {
            CDDS_PREPAINT if self.document_list.has_tab_colors() => CDRF_NOTIFYITEMDRAW as LRESULT,
            CDDS_ITEMPREPAINT if draw.nmcd.uItemState & CDIS_SELECTED == 0 => {
                if let Some(color) =
                    self.tab_background(self.document_list.tab_color(draw.nmcd.dwItemSpec))
                {
                    draw.clrTextBk = color;
                    draw.clrText = tab_colors::contrast(color);
                    CDRF_NEWFONT as LRESULT
                } else {
                    CDRF_DODEFAULT as LRESULT
                }
            }
            _ => CDRF_DODEFAULT as LRESULT,
        }
    }

    fn show_document_list_context(&mut self) -> io::Result<()> {
        let menu = Menu::new(crate::dark_mode::create_popup_menu())?;
        let selected = !self.document_list.selected().is_empty();
        for (id, label) in [
            (
                document_list::CLOSE_SELECTED,
                w!("Close Selected Documents"),
            ),
            (document_list::CLOSE_OTHERS, w!("Close Other Documents")),
            (document_list::COPY_NAMES, w!("Copy File Names")),
            (document_list::COPY_PATHS, w!("Copy File Paths")),
        ] {
            menu.append(
                MF_STRING | if selected { MF_ENABLED } else { MF_GRAYED },
                id.into(),
                label,
            )?;
        }
        menu.append(MF_SEPARATOR, 0, null())?;
        menu.append(
            MF_STRING
                | if self.document_list.groups_enabled() {
                    MF_CHECKED
                } else {
                    MF_UNCHECKED
                },
            document_list::TOGGLE_GROUPS.into(),
            w!("Group by View"),
        )?;
        for (column, command, label) in [
            (1, document_list::TOGGLE_EXTENSION, w!("Extension Column")),
            (2, document_list::TOGGLE_FOLDER, w!("Folder Column")),
        ] {
            menu.append(
                MF_STRING | if self.document_list.column_hidden(column) { MF_UNCHECKED } else { MF_CHECKED },
                command.into(), label,
            )?;
        }
        let mut cursor = POINT::default();
        if unsafe { GetCursorPos(&mut cursor) } == 0 {
            return Err(io::Error::last_os_error());
        }
        translate_menu(menu.0);
        let command = unsafe {
            TrackPopupMenu(
                menu.0,
                TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
                cursor.x,
                cursor.y,
                0,
                self.window,
                null(),
            )
        } as u16;
        self.document_list_action(command)
    }

    fn show_tab_context(&mut self, pane: Pane, local: usize, mut cursor: POINT) -> io::Result<()> {
        if unsafe { ClientToScreen(self.controls(pane).tabs, &mut cursor) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let Some(index) = self.indices_in(pane).nth(local) else {
            return Ok(());
        };
        self.show_tab_context_at(index, pane, cursor)
    }

    fn show_workbench_menu(&self, command: u16) -> io::Result<()> {
        let manage = command == workbench::PREFERENCES;
        let (start, anchor) = if command == workbench::MENU_OVERFLOW {
            let Some(overflow) = self.header.overflow_menu() else {
                return Ok(());
            };
            overflow
        } else {
            (0, self.header.menu_anchor(manage))
        };
        self.refresh_window_menu();
        let source = self.window_view.menu();
        let popup = Menu::new(crate::dark_mode::create_popup_menu())?;
        if manage {
            popup.append(MF_STRING, preferences::COMMAND.into(), w!("Preferences…"))?;
            popup.append(
                MF_STRING,
                workbench::TOOLBAR_COMMANDS.into(),
                w!("Toolbar Commands…"),
            )?;
        }
        // Borrow the real submenus and detach them before destroying this popup.
        for index in start as i32..unsafe { GetMenuItemCount(source) }.max(0) {
            let submenu = unsafe { GetSubMenu(source, index) };
            if submenu.is_null()
                || !workbench::is_shown_menu(source, index)
                || manage && submenu != self.plugin_menu
            {
                continue;
            }
            let mut name = [0u16; 128];
            if unsafe {
                GetMenuStringW(
                    source,
                    index as u32,
                    name.as_mut_ptr(),
                    name.len() as i32,
                    MF_BYPOSITION,
                )
            } > 0
            {
                unsafe { AppendMenuW(popup.0, MF_POPUP, submenu as usize, name.as_ptr()) };
            }
        }
        self.track_workbench_menu(popup.0, anchor, manage);
        for index in (0..unsafe { GetMenuItemCount(popup.0) }.max(0)).rev() {
            if !unsafe { GetSubMenu(popup.0, index) }.is_null() {
                unsafe {
                    RemoveMenu(popup.0, index as u32, MF_BYPOSITION);
                }
            }
        }
        Ok(())
    }

    /// Shows the menu of a title bar heading, then that of every heading the pointer
    /// moves to while a menu is open.
    fn show_title_menus(&self, mut command: u16) -> io::Result<()> {
        // A click leaves the keyboard on the heading, whose frame would stay on it while
        // the menu of another one is open.
        if workbench::is_title_menu(unsafe { GetDlgCtrlID(GetFocus()) } as u16) {
            unsafe { SetFocus(self.active_editor().hwnd()) };
        }
        loop {
            let mut result = Ok(());
            self.header.set_title_menu_open(command, true);
            let next = crate::menu_hover::track(self.window, command, || {
                if command == workbench::MENU_OVERFLOW {
                    result = self.show_workbench_menu(command);
                } else {
                    self.show_title_menu(command);
                }
            });
            self.header.set_title_menu_open(command, false);
            result?;
            match next {
                Some(next) => command = next,
                None => return Ok(()),
            }
        }
    }

    fn show_title_menu(&self, command: u16) {
        let index = usize::from(command - workbench::FIRST_TITLE_MENU);
        let Some(anchor) = self.header.title_menu_anchor(index) else {
            return;
        };
        let menu = unsafe { GetSubMenu(self.window_view.menu(), index as i32) };
        if !menu.is_null() {
            self.refresh_window_menu();
            self.track_workbench_menu(menu, anchor, false);
        }
    }

    fn show_rail_menu(&self, command: u16) -> io::Result<()> {
        let Some(anchor) = self.header.rail_anchor(command) else {
            return Ok(());
        };
        let popup;
        let menu = if command == workbench::RAIL_OVERFLOW {
            popup = Menu::new(crate::dark_mode::create_popup_menu())?;
            for (id, label) in self.header.hidden_rail_actions() {
                popup.append(MF_STRING, id.into(), label)?;
            }
            popup.0
        } else {
            let item = if command == workbench::RAIL_COMPARE {
                compare::FIRST
            } else {
                macros::START_RECORDING
            };
            menu_containing_item(self.window_view.menu(), item)
        };
        if !menu.is_null() {
            unsafe { SetFocus(self.active_editor().hwnd()) };
            self.track_workbench_menu_at(menu, anchor.right, anchor.top, false);
        }
        Ok(())
    }

    fn track_workbench_menu(&self, menu: HMENU, anchor: RECT, above: bool) {
        self.track_workbench_menu_at(
            menu,
            anchor.left,
            if above { anchor.top } else { anchor.bottom },
            above,
        );
    }

    fn track_workbench_menu_at(&self, menu: HMENU, x: i32, y: i32, above: bool) {
        unsafe {
            translate_menu(menu);
            let command = TrackPopupMenuEx(
                menu,
                TPM_RETURNCMD
                    | TPM_NONOTIFY
                    | TPM_RIGHTBUTTON
                    | if above { TPM_BOTTOMALIGN } else { 0 },
                x,
                y,
                self.window,
                null(),
            );
            if command != 0 {
                PostMessageW(self.window, WM_COMMAND, command as usize, 0);
            }
        }
    }

    fn show_tab_context_at(&mut self, index: usize, pane: Pane, cursor: POINT) -> io::Result<()> {
        self.activate_in(index, pane);
        let has_path = self.tab().path.is_some();
        let menu = Menu::new(crate::dark_mode::create_popup_menu())?;
        for (id, label, available) in [
            (CLOSE_TAB, w!("Close"), true),
            (CLOSE_OTHERS, w!("Close Other Tabs"), true),
            (CLOSE_TABS_LEFT, w!("Close Tabs Above"), true),
            (CLOSE_TABS_RIGHT, w!("Close Tabs Below"), true),
            (PIN_TAB, w!("Pin or Unpin Tab"), true),
            (SAVE, w!("Save"), true),
            (SAVE_AS, w!("Save As..."), true),
            (RENAME_FILE, w!("Rename..."), true),
            (SET_PASSWORD, w!("Set or Change Password..."), true),
            (RELOAD, w!("Reload from Disk"), has_path),
            (
                OPEN_CONTAINING_FOLDER,
                w!("Open Containing Folder"),
                has_path,
            ),
            (COPY_TAB_PATH, w!("Copy Full File Path"), has_path),
            (COPY_TAB_NAME, w!("Copy File Name"), true),
            (COPY_TAB_DIRECTORY, w!("Copy Containing Folder"), has_path),
            (MOVE_TO_OTHER_VIEW, w!("Move to Other View"), true),
            (CLONE_TO_OTHER_VIEW, w!("Clone to Other View"), true),
        ] {
            let flags = if available {
                MF_STRING
            } else {
                MF_STRING | MF_GRAYED
            };
            menu.append(flags, id.into(), label)?;
        }
        let colors = tab_color_menu(self.ui_locale, Some(self.tab().tab_color))?;
        menu.append(MF_POPUP, colors.0 as usize, w!("Tab Color"))?;
        colors.transfer();
        translate_menu(menu.0);
        let command = unsafe {
            TrackPopupMenu(
                menu.0,
                TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
                cursor.x,
                cursor.y,
                0,
                self.window,
                null(),
            )
        } as u16;
        if command != 0 {
            self.command(command);
        }
        Ok(())
    }

    fn document_list_action(&mut self, command: u16) -> io::Result<()> {
        if command == document_list::SAVE_COLUMNS {
            return self.document_list.save_options();
        }
        if matches!(command, document_list::TOGGLE_EXTENSION | document_list::TOGGLE_FOLDER) {
            let column = if command == document_list::TOGGLE_EXTENSION { 1 } else { 2 };
            if !self.document_list.set_column_hidden(column, !self.document_list.column_hidden(column)) {
                return Err(io::Error::other("Could not save Document List column preferences"));
            }
            return Ok(());
        }
        if command == document_list::TOGGLE_GROUPS {
            self.document_list.toggle_groups()?;
            self.refresh_document_list();
            return Ok(());
        }
        if !self.show_document_list || command == 0 {
            return Ok(());
        }
        let selected = self.document_list.selected();
        if selected.is_empty() {
            return Ok(());
        }
        if matches!(
            command,
            document_list::COPY_NAMES | document_list::COPY_PATHS
        ) {
            let text = selected
                .iter()
                .filter_map(|key| self.tabs.iter().find(|tab| tab.id == key.id))
                .map(|tab| {
                    if command == document_list::COPY_NAMES {
                        tab.name()
                    } else {
                        tab.search_label()
                    }
                })
                .collect::<Vec<_>>()
                .join("\r\n");
            return navigation::write_clipboard(self.window, &text);
        }
        let others = command == document_list::CLOSE_OTHERS;
        let targets: Vec<_> = self
            .tabs
            .iter()
            .flat_map(|tab| {
                Pane::ALL.into_iter().filter_map(|pane| {
                    let key = DocumentKey { id: tab.id, pane };
                    (tab.visible_in(pane) && (selected.contains(&key) != others)).then_some(key)
                })
            })
            .collect();
        let previous = (self.active, self.active_pane);
        for index in 0..self.tabs.len() {
            let tab = &self.tabs[index];
            if tab.modified
                && Pane::ALL
                    .into_iter()
                    .filter(|&pane| tab.visible_in(pane))
                    .all(|pane| targets.contains(&DocumentKey { id: tab.id, pane }))
            {
                self.activate(index);
                if !self.confirm_replacement() {
                    self.activate_in(previous.0, previous.1);
                    return Ok(());
                }
            }
        }
        let closes_all = targets.len()
            == Pane::ALL
                .into_iter()
                .map(|pane| self.indices_in(pane).count())
                .sum::<usize>();
        if closes_all {
            self.new_tab()?;
        }
        for key in targets {
            if let Some(index) = self.tabs.iter().position(|tab| tab.id == key.id) {
                self.remove_view(index, key.pane)?;
            }
        }
        self.show_active();
        if closes_all {
            self.finish_last_tab_close();
        }
        Ok(())
    }

    fn add_workspace_root(&mut self, path: PathBuf) -> io::Result<()> {
        self.workspace.add_root(path)?;
        self.set_workspace_visible(true);
        Ok(())
    }

    fn reveal_current_file_in_workspace(&mut self) -> io::Result<()> {
        let path = self.current_path()?.to_owned();
        if !self.workspace.reveal(&path)? {
            let folder = path
                .parent()
                .ok_or_else(|| io::Error::other("File has no containing folder"))?;
            self.workspace.add_root(folder.to_owned())?;
            self.workspace.reveal(&path)?;
        }
        self.set_workspace_visible(true);
        Ok(())
    }

    fn choose_workspace_root(&mut self) -> io::Result<()> {
        if let Some(path) = Workspace::pick_folder(self.window)? {
            self.add_workspace_root(path)?;
        }
        Ok(())
    }

    fn show_workspace_context(&mut self, point: Option<POINT>) -> io::Result<()> {
        if self.workspace.virtual_context_menu(point)? { return Ok(()); }
        use crate::workspace::ContextTarget;

        const OPEN_FILE: usize = 1;
        const FIND_HERE: usize = 2;
        const COPY_PATH: usize = 3;
        const COPY_NAME: usize = 4;
        const ADD_FOLDER: usize = 5;
        const REMOVE_FOLDER: usize = 6;
        const REMOVE_ALL_FOLDERS: usize = 7;
        const EXPAND_ALL: usize = 8;
        const COLLAPSE_ALL: usize = 9;
        const OPEN_EXPLORER: usize = 10;
        const OPEN_COMMAND_PROMPT: usize = 11;
        const OPEN_WORKSPACE_POWERSHELL: usize = 12;
        const OPEN_DEFAULT_APPLICATION: usize = 13;
        const MOVE_ROOT_UP: usize = 14;
        const MOVE_ROOT_DOWN: usize = 15;
        let (point, target) = self.workspace.context_target(point)?;
        let commands: &[(usize, *const u16)] = match target {
            ContextTarget::Background if self.workspace.roots().is_empty() => {
                &[(ADD_FOLDER, w!("Add Folder..."))]
            }
            ContextTarget::Background => &[
                (ADD_FOLDER, w!("Add Folder...")),
                (REMOVE_ALL_FOLDERS, w!("Remove All Workspace Roots")),
                (EXPAND_ALL, w!("Expand All")),
                (COLLAPSE_ALL, w!("Collapse All")),
            ],
            ContextTarget::Root => &[
                (FIND_HERE, w!("Find in Files Here...")),
                (COPY_PATH, w!("Copy Full Path")),
                (REMOVE_FOLDER, w!("Remove from Workspace")),
                (MOVE_ROOT_UP, w!("Move Root Up")),
                (MOVE_ROOT_DOWN, w!("Move Root Down")),
                (OPEN_EXPLORER, w!("Show in Explorer")),
                (OPEN_COMMAND_PROMPT, w!("Open Command Prompt Here")),
                (OPEN_WORKSPACE_POWERSHELL, w!("Open PowerShell Here")),
                (EXPAND_ALL, w!("Expand All")),
                (COLLAPSE_ALL, w!("Collapse All")),
            ],
            ContextTarget::Directory => &[
                (FIND_HERE, w!("Find in Files Here...")),
                (COPY_PATH, w!("Copy Full Path")),
                (OPEN_EXPLORER, w!("Show in Explorer")),
                (OPEN_COMMAND_PROMPT, w!("Open Command Prompt Here")),
                (OPEN_WORKSPACE_POWERSHELL, w!("Open PowerShell Here")),
            ],
            ContextTarget::File => &[
                (OPEN_FILE, w!("Open in NoteX")),
                (OPEN_DEFAULT_APPLICATION, w!("Open in Default Application")),
                (COPY_PATH, w!("Copy Full Path")),
                (COPY_NAME, w!("Copy File Name")),
                (OPEN_EXPLORER, w!("Show in Explorer")),
                (OPEN_COMMAND_PROMPT, w!("Open Command Prompt Here")),
                (OPEN_WORKSPACE_POWERSHELL, w!("Open PowerShell Here")),
            ],
            ContextTarget::Link => &[(COPY_PATH, w!("Copy Full Path"))],
        };
        let menu = Menu::new(crate::dark_mode::create_popup_menu())?;
        for &(command, label) in commands {
            menu.append(MF_STRING, command, label)?;
        }
        let direction = if self.ui_locale.rtl {
            TPM_RIGHTALIGN | TPM_LAYOUTRTL
        } else {
            TPM_LEFTALIGN
        };
        translate_menu(menu.0);
        let chosen = unsafe {
            TrackPopupMenu(
                menu.0,
                direction | TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
                point.x,
                point.y,
                0,
                self.window,
                null(),
            )
        } as usize;
        match chosen {
            OPEN_FILE => {
                if let Some(path) = self.workspace.selected_file()? {
                    self.open(path)?;
                    unsafe { SetFocus(self.active_editor().hwnd()) };
                }
            }
            FIND_HERE => {
                if let Some(directory) = self.workspace.selected_directory()? {
                    self.find_files
                        .open_with_options(self.window, None, Some(&directory), None)?;
                }
            }
            COPY_PATH | COPY_NAME => {
                if let Some(path) = self.workspace.selected_path() {
                    let text = if chosen == COPY_NAME {
                        path.file_name()
                    } else {
                        Some(path.as_os_str())
                    };
                    if let Some(text) = text {
                        navigation::write_clipboard_os(self.window, text)?;
                    }
                }
            }
            ADD_FOLDER => self.choose_workspace_root()?,
            REMOVE_FOLDER => self.session_changed |= self.workspace.remove_selected_root(),
            REMOVE_ALL_FOLDERS => self.session_changed |= self.workspace.remove_all_roots(),
            EXPAND_ALL => {
                self.workspace.expand_all()?;
                self.session_changed = true;
            }
            COLLAPSE_ALL => {
                self.workspace.collapse_all();
                self.session_changed = true;
            }
            OPEN_EXPLORER => {
                if let Some(path) = self.workspace.selected_path() {
                    file_ops::open(self.window, path, OpenWith::Explorer)?;
                }
            }
            OPEN_COMMAND_PROMPT | OPEN_WORKSPACE_POWERSHELL => {
                if let Some(directory) = self.workspace.selected_directory()? {
                    file_ops::open_directory_shell(self.window, &directory, chosen == OPEN_WORKSPACE_POWERSHELL)?;
                }
            }
            OPEN_DEFAULT_APPLICATION => {
                if let Some(path) = self.workspace.selected_file()? {
                    file_ops::open(self.window, &path, OpenWith::DefaultViewer)?;
                }
            }
            MOVE_ROOT_UP | MOVE_ROOT_DOWN => {
                self.session_changed |= self.workspace.move_selected_root(if chosen == MOVE_ROOT_UP { -1 } else { 1 })?;
            }
            _ => {}
        }
        Ok(())
    }

    fn show_active(&mut self) {
        self.display(self.active, self.active_pane);
        self.layout();
        self.announce_active();
        unsafe { SetFocus(self.active_editor().hwnd()) };
    }

    fn apply_language(&self) {
        self.apply_language_at(self.active, self.active_pane);
    }

    fn set_language_selection(
        &mut self,
        index: usize,
        language: Option<String>,
        user_language: Option<String>,
    ) {
        let current = self.language_notification_key(index);
        self.tabs[index].language = language;
        self.tabs[index].user_language = user_language;
        if let Some(pane) = Pane::ALL
            .into_iter()
            .find(|&pane| self.selected_index(pane) == Some(index))
        {
            self.apply_language_at(index, pane);
        }
        if index == self.active && current != self.language_notification_key(index) {
            if self.markdown_preview.enabled() {
                self.layout();
                self.schedule_markdown_preview();
            }
            self.plugin_events
                .borrow_mut()
                .push(PluginEvent::window(NPPN_LANGCHANGED, self.tabs[index].id));
        }
        self.session_changed = true;
    }

    fn language_notification_key(&self, index: usize) -> (bool, Option<String>) {
        if let Some(language) = self.user_language_at(index) {
            (true, Some(language.name().to_owned()))
        } else {
            (false, self.effective_language(index).map(str::to_owned))
        }
    }

    fn apply_language_at(&self, index: usize, pane: Pane) {
        self.configure_language(index, pane);
        if self.selected_index(pane.other()) == Some(index) {
            self.sync_shared_language(index, pane.other());
        }
        if index == self.active && self.show_document_map {
            self.document_map.refresh_styles();
        }
    }

    fn sync_shared_language(&self, index: usize, pane: Pane) {
        let tab = &self.tabs[index];
        let editor = &self.controls(pane).editor;
        if self.user_language_at(index).is_some() {
            self.configure_language(index, pane);
        } else {
            if self.external_lexer_at(index).is_some() {
                editor.configure_external_folding(false);
            } else {
                editor.sync_builtin_folding(tab.path.as_deref(), self.effective_language(index));
            }
            self.apply_theme_at(index, pane);
        }
    }

    fn configure_language(&self, index: usize, pane: Pane) {
        let tab = &self.tabs[index];
        let editor = &self.controls(pane).editor;
        let theme = self.editor_colors();
        if let Some(language) = self.user_language_at(index)
            && editor.set_user_language_with_overrides(
                language,
                tab.id as i32,
                theme,
                self.editor_settings.style_overrides,
            )
        {
            editor.apply_current_line(theme, self.editor_settings.view_options);
            editor.apply_fold_markers(self.editor_settings.view_options.fold_markers);
            navigation::configure_editor(
                editor.hwnd(),
                self.editor_settings.view_options.show_bookmark_margin,
            );
            search::configure_mark_editor(editor.hwnd(), theme);
            self.apply_indent_guides(Some(index), pane);
            self.apply_eol_appearance(editor.hwnd());
            self.configure_editing(index, pane);
            folding::enable_margin_notifications(editor);
            editor.refresh_line_number_margin();
            return;
        }
        if let Some(lexer) = self.external_lexer_at(index)
            && let Ok(installed) = lexer.attach(editor.hwnd())
        {
            editor.configure_external_folding(installed);
            self.apply_theme_at(index, pane);
            if installed {
                self.plugin_events
                    .borrow_mut()
                    .push(PluginEvent::window(NPPN_EXTERNALLEXERBUFFER, tab.id));
            }
            return;
        }
        if !self
            .effective_language(index)
            .is_some_and(|id| editor.set_language(id))
        {
            editor.set_language_for_path(None);
        }
        self.apply_theme_at(index, pane);
    }

    fn apply_theme_at(&self, index: usize, pane: Pane) {
        let tab = &self.tabs[index];
        let editor = &self.controls(pane).editor;
        let theme = self.editor_colors();
        if let Some(language) = self.user_language_at(index) {
            editor.apply_user_theme_with_overrides(
                language,
                theme,
                self.editor_settings.style_overrides,
            );
        } else if let Some(lexer) = self.external_lexer_at(index) {
            editor.apply_theme_with_overrides(
                theme,
                None,
                None,
                self.editor_settings.style_overrides,
            );
            lexer.apply_styles(editor.hwnd());
        } else {
            editor.apply_theme_with_overrides(
                theme,
                tab.path.as_deref(),
                self.effective_language(index),
                self.editor_settings.style_overrides,
            );
        }
        editor.apply_current_line(theme, self.editor_settings.view_options);
        editor.apply_fold_markers(self.editor_settings.view_options.fold_markers);
        navigation::configure_editor(
            editor.hwnd(),
            self.editor_settings.view_options.show_bookmark_margin,
        );
        search::configure_mark_editor(editor.hwnd(), theme);
        self.apply_indent_guides(Some(index), pane);
        self.apply_eol_appearance(editor.hwnd());
        self.configure_editing(index, pane);
        folding::enable_margin_notifications(editor);
        editor.refresh_line_number_margin();
    }

    fn editor_colors(&self) -> Option<&Theme> {
        self.theme.as_ref().or_else(|| {
            (!self.app_theme.high_contrast()).then(|| Theme::workbench(self.app_theme.dark()))
        })
    }

    fn change_theme(&mut self, source: ThemeSource) -> io::Result<()> {
        self.set_theme(source, false)
    }

    fn set_theme(&mut self, source: ThemeSource, persist: bool) -> io::Result<()> {
        let theme = match &source {
            ThemeSource::Default => None,
            ThemeSource::Bundled(label) => {
                let (_, xml) = Theme::bundled()
                    .find(|(name, _)| name == label)
                    .ok_or_else(|| {
                        io::Error::new(io::ErrorKind::NotFound, "Unknown bundled theme")
                    })?;
                Some(Theme::from_xml(xml)?)
            }
            ThemeSource::File(path) => {
                Some(Theme::load(&PathBuf::from(OsString::from_wide(path)))?)
            }
        };
        if persist {
            crate::theme_preferences::save(&source)?;
        }
        self.preview_theme(theme);
        self.theme_source = source;
        self.session_changed = true;
        Ok(())
    }

    fn preview_theme(&mut self, theme: Option<Theme>) {
        let old_languages = Pane::ALL.map(|pane| {
            self.selected_index(pane)
                .and_then(|index| self.effective_language(index).map(str::to_owned))
        });
        self.theme = theme;
        let mut updated_document = None;
        for pane in Pane::ALL {
            if let Some(index) = self.selected_index(pane) {
                let needs_lexer =
                    old_languages[pane as usize].as_deref() != self.effective_language(index);
                if needs_lexer {
                    if updated_document != Some(index) {
                        self.apply_language_at(index, pane);
                        updated_document = Some(index);
                    }
                } else {
                    self.apply_theme_at(index, pane);
                }
            }
        }
        self.document_map.refresh_styles();
        self.redraw_tab_colors();
        self.apply_edge_guides();
        self.apply_finder_theme();
    }

    fn configure_styles(&mut self) -> io::Result<()> {
        let xml = match &self.theme_source {
            ThemeSource::File(path) => document::load(&PathBuf::from(OsString::from_wide(path)))?.0,
            source => {
                let label = match source {
                    ThemeSource::Bundled(label) => label.as_str(),
                    _ if self.app_theme.dark() => "DarkModeDefault",
                    _ => "Default",
                };
                Theme::bundled()
                    .find_map(|(name, xml)| (name == label).then_some(xml))
                    .ok_or_else(|| {
                        io::Error::new(io::ErrorKind::NotFound, "Unknown bundled theme")
                    })?
                    .to_owned()
            }
        };
        let original = self.theme.clone();
        let previous = self.editor_settings;
        let style_path =
            crate::identity::profile_dir().map(|directory| directory.join("styles.xml"));
        let approval = style_path
            .as_deref()
            .map(|path| {
                std::fs::create_dir_all(path.parent().expect("style file has a profile"))?;
                document::SaveTarget::capture(path)
            })
            .transpose()?;
        let result = style_configurator::show_with_overrides(
            self.window,
            &xml,
            previous.style_overrides,
            self.ui_locale,
            |theme, flags| {
                self.editor_settings.style_overrides = flags;
                self.preview_theme(Some(theme.clone()));
            },
        );
        self.editor_settings = previous;
        let preferences_requested = result.as_ref().is_ok_and(|outcome| outcome.preferences_requested);
        let result = result.and_then(|outcome| {
            let Some(changes) = outcome.changes else {
                return Ok(false);
            };
            let style = changes
                .xml
                .map(|xml| -> io::Result<_> {
                    let theme = Theme::from_xml(&xml)?;
                    let path = style_path.as_ref().ok_or_else(|| {
                        io::Error::new(io::ErrorKind::NotFound, "No profile directory")
                    })?;
                    Ok((path, xml, theme))
                })
                .transpose()?;
            let updated = Settings {
                style_overrides: changes.overrides,
                ..previous
            };
            if updated != previous {
                updated.save(previous)?;
            }
            if let Some((path, xml, theme)) = style {
                let source = ThemeSource::File(path.as_os_str().encode_wide().collect());
                // Publish the selection first: an unwritable selection record
                // must never leave modified style XML behind. A failed atomic
                // XML write retains the old file and restores its selection.
                let persist = (|| -> io::Result<()> {
                    crate::theme_preferences::save(&source)?;
                    if let Err(error) = document::save_bytes(path, xml.as_bytes(), approval.as_ref()) {
                        return match crate::theme_preferences::save(&self.theme_source) {
                            Ok(()) => Err(error),
                            Err(restore) => Err(io::Error::other(format!("{error}. Could not restore theme selection ({restore})"))),
                        };
                    }
                    Ok(())
                })();
                if let Err(error) = persist
                {
                    if updated != previous
                        && let Err(restore) = previous.save(updated)
                    {
                        self.editor_settings = updated;
                        return Err(io::Error::other(format!(
                            "{error}. Could not restore style preferences ({restore})"
                        )));
                    }
                    return Err(error);
                }
                self.theme_source = source;
                self.session_changed = true;
                self.editor_settings = updated;
                self.preview_theme(Some(theme));
            } else {
                self.editor_settings = updated;
                self.preview_theme(original.clone());
            }
            Ok(true)
        });
        if matches!(result, Ok(true)) {
            self.plugin_events
                .borrow_mut()
                .push(PluginEvent::window(NPPN_WORDSTYLESUPDATED, self.tab().id));
        } else {
            self.preview_theme(original);
        }
        result?;
        // Release this dialog's previews and command borrow before opening the
        // other dialog. Repeated switches must not retain nested modal stacks.
        if preferences_requested
            && unsafe { PostMessageW(self.window, WM_COMMAND, preferences::COMMAND.into(), 0) } == 0
        { return Err(io::Error::last_os_error()); }
        Ok(())
    }

    fn load_theme_dialog(&mut self) -> io::Result<()> {
        if let Some(path) = file_dialog(self.window, false, None)?.into_iter().next() {
            let path = std::path::absolute(path)?;
            self.set_theme(
                ThemeSource::File(path.as_os_str().encode_wide().collect()),
                true,
            )?;
        }
        Ok(())
    }

    fn user_language_at(&self, index: usize) -> Option<&UserLanguage> {
        let tab = &self.tabs[index];
        if tab.large_file {
            return None;
        }
        if let Some(name) = tab.user_language.as_deref() {
            return self
                .user_languages
                .iter()
                .find(|language| language.name() == name);
        }
        if tab.language.is_some() {
            return None;
        }
        let path = tab.path.as_deref()?;
        UserLanguage::for_path(&self.user_languages, path, self.app_theme.dark())
    }

    fn default_user_language(&self) -> Option<String> {
        (isize::from(self.editor_settings.new_document.language_id) == UserLanguage::legacy_id())
            .then_some(self.default_user_language.as_deref())
            .flatten()
            .filter(|name| {
                self.user_languages
                    .iter()
                    .any(|language| language.name() == *name)
            })
            .map(str::to_owned)
    }

    fn load_user_language_catalog(&mut self) -> io::Result<()> {
        let Some(directory) = crate::identity::profile_dir() else {
            return Ok(());
        };
        let (catalog, sources) = Catalog::open(&directory)?;
        if let Some(sources) = sources {
            self.replace_user_languages(sources, &[], false)?;
            self.catalog_overrides_session = true;
        }
        self.user_language_catalog = Some(catalog);
        self.update_user_language_menu()
    }

    fn merge_user_languages(&mut self, incoming: Vec<String>, persist: bool) -> io::Result<()> {
        if incoming.is_empty() {
            return Ok(());
        }
        let mut sources = self.user_language_sources.clone();
        for xml in incoming {
            sources.retain(|source| source != &xml);
            sources.push(xml);
        }
        self.replace_user_languages(sources, &[], persist)
    }

    fn replace_user_languages(
        &mut self,
        sources: Vec<String>,
        renamed: &[(String, String)],
        persist: bool,
    ) -> io::Result<()> {
        if sources.iter().map(String::len).sum::<usize>() > MAX_USER_LANGUAGE_BYTES {
            return Err(io::Error::other("User language definitions exceed 4 MiB"));
        }
        let mut languages: Vec<UserLanguage> = Vec::new();
        for source in &sources {
            for language in UserLanguage::from_xml(source)? {
                if let Some(index) = languages
                    .iter()
                    .position(|item| item.name() == language.name())
                {
                    languages[index] = language;
                } else {
                    if languages.len() == MAX_USER_LANGUAGES {
                        return Err(io::Error::other("At most 256 user languages are supported"));
                    }
                    languages.push(language);
                }
            }
        }
        if persist && crate::identity::profile_dir().is_some() {
            let catalog = self.user_language_catalog.as_mut().ok_or_else(|| {
                io::Error::other("The profile's user language catalog is unavailable")
            })?;
            catalog.save(&sources)?;
        }
        for tab in &mut self.tabs {
            if let Some(name) = &mut tab.user_language {
                if let Some((_, replacement)) = renamed.iter().find(|(old, _)| old == name) {
                    name.clone_from(replacement);
                }
                if !languages.iter().any(|language| language.name() == name) {
                    tab.user_language = None;
                }
            }
        }
        self.user_languages = languages;
        self.user_language_sources = sources;
        Ok(())
    }

    fn update_user_language_menu(&self) -> io::Result<()> {
        unsafe {
            for index in (3..GetMenuItemCount(self.user_language_menu)).rev() {
                DeleteMenu(self.user_language_menu, index as u32, MF_BYPOSITION);
            }
        }
        self.append_user_language_items(self.user_language_menu)?;
        unsafe { DrawMenuBar(self.window) };
        Ok(())
    }

    fn append_user_language_items(&self, menu: HMENU) -> io::Result<()> {
        for (index, language) in self.user_languages.iter().enumerate() {
            let label = wide(language.name().replace('&', "&&"));
            if unsafe {
                AppendMenuW(
                    menu,
                    MF_STRING,
                    usize::from(FIRST_USER_LANGUAGE) + index,
                    label.as_ptr(),
                )
            } == 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }

    fn configure_language_menu(&mut self) -> io::Result<()> {
        let previous = self.editor_settings;
        let Some(chosen) = crate::language_menu_editor::show(self.window, previous.language_menu)?
        else {
            return Ok(());
        };
        if chosen == previous.language_menu {
            return Ok(());
        }
        let updated = Settings {
            language_menu: chosen,
            ..previous
        };
        let mut current_layout = previous.language_menu;
        current_layout.compact = self.language_menu_compact;
        let mut next_layout = chosen;
        next_layout.compact = self.language_menu_compact;
        if current_layout == next_layout {
            updated.save(previous)?;
            self.editor_settings = updated;
            return Ok(());
        }

        let (replacement, user_menu) = build_language_menu(self.ui_locale, next_layout)?;
        self.append_user_language_items(user_menu)?;
        install_external_language_menu(replacement.0, self.plugins.external_lexers())?;
        updated.save(previous)?;
        let label = wide(self.ui_locale.main_label("language").unwrap_or("&Language"));
        let bar = self.window_view.menu();
        // On success ModifyMenuW owns the replacement and destroys the old submenu.
        if unsafe {
            ModifyMenuW(
                bar,
                LANGUAGE_MENU_POSITION,
                MF_BYPOSITION | MF_POPUP,
                replacement.0 as usize,
                label.as_ptr(),
            )
        } == 0
        {
            let error = io::Error::last_os_error();
            if let Err(restore) = previous.save(updated) {
                self.editor_settings = updated;
                return Err(io::Error::other(format!(
                    "{error}. Could not restore language menu settings ({restore})"
                )));
            }
            return Err(error);
        }
        replacement.transfer();
        self.user_language_menu = user_menu;
        self.editor_settings = updated;
        if self.ui_locale.rtl {
            localization::set_direction(bar, true)?;
        }
        unsafe { DrawMenuBar(self.window) };
        Ok(())
    }

    fn import_user_language_dialog(&mut self) -> io::Result<()> {
        let Some(path) = file_dialog(self.window, false, None)?.into_iter().next() else {
            return Ok(());
        };
        self.merge_user_languages(vec![udl_manager::read_import(&path)?], true)?;
        self.user_languages_changed()
    }

    fn manage_user_languages(&mut self) -> io::Result<()> {
        let active = self.user_language_at(self.active).map(|language| language.name().to_owned());
        let sources = self.user_language_sources.clone();
        let result = udl_manager::show(self.window, &sources, active.as_deref(), |language| {
            for pane in Pane::ALL {
                if let Some(index) = self.selected_index(pane) {
                    if let Some(language) = language
                        && !self.tabs[index].large_file
                        && self.tabs[index].raw_mode.is_none()
                    {
                        self.controls(pane).editor.set_user_language_with_overrides(
                            language,
                            self.tabs[index].id as i32,
                            self.editor_colors(),
                            self.editor_settings.style_overrides,
                        );
                    } else {
                        self.apply_language_at(index, pane);
                    }
                }
            }
        });
        // Preview only changes styling, never document text, language identity
        // or saved definitions. Restore both panes even if persistence fails.
        for pane in Pane::ALL {
            if let Some(index) = self.selected_index(pane) {
                self.apply_language_at(index, pane);
            }
        }
        let Some(changes) = result?
        else {
            return Ok(());
        };
        self.replace_user_languages(changes.sources, &changes.renamed, true)?;
        self.user_languages_changed()
    }

    fn user_languages_changed(&mut self) -> io::Result<()> {
        self.session_changed = true;
        self.update_user_language_menu()?;
        let mut last = None;
        for pane in Pane::ALL {
            if let Some(index) = self.selected_index(pane)
                && last != Some(index)
            {
                self.apply_language_at(index, pane);
                last = Some(index);
            }
        }
        self.schedule_function_list();
        Ok(())
    }

    fn add_tab(
        &mut self,
        content: TabContent,
        text: &str,
        pane: Pane,
        reuse_empty: bool,
    ) -> io::Result<()> {
        self.add_tab_with_document(content, text, pane, reuse_empty, None, false)
    }

    fn add_tab_with_document(
        &mut self,
        content: TabContent,
        text: &str,
        pane: Pane,
        reuse_empty: bool,
        prepared: Option<OwnedDocument>,
        opening_file: bool,
    ) -> io::Result<()> {
        let raw_recovery = content.raw_recovery;
        let empty = reuse_empty
            && self.tabs.len() == 1
            && !self.tab().visible_in(self.active_pane.other())
            && self.tab().path.is_none()
            && self.tab().untitled_name.is_none()
            && !self.tab().pending_save
            && self.active_editor().is_empty()
            && !self.active_editor().is_modified();
        let policy = self.editor_settings.large_files;
        let size = content.stamp.map_or_else(
            || {
                raw_recovery
                    .as_ref()
                    .map_or(text.len(), |raw| raw.bytes.len()) as u64
            },
            FileStamp::length,
        );
        let large_file = policy.restricted(size);
        let old_document = empty.then(|| self.tab().document);
        let id = if empty {
            self.tab().id
        } else {
            self.next_tab_id
        };
        let preloaded = prepared.is_some();
        let document = if let Some(prepared) = prepared {
            DocumentRef::from_loader(prepared)
        } else if large_file {
            self.worker.create_unstyled_document()?
        } else if let Some(document) = old_document {
            document
        } else {
            self.worker.create_document()?
        };
        let mut views = [None; 2];
        views[pane as usize] = Some(content.view);
        let mut folded_lines = [Vec::new(), Vec::new()];
        folded_lines[pane as usize] = content.folded_lines;
        let untitled_number = if content.path.is_none() && content.untitled_name.is_none() {
            self.next_untitled_number(content.untitled_number, empty.then_some(self.active))
        } else {
            0
        };
        let tab = Tab {
            id,
            document,
            path: content.path,
            untitled_name: content.untitled_name,
            untitled_caption: None,
            untitled_number,
            untitled_prefix: self.ui_locale.untitled_prefix,
            tab_color: content.tab_color,
            encoding: content.encoding,
            encoding_provenance: content.encoding_provenance,
            raw_mode: raw_recovery.as_ref().map(|raw| raw.mode),
            plugin_mode: raw_recovery.as_ref().map(|raw| raw.mode),
            views,
            folded_lines,
            pending_save: content.pending_save,
            modified: content.pending_save,
            stamp: content.stamp,
            large_file,
            language: content.language,
            language_hint: (!policy.at_threshold(size))
                .then(|| Editor::content_language_hint(text, content.encoding))
                .flatten(),
            user_language: content.user_language,
            pinned: content.pinned,
            read_only: content.read_only || self.read_only_on_open,
            rtl: content.rtl,
            preview: false,
            preview_full: false,
            preview_edit: false,
            monitoring: false,
            observed_stamp: None,
            unavailable_bookmarks: content.unavailable_bookmarks,
            recovery_name: content.locked.as_ref().and_then(|locked| locked.recovery.clone()),
            protection: content.protection,
            locked: content.locked,
        };

        if large_file && policy.deactivate_word_wrap {
            let active = self.active_editor().hwnd();
            if self
                .character_display
                .enabled(view_settings::WORD_WRAP, active)
            {
                self.prepare_unwrap();
                self.character_display.toggle(
                    view_settings::WORD_WRAP,
                    active,
                    self.editor_handles(),
                );
                self.check_view_command(view_settings::WORD_WRAP, false);
                let _ = self.remember_word_wrap(false);
            }
        }
        let default_eol = self.editor_settings.new_document.newline as usize;
        let populate = |worker: &Editor| {
            if preloaded {
                return;
            }
            macros::without_recording(|| {
                if let Some(raw) = &raw_recovery {
                    worker.set_plugin_bytes(&raw.bytes, false);
                } else {
                    worker.set_text_with_default_eol(text, default_eol);
                }
            })
        };
        if empty {
            let old = self.active_pane;
            if pane != old {
                if let Err(error) = tab_item(
                    self.controls(pane).tabs,
                    LVM_INSERTITEMW,
                    0,
                    &tab,
                    self.editor_settings.tab_label_limit,
                ) {
                    if old_document != Some(document) {
                        self.worker.release_document(document);
                    }
                    return Err(error);
                }
                if let Err(error) = tab_drag::delete_item(self.controls(old).tabs, 0, self.tab().id)
                {
                    let _ = tab_drag::delete_item(self.controls(pane).tabs, 0, tab.id);
                    if old_document != Some(document) {
                        self.worker.release_document(document);
                    }
                    return Err(error);
                }
                self.clear_pane(old);
                self.pane_order[old as usize].clear();
                self.pane_order[pane as usize].push(self.active);
            }
            self.tabs[self.active] = tab;
            self.active_pane = pane;
            self.worker.attach_document(document);
            populate(&self.worker);
            if let Some(mode) = content.eol_mode {
                self.worker.set_eol_mode(mode.into());
            }
            change_history::reset_document(&self.worker);
            let tab = self.tab();
            self.worker.set_read_only(tab.effective_read_only());
            if opening_file {
                self.before_file_notice(NPPN_FILEBEFOREOPEN, Some(self.active));
            }
            self.show_active();
            if let Some(previous) = old_document.filter(|&previous| previous != document) {
                self.worker.release_document(previous);
            }
            return Ok(());
        }

        let position = if tab.pinned {
            self.indices_in(pane)
                .take_while(|&index| self.tabs[index].pinned)
                .count()
        } else {
            self.pane_order[pane as usize].len()
        };
        if let Err(error) = tab_item(
            self.controls(pane).tabs,
            LVM_INSERTITEMW,
            position,
            &tab,
            self.editor_settings.tab_label_limit,
        ) {
            self.worker.release_document(document);
            return Err(error);
        }
        self.next_tab_id += 1;
        self.worker.attach_document(document);
        populate(&self.worker);
        if let Some(mode) = content.eol_mode {
            self.worker.set_eol_mode(mode.into());
        }
        change_history::reset_document(&self.worker);
        self.worker.set_read_only(tab.effective_read_only());
        self.tabs.push(tab);
        let index = self.tabs.len() - 1;
        self.pane_order[pane as usize].insert(position, index);
        self.reserve_untitled_name(index);
        if opening_file {
            self.before_file_notice(NPPN_FILEBEFOREOPEN, Some(index));
        }
        self.display(index, pane);
        self.layout();
        self.activate_in(index, pane);
        Ok(())
    }

    fn clear_pane(&mut self, pane: Pane) {
        self.clear_comparison();
        let controls = &mut self.panes[pane as usize];
        controls.selected = None;
        controls.editor.detach_document();
    }

    fn control_notification(&mut self, notification: &NMHDR, lparam: LPARAM) -> bool {
        // One click toggles word wrap: the part shows a state, like a switch.
        if notification.hwndFrom == self.status.hwnd()
            && notification.code == NM_CLICK
            && unsafe { &*(lparam as *const NMMOUSE) }.dwItemSpec == status_bar::WORD_WRAP
        {
            self.command(view_settings::WORD_WRAP);
            return false;
        }
        if notification.hwndFrom == self.status.hwnd() && notification.code == NM_DBLCLK {
            let event = unsafe { &*(lparam as *const NMMOUSE) };
            match event.dwItemSpec {
                status_bar::DOCUMENT_SIZE => self.command(document_info::SUMMARY),
                status_bar::CARET_POSITION => self.command(navigation::GO_TO_LINE),
                status_bar::DOCUMENT_TYPE => {
                    let menu = unsafe { GetSubMenu(self.window_view.menu(), 5) };
                    if !menu.is_null() {
                        let mut cursor = POINT::default();
                        if unsafe { GetCursorPos(&mut cursor) } != 0 {
                            translate_menu(menu);
                            let command = unsafe {
                                TrackPopupMenu(
                                    menu,
                                    TPM_RETURNCMD | TPM_NONOTIFY,
                                    cursor.x,
                                    cursor.y,
                                    0,
                                    self.window,
                                    null(),
                                )
                            };
                            if command != 0 {
                                self.command(command as u16);
                            }
                        }
                    }
                }
                _ => {}
            }
            return false;
        }
        if notification.hwndFrom == self.document_list.hwnd() {
            match unsafe { self.document_list.notification(notification.code, lparam) } {
                Some(document_list::Action::Activate(key)) => {
                    if let Some(index) = self
                        .tabs
                        .iter()
                        .position(|tab| tab.id == key.id && tab.visible_in(key.pane))
                    {
                        self.activate_in(index, key.pane);
                        unsafe { SetFocus(self.active_editor().hwnd()) };
                    }
                }
                Some(document_list::Action::New) => {
                    if let Err(error) = self.new_tab() {
                        show_error(self.window, "Could not create a document", &error);
                    }
                }
                Some(document_list::Action::Sort(column)) => {
                    self.document_list.sort_by(column);
                    self.refresh_document_list();
                }
                Some(document_list::Action::Context(clicked)) => {
                    if let Some(key) = clicked
                        && let Some(index) = self
                            .tabs
                            .iter()
                            .position(|tab| tab.id == key.id && tab.visible_in(key.pane))
                    {
                        self.activate_in(index, key.pane);
                    }
                    if let Err(error) = self.show_document_list_context() {
                        show_error(
                            self.window,
                            "Could not complete the document list command",
                            &error,
                        );
                    }
                }
                None => {}
            }
            return false;
        }
        if let Some(panels) = &self.builtin_panels {
            match panels.handle_notify(notification) {
                Ok(true) => return false, Ok(false) => {},
                Err(error) => { show_error(self.window,"Could not change panel selection",&error); return false; }
            }
        }
        if notification.hwndFrom == self.workspace.hwnd() {
            match self.workspace.virtual_notification(notification.code,lparam) {
                Ok(true) => return false, Ok(false) => {},
                Err(error) => { show_error(self.window,"Could not edit workspace items",&error); return false; }
            }
            let result = match notification.code {
                TVN_ITEMEXPANDEDW => {
                    self.session_changed = true;
                    Ok(())
                }
                TVN_ITEMEXPANDINGW => {
                    let event = unsafe { &*(lparam as *const NMTREEVIEWW) };
                    if event.action & TVE_EXPAND != 0 {
                        self.workspace.expand_item(event.itemNew.hItem)
                    } else {
                        Ok(())
                    }
                }
                NM_DBLCLK | NM_RETURN => self.workspace.selected_file().and_then(|path| {
                    if let Some(path) = path {
                        self.open(path)?;
                        unsafe { SetFocus(self.active_editor().hwnd()) };
                    } else if notification.code == NM_RETURN {
                        self.session_changed |= self.workspace.toggle_selected_directory()?;
                    }
                    Ok(())
                }),
                TVN_KEYDOWN => {
                    let key = unsafe { (*(lparam as *const NMTVKEYDOWN)).wVKey };
                    if key == VK_DELETE {
                        self.session_changed |= self.workspace.remove_selected_root();
                        Ok(())
                    } else if unsafe { GetKeyState(VK_CONTROL.into()) } < 0 && matches!(key, VK_UP | VK_DOWN) {
                        self.workspace.move_selected_root(if key == VK_UP { -1 } else { 1 })
                            .map(|changed| self.session_changed |= changed)
                    } else {
                        Ok(())
                    }
                }
                _ => Ok(()),
            };
            if let Err(error) = result {
                show_error(self.window, "Workspace operation failed", &error);
            }
            return false;
        }
        if notification.hwndFrom == self.function_list.hwnd()
            && matches!(notification.code, NM_DBLCLK | NM_RETURN)
        {
            if let Some(position) = self.function_list.selected_position() {
                self.active_editor().go_to_startup_position(position);
                unsafe { SetFocus(self.active_editor().hwnd()) };
            }
            return false;
        }
        for pane in Pane::ALL {
            let controls = self.controls(pane);
            if notification.hwndFrom == controls.tabs && notification.code == tab_drag::HOVER_NOTIFY {
                let hover = unsafe { &*(lparam as *const tab_drag::ClickNotification) };
                if hover.index == tab_drag::EMPTY_STRIP {
                    preferences::extra::preview::hide();
                } else if let Some(index) = self.indices_in(pane).nth(hover.index) {
                    self.worker.attach_document(self.tabs[index].document);
                    let raw = unsafe { SendMessageW(self.worker.hwnd(), 2357, 0, 0) };
                    let mut point = POINT::default();
                    unsafe { GetCursorPos(&mut point); }
                    preferences::extra::preview::show(self.window, controls.editor.hwnd(), raw, 0, point);
                }
                return false;
            }
            if notification.hwndFrom == controls.tabs
                && matches!(
                    notification.code,
                    tab_drag::CLICK_NOTIFY | tab_drag::PIN_NOTIFY
                )
            {
                if self.closing {
                    return false;
                }
                let click = unsafe { &*(lparam as *const tab_drag::ClickNotification) };
                let result = if click.index == tab_drag::EMPTY_STRIP {
                    if let Some(index) = self.selected_index(pane) {
                        self.activate_in(index, pane);
                        self.new_tab()
                    } else {
                        Ok(())
                    }
                } else {
                    let index = self.indices_in(pane).nth(click.index);
                    match index {
                        Some(index) if notification.code == tab_drag::PIN_NOTIFY => {
                            self.toggle_tab_pin(index)
                        }
                        Some(index) => self.close_matching(vec![index], Some(pane)),
                        None => Ok(()),
                    }
                };
                if let Err(error) = result {
                    show_error(self.window, "Could not change the tabs", &error);
                }
                return false;
            }
            if notification.hwndFrom == controls.tabs
                && notification.code == tab_drag::REORDER_NOTIFY
            {
                let order = unsafe { &*(lparam as *const tab_drag::ReorderNotification) };
                if let Err(error) = self.reorder_tab(pane, order.from, order.to) {
                    show_error(self.window, "Could not reorder the tabs", &error);
                }
                return false;
            }
            if notification.hwndFrom == controls.tabs && notification.code == NM_RCLICK {
                let click = unsafe { &*(lparam as *const NMITEMACTIVATE) };
                if let Ok(local) = usize::try_from(click.iItem)
                    && let Err(error) = self.show_tab_context(pane, local, click.ptAction)
                {
                    show_error(self.window, "Could not show the tab menu", &error);
                }
                return false;
            }
            if notification.hwndFrom == controls.tabs
                && matches!(
                    notification.code,
                    LVN_ITEMCHANGED | tab_drag::SELECT_NOTIFY | NM_RETURN
                )
            {
                let keyboard = notification.code == LVN_ITEMCHANGED;
                let position = match notification.code {
                    LVN_ITEMCHANGED => {
                        let change = unsafe { &*(lparam as *const NMLISTVIEW) };
                        if (change.uNewState & !change.uOldState & LVIS_SELECTED) == 0 {
                            return false;
                        }
                        usize::try_from(change.iItem).ok()
                    }
                    tab_drag::SELECT_NOTIFY => {
                        Some(unsafe { (*(lparam as *const tab_drag::ClickNotification)).index })
                    }
                    _ => tab_drag::selected(controls.tabs),
                };
                if let Some(index) =
                    position.and_then(|position| self.indices_in(pane).nth(position))
                {
                    if self.comparison_view.is_some() {
                        let id = self.tabs[index].id;
                        if let Err(error) = self.close_comparison_view() {
                            show_error(self.window, "Could not close the comparison", &error);
                            return false;
                        }
                        if let Some(index) = self.tabs.iter().position(|tab| tab.id == id) {
                            self.activate(index);
                        }
                    } else {
                        self.activate_in(index, pane);
                    }
                    unsafe {
                        SetFocus(if keyboard {
                            self.controls(pane).tabs
                        } else {
                            self.active_editor().hwnd()
                        })
                    };
                }
                return false;
            }
            if notification.hwndFrom == controls.editor.hwnd() {
                if notification.code == SCN_PAINTED {
                    controls.editor.restore_view_after_paint();
                    controls.scrollbars.update();
                    return true;
                }
                if notification.code == url_links::SCN_DOUBLECLICK {
                    let event = unsafe { &*(lparam as *const ScNotification) };
                    let delimiter = event.modifiers == 2
                        && preferences::extra::delimiter::select_position(controls.editor.hwnd(), event.position);
                    if !delimiter && let Err(error) = url_links::activate(
                        self.window,
                        &controls.editor,
                        event.position,
                        event.modifiers,
                        self.selected_index(pane)
                            .map_or(url_links::Mode::Off, |index| self.url_mode_at(index)),
                        &self.url_schemes,
                    ) {
                        show_error(self.window, "Could not open the link", &error);
                    }
                }
                if notification.code == SCN_MARGINCLICK {
                    let event = unsafe { &*(lparam as *const ScNotification) };
                    if navigation::margin_click(
                        controls.editor.hwnd(),
                        event.margin,
                        event.position,
                    ) || (event.margin == folding::FOLD_MARGIN
                        && folding::margin_click(&controls.editor, event.position, event.modifiers))
                        || change_history::margin_click(
                            &controls.editor,
                            event.margin,
                            event.position,
                            event.modifiers,
                        )
                    {
                        self.save_view(pane);
                        self.session_changed = true;
                    }
                }
                if let Some(index) = self.selected_index(pane) {
                    if matches!(
                        notification.code,
                        completion::SCN_CHARADDED | completion::SCN_CALLTIPCLICK
                    ) && self.completion_allowed(index)
                    {
                        let event =
                            unsafe { &*(lparam as *const completion::CompletionNotification) };
                        let language = self.language_type(index);
                        let name = self.completion_language_name(index);
                        self.completion
                            .set_custom_language(language, name.as_deref());
                        let editor = &self.panes[pane as usize].editor;
                        if notification.code == completion::SCN_CHARADDED {
                            if let Some(character) =
                                u32::try_from(event.ch).ok().and_then(char::from_u32)
                            {
                                let _ = self.completion.char_added(
                                    editor,
                                    language,
                                    character,
                                    self.editor_settings.completion(),
                                );
                            }
                        } else if matches!(event.position, 1 | 2) {
                            let _ = self.completion.cycle_call_tip(
                                editor,
                                language,
                                if event.position == 1 { -1 } else { 1 },
                            );
                        }
                    }
                    match notification.code {
                        SCN_FOCUSIN if index != self.active || pane != self.active_pane => {
                            self.active = index;
                            self.active_pane = pane;
                            self.announce_active();
                        }
                        SCN_UPDATEUI | SCN_SAVEPOINTLEFT | SCN_SAVEPOINTREACHED | SCN_ZOOM => {
                            if notification.code == SCN_ZOOM {
                                self.sync_zoom_from(pane);
                            }
                            if notification.code == SCN_UPDATEUI
                                && self.panes.iter().all(|pane| pane.selected.is_some())
                                && !self.window_view.distraction_free()
                            {
                                let event = unsafe { &*(lparam as *const ScNotification) };
                                let editors = self.editor_handles();
                                let mut flags = event.updated;
                                if self.compare.sync_scroll(
                                    pane as usize,
                                    editors,
                                    pane == self.active_pane && flags & 4 != 0,
                                ) {
                                    flags &= !4; // Vertical scroll is aligned by the comparison.
                                }
                                self.scroll_sync.update(pane, editors, flags);
                            }
                            if index == self.active {
                                if notification.code == SCN_UPDATEUI
                                    && pane == self.active_pane
                                    && self.show_function_list
                                {
                                    self.function_list
                                        .mark_current(self.tabs[index].id, notification.hwndFrom);
                                }
                                if pane != self.active_pane {
                                    self.controls(pane).editor.refresh_line_number_margin();
                                }
                                self.refresh(false);
                            } else {
                                self.refresh_tab(index, pane, false);
                            }
                        }
                        _ => {}
                    }
                    if matches!(notification.code, SCN_MODIFIED | SCN_UPDATEUI) {
                        self.session_changed = true;
                    }
                    if notification.code == SCN_UPDATEUI && pane == self.active_pane {
                        crate::preferences::extra::highlighting::update(
                            self.active_editor().hwnd(), self.controls(pane.other()).editor.hwnd(),
                            self.tabs[index].large_file, self.search.preference_find_flags());
                    }
                    if index == self.active && notification.code == SCN_MODIFIED {
                        self.schedule_function_list();
                    }
                    let preview_changed = match notification.code {
                        SCN_MODIFIED => {
                            let event = unsafe { &*(lparam as *const ScNotification) };
                            event.modification_type & 3 != 0 // insert or delete text
                        }
                        SCN_UPDATEUI => {
                            let event = unsafe { &*(lparam as *const ScNotification) };
                            event.updated & 4 != 0 // vertical scroll
                        }
                        _ => false,
                    };
                    if preview_changed {
                        if notification.code == SCN_MODIFIED
                            && self.update_untitled_caption(index, Some(pane))
                        {
                            let modified = self.controls(pane).editor.is_modified()
                                || self.tabs[index].pending_save;
                            self.update_tab_label(index, modified);
                        }
                        self.schedule_urls();
                        if index == self.active && pane == self.active_pane {
                            self.search.schedule_preview();
                        }
                    }
                    if self.show_document_map
                        && index == self.active
                        && pane == self.active_pane
                        && matches!(notification.code, SCN_UPDATEUI | SCN_MODIFIED | SCN_ZOOM)
                    {
                        self.document_map.sync(notification.hwndFrom);
                    }
                }
                return true;
            }
        }
        false
    }
    fn open(&mut self, path: PathBuf) -> io::Result<()> {
        let path = std::path::absolute(path)?;
        self.change_recent(|recent| recent.remove(&path));
        if let Some(index) = self.index_for_path(&path) {
            if self.tabs[index].unavailable_bookmarks.is_some() {
                self.reload_tab(index, None, false, false)?;
            }
            self.activate(index);
            return Ok(());
        }
        self.before_file_notice(NPPN_FILEBEFORELOAD, None);
        let result = self.load_new_file(path);
        if result.is_err() {
            self.plugin_events
                .borrow_mut()
                .push(PluginEvent::window(NPPN_FILELOADFAILED, 0));
        }
        result
    }

    fn before_file_notice(&self, code: u32, index: Option<usize>) {
        if self.plugins.is_empty() {
            return;
        }
        let tab = index.map(|index| &self.tabs[index]);
        let id = tab.map_or(0, |tab| tab.id);
        let current = self.tab().id;
        let path = |tab: &Tab| tab.path.as_deref().map_or_else(|| wide(tab.name()), wide);
        let notice = FileNotice {
            window: self.window,
            id,
            path: tab.map_or_else(Vec::new, path),
            current,
            pane: self.active_pane,
            current_index: self.local_index(self.active, self.active_pane),
            current_language: self.language_type(self.active),
            current_path: path(self.tab()),
            other_paths: self
                .tabs
                .iter()
                .filter(|tab| tab.id != current && tab.id != id)
                .map(|tab| {
                    let path = tab.path.as_deref().map_or_else(
                        || OsString::from(tab.name()),
                        |path| path.as_os_str().to_owned(),
                    );
                    (tab.id, path)
                })
                .collect(),
        };
        // These callbacks run during an App mutation. Provide the relevant
        // buffer identity and path without lending out the in-progress state.
        FILE_NOTICE.with(|slot| {
            let previous = slot.replace(Some(notice));
            self.plugins.notify(self.window, code, id);
            slot.replace(previous);
        });
    }

    fn load_new_file(&mut self, path: PathBuf) -> io::Result<()> {
        match self.read_file_contents(&path, None)? {
            None => Ok(()),
            Some((FileContents::Prepared(loaded), protection)) => self.open_loaded_path(
                path,
                &loaded.language_sample,
                loaded.encoding,
                Some(loaded.stamp),
                Some(loaded.document),
                protection,
            ),
            Some((FileContents::Text(text, encoding, stamp), protection)) => {
                self.open_loaded_path(path, &text, encoding, stamp, None, protection)
            }
        }
    }

    /// Reads a file for a tab: a long one on another thread, with a dialog when it takes a
    /// while, so that the window keeps answering. None when the user stopped it.
    fn read_file_contents(
        &self,
        path: &Path,
        known: Option<ReopenEncoding>,
    ) -> io::Result<Option<(FileContents, Option<encrypted_file::Key>)>> {
        // A file that cannot be read here fails below with its usual message.
        if let Ok(Some(header)) = encrypted_file::header_of(path) {
            let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
            return Ok(self
                .read_protected(path, &name, header, None, known)?
                .map(|(contents, key)| (contents, Some(key))));
        }
        self.read_plain_contents(path, known)
            .map(|contents| contents.map(|contents| (contents, None)))
    }

    fn read_plain_contents(
        &self,
        path: &Path,
        known: Option<ReopenEncoding>,
    ) -> io::Result<Option<FileContents>> {
        let (policy, defaults, detect) = (
            self.editor_settings.large_files,
            self.editor_settings.new_document,
            self.editor_settings.detect_encoding,
        );
        let long = std::fs::metadata(path)
            .is_ok_and(|metadata| metadata.len() >= large_utf8_loader::BACKGROUND_BYTES);
        if !long {
            let progress = large_utf8_loader::Progress::default();
            return read_contents(path, known, policy, defaults, detect, &progress).map(Some);
        }
        let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
        let path = path.to_path_buf();
        file_load::run(self.window, &name, move |progress| {
            read_contents(&path, known, policy, defaults, detect, progress)
        })?
        .transpose()
    }

    /// Reads the protected file at `path`, which starts with `header`. `key` opens it when
    /// it was made with it; otherwise the password is asked for until it is right. Always
    /// on another thread: deriving the key alone takes a moment. None when the user stopped.
    fn read_protected(
        &self,
        path: &Path,
        name: &str,
        header: encrypted_file::Header,
        key: Option<&encrypted_file::Key>,
        known: Option<ReopenEncoding>,
    ) -> io::Result<Option<(FileContents, encrypted_file::Key)>> {
        let (policy, defaults, detect) = (
            self.editor_settings.large_files,
            self.editor_settings.new_document,
            self.editor_settings.detect_encoding,
        );
        let mut key = key.filter(|key| key.fits(&header)).cloned();
        let mut message = None;
        loop {
            let password = match key {
                Some(_) => None,
                None => match password_prompt::ask(self.window, name, message)? {
                    Some(password) => Some(password),
                    None => return Ok(None),
                },
            };
            let given = key.take();
            let source = path.to_path_buf();
            let result = file_load::run(self.window, name, move |progress| {
                let key = match (given, password) {
                    (Some(key), _) => key,
                    (None, Some(password)) => {
                        encrypted_file::Key::for_header(password.as_str(), &header)?
                    }
                    (None, None) => unreachable!("a key or a password"),
                };
                read_protected_contents(&source, &key, known, policy, defaults, detect, progress)
                    .map(|contents| (contents, key))
            })?;
            match result {
                None => return Ok(None),
                Some(Err(error)) if encrypted_file::is_wrong_password(&error) => {
                    message = Some("The password is not correct. Try again.");
                }
                Some(result) => return result.map(Some),
            }
        }
    }

    fn open_loaded_path(
        &mut self,
        path: PathBuf,
        text: &str,
        encoding: Encoding,
        stamp: Option<FileStamp>,
        prepared: Option<OwnedDocument>,
        protection: Option<encrypted_file::Key>,
    ) -> io::Result<()> {
        self.add_tab_with_document(
            TabContent {
                path: Some(path.clone()),
                untitled_name: None,
                untitled_number: None,
                tab_color: None,
                eol_mode: None,
                encoding,
                encoding_provenance: Default::default(),
                raw_recovery: None,
                view: ViewState::default(),
                folded_lines: Vec::new(),
                pending_save: false,
                stamp,
                language: None,
                user_language: None,
                pinned: false,
                read_only: false,
                rtl: false,
                unavailable_bookmarks: None,
                protection,
                locked: None,
            },
            text,
            self.active_pane,
            true,
            prepared,
            true,
        )?;
        self.plugin_events
            .borrow_mut()
            .push(PluginEvent::window(NPPN_FILEOPENED, self.tab().id));
        self.change_recent(|recent| recent.remove(&path));
        Ok(())
    }

    fn change_recent(&mut self, change: impl FnOnce(&mut RecentFiles) -> bool) {
        if let Some(recent) = &mut self.recent
            && change(recent)
        {
            let _ = recent.save(); // The journal remains pending after a transient lock conflict.
            self.refresh_recent_menu();
        }
    }

    fn refresh_recent_menu(&self) {
        let menu = self.recent_menu;
        let recent = self.recent.as_ref();
        let limit = recent.map_or(0, RecentFiles::limit);
        unsafe {
            // Preserve the separator, the three actions and the limit submenu.
            while GetMenuItemCount(menu) > 5 {
                if DeleteMenu(menu, 0, MF_BYPOSITION) == 0 {
                    break;
                }
            }
            if let Some(recent) = recent {
                for (index, path) in recent.paths().iter().enumerate() {
                    let label = wide(recent.menu_label(index, path));
                    InsertMenuW(
                        menu,
                        index as u32,
                        MF_BYPOSITION | MF_STRING,
                        usize::from(RECENT_PATH_START) + index,
                        label.as_ptr(),
                    );
                }
            }
            let flags = if recent.is_none_or(|recent| recent.paths().is_empty()) {
                MF_GRAYED
            } else {
                MF_ENABLED
            };
            for id in [RECENT_OPEN_ALL, RECENT_CLEAR] {
                EnableMenuItem(menu, id.into(), MF_BYCOMMAND | flags);
            }
            for (offset, &value) in RECENT_LIMITS.iter().enumerate() {
                let flags = if value == limit {
                    MF_CHECKED
                } else {
                    MF_UNCHECKED
                };
                CheckMenuItem(
                    menu,
                    u32::from(RECENT_LIMIT_START) + offset as u32,
                    MF_BYCOMMAND | flags,
                );
            }
            let flags = if RECENT_LIMITS.contains(&limit) {
                MF_UNCHECKED
            } else {
                MF_CHECKED
            };
            CheckMenuItem(menu, RECENT_LIMIT_CUSTOM.into(), MF_BYCOMMAND | flags);
            if let Err(error) = self.recent_menu_layout.apply(
                GetSubMenu(self.window_view.menu(), 0), menu,
                preferences::extra::with_current(|settings| settings.recent_in_submenu),
            ) {
                eprintln!("Could not update recent file menu placement: {error}");
            }
            crate::dark_mode::style_menu(GetSubMenu(self.window_view.menu(),0),&self.app_theme);
            // Unless Recent Files is a submenu, the popup is detached from the File menu
            // (the sidebar's Recent Files button still opens it) and needs its own colours.
            crate::dark_mode::style_menu(menu,&self.app_theme);
            DrawMenuBar(self.window);
        }
    }

    fn choose_recent_limit(&mut self) -> io::Result<()> {
        let Some(recent) = self.recent.as_ref() else {
            return Ok(());
        };
        let initial = recent.limit().to_string();
        let Some(crate::prompt::InputValue::Text(value)) = crate::prompt::prompt(
            self.window,
            "Recent File History Limit",
            "Enter a limit from 0 to 30. Zero disables history.",
            crate::prompt::Input::Text {
                initial: &initial,
                numeric: true,
            },
        )?
        else {
            return Ok(());
        };
        let limit = value
            .trim()
            .parse::<usize>()
            .ok()
            .filter(|&value| value <= recent::MAX_LIMIT)
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "Enter a limit from 0 to 30")
            })?;
        self.change_recent(|recent| recent.set_limit(limit));
        Ok(())
    }

    fn refresh_run_menu(&self) {
        let menu = self.run_menu;
        let mut folders = std::collections::BTreeMap::new();
        unsafe {
            while GetMenuItemCount(menu) > 3 {
                if DeleteMenu(menu, 3, MF_BYPOSITION) == 0 {
                    break;
                }
            }
            for (id, label, folder) in self.run_commands.menu_items() {
                let label = wide(label);
                let target = folder.map_or(menu, |folder| {
                    *folders.entry(folder).or_insert_with(|| {
                        let popup = crate::dark_mode::create_popup_menu();
                        if popup.is_null() {
                            return menu;
                        }
                        let caption = wide(folder.replace('&', "&&"));
                        if AppendMenuW(menu, MF_POPUP, popup as usize, caption.as_ptr()) == 0 {
                            DestroyMenu(popup);
                            menu
                        } else {
                            popup
                        }
                    })
                });
                AppendMenuW(target, MF_STRING, usize::from(id), label.as_ptr());
            }
            DrawMenuBar(self.window);
        }
    }

    fn index_for_path(&self, path: &Path) -> Option<usize> {
        self.tabs
            .iter()
            .position(|tab| tab.path.as_deref() == Some(path))
            .or_else(|| {
                let canonical = std::fs::canonicalize(path).ok()?;
                self.tabs.iter().position(|tab| {
                    tab.path
                        .as_ref()
                        .and_then(|path| std::fs::canonicalize(path).ok())
                        .as_ref()
                        == Some(&canonical)
                })
            })
    }

    fn reload(&mut self, encoding: Option<Encoding>) -> io::Result<()> {
        self.reload_tab(self.active, encoding, true, false)
            .map(|_| ())
    }

    fn reload_tab(
        &mut self,
        index: usize,
        encoding: Option<Encoding>,
        alert: bool,
        to_end: bool,
    ) -> io::Result<bool> {
        // A changed file updates the preview; only the user's own edits bring the source back.
        self.preview_source.set(None);
        if self.tabs[index].locked.is_some() {
            return self.unlock_tab(index);
        }
        let Some(path) = self.tabs[index].path.clone() else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Save the document before reopening it",
            ));
        };
        if alert && (self.tabs[index].modified || self.tabs[index].pending_save) {
            self.activate(index);
            let prompt = wide(format!(
                "Reload {} from disk and discard its unsaved changes?",
                self.tab().display_name()
            ));
            if unsafe {
                crate::confirmation::message_box(
                    self.window,
                    prompt.as_ptr(),
                    w!("Reload"),
                    MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
                )
            } != IDYES {
                return Ok(false);
            }
        }
        let unavailable = self.tabs[index].unavailable_bookmarks.is_some();
        if unavailable && session_xml::placeholder_metadata(&path)?.is_none() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "File is still unavailable",
            ));
        }
        let requested = encoding.map(ReopenEncoding::Exact).or_else(|| {
            self.tabs[index].encoding_provenance.reopen.map(ReopenEncoding::Remembered)
        });
        // A protected file opens with the key the tab has, or asks for its password when
        // it was protected again with another one. One that is no longer protected is not.
        let header = encrypted_file::header_of(&path).ok().flatten();
        let contents = if let Some(header) = header {
            let key = self.tabs[index].protection.clone();
            let name = self.tabs[index].display_name();
            let Some((contents, key)) =
                self.read_protected(&path, &name, header, key.as_ref(), requested)?
            else {
                return Ok(false);
            };
            self.tabs[index].protection = Some(key);
            contents
        } else {
            let (text, actual, stamp) = read_tab_file(
                &path,
                requested,
                self.editor_settings.new_document,
                self.editor_settings.detect_encoding,
            )?;
            self.tabs[index].protection = None;
            FileContents::Text(text, actual, stamp)
        };
        let provenance = &mut self.tabs[index].encoding_provenance;
        provenance.reopen = encoding.or(provenance.reopen);
        provenance.pending_conversion = false;
        match contents {
            FileContents::Text(text, actual, stamp) => {
                self.replace_tab_contents(index, &text, actual, stamp, false, to_end && !unavailable);
            }
            FileContents::Prepared(loaded) => {
                let stamp = Some(loaded.stamp);
                self.replace_tab_document(index, loaded, stamp, false);
            }
        }
        Ok(true)
    }

    /// `replace_tab_contents` with a document filled on another thread.
    fn replace_tab_document(
        &mut self,
        index: usize,
        loaded: large_utf8_loader::Loaded,
        stamp: Option<FileStamp>,
        pending_save: bool,
    ) {
        for pane in Pane::ALL {
            if self.selected_index(pane) == Some(index) {
                self.save_view(pane);
            }
        }
        let document = DocumentRef::from_loader(loaded.document);
        let previous = std::mem::replace(&mut self.tabs[index].document, document);
        self.worker.attach_document(document);
        self.worker.release_document(previous);
        change_history::reset_document(&self.worker);
        let policy = self.editor_settings.large_files;
        let size = stamp.map_or(self.worker.len() as u64, FileStamp::length);
        let tab = &mut self.tabs[index];
        tab.encoding = loaded.encoding;
        tab.raw_mode = None;
        tab.plugin_mode = None;
        tab.language_hint = (!policy.at_threshold(size))
            .then(|| Editor::content_language_hint(&loaded.language_sample, loaded.encoding))
            .flatten();
        tab.large_file = policy.restricted(size);
        tab.stamp = stamp;
        tab.observed_stamp = None;
        tab.pending_save = pending_save;
        self.worker.set_read_only(tab.effective_read_only());
        for pane in Pane::ALL {
            if self.selected_index(pane) == Some(index) {
                self.display(index, pane);
            }
        }
        self.update_tab_label(index, pending_save);
        if index == self.active {
            self.refresh(true);
        }
        self.session_changed = true;
    }

    /// Opens a locked tab with its password: its encrypted recovery copy when it had
    /// unsaved changes, else its file. False when the user stopped.
    fn unlock_tab(&mut self, index: usize) -> io::Result<bool> {
        let Some(locked) = self.tabs[index].locked.clone() else {
            return Ok(true);
        };
        let tab = &self.tabs[index];
        let recovery = locked.recovery.as_deref().and_then(session::protected_recovery_path);
        let pending = recovery.is_some();
        let source = recovery.or_else(|| tab.path.clone()).ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "The document is no longer available")
        })?;
        let known = if pending {
            Some(ReopenEncoding::Exact(tab.encoding))
        } else {
            tab.encoding_provenance.reopen.map(ReopenEncoding::Remembered).or_else(|| {
                tab.stamp
                    .filter(|stamp| {
                        !tab.encoding_provenance.pending_conversion
                            && FileStamp::read(&source).ok().flatten() == Some(*stamp)
                    })
                    .map(|_| ReopenEncoding::Exact(tab.encoding))
            })
        };
        let Some(header) = encrypted_file::header_of(&source)? else {
            if pending {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "The saved changes of the document are damaged",
                ));
            }
            // The file is no longer protected: it opens like any other.
            self.tabs[index].locked = None;
            let opened = self.reload_tab(index, None, false, false)?;
            navigation::restore_bookmarks(self.worker.hwnd(), &locked.bookmarks);
            return Ok(opened);
        };
        let name = self.tabs[index].display_name();
        let Some((contents, key)) = self.read_protected(&source, &name, header, None, known)? else {
            return Ok(false);
        };
        let saved_stamp = self.tabs[index].stamp;
        let tab = &mut self.tabs[index];
        tab.locked = None;
        tab.protection = Some(key);
        if pending {
            tab.recovery_name = locked.recovery.clone();
        }
        match contents {
            FileContents::Text(text, encoding, stamp) => {
                let stamp = if pending { saved_stamp } else { stamp };
                self.replace_tab_contents(index, &text, encoding, stamp, pending, false);
            }
            FileContents::Prepared(loaded) => {
                let stamp = if pending { saved_stamp } else { Some(loaded.stamp) };
                self.replace_tab_document(index, loaded, stamp, pending);
            }
        }
        self.worker.attach_document(self.tabs[index].document);
        navigation::restore_bookmarks(self.worker.hwnd(), &locked.bookmarks);
        Ok(true)
    }

    /// Asks for the password of the active tab once each time a locked tab is shown.
    fn unlock_shown_tab(&mut self) {
        let id = self.tab().id;
        if self.tab().locked.is_none() || self.unlock_prompted == Some(id) {
            return;
        }
        self.unlock_prompted = Some(id);
        if let Err(error) = self.unlock_tab(self.active) {
            show_error(self.window, "Could not open the document", &error);
        }
    }

    /// Sets or changes the password of the active document. A document with a file is
    /// saved encrypted at once; an untitled one is kept encrypted until it is saved.
    fn set_password(&mut self) -> io::Result<()> {
        if self.tab().locked.is_some() {
            return self.unlock_tab(self.active).map(drop);
        }
        self.tab().require_available()?;
        let name = self.tab().display_name();
        let Some(password) = password_prompt::choose(self.window, &name)? else {
            return Ok(());
        };
        let key = encrypted_file::Key::new(password.as_str())?;
        drop(password);
        self.change_protection(Some(key))
    }

    /// The lock in the rail or the path line: sets a password or asks for the one the
    /// document has; a document that is open with its password gets a menu.
    fn protection_button(&mut self, command: u16) -> io::Result<()> {
        unsafe { SetFocus(self.active_editor().hwnd()) };
        if self.tab().protection.is_none() {
            return self.set_password();
        }
        // Beside the rail, or below the path line and within it.
        let (x, y, align) = if command == workbench::FILE_PROTECTION {
            let anchor = self.header.file_protection_anchor();
            (anchor.right, anchor.bottom, TPM_RIGHTALIGN)
        } else {
            let Some(anchor) = self.header.rail_anchor(command) else {
                return Ok(());
            };
            (anchor.right, anchor.top, TPM_LEFTALIGN)
        };
        let menu = Menu::new(crate::dark_mode::create_popup_menu())?;
        menu.append(MF_STRING, SET_PASSWORD.into(), w!("&Change Password..."))?;
        menu.append(MF_STRING, REMOVE_PASSWORD.into(), w!("&Remove Password"))?;
        translate_menu(menu.0);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | align;
        match unsafe { TrackPopupMenuEx(menu.0, flags, x, y, self.window, null()) } as u16 {
            SET_PASSWORD => self.set_password(),
            REMOVE_PASSWORD => self.remove_password(),
            _ => Ok(()),
        }
    }

    fn remove_password(&mut self) -> io::Result<()> {
        self.tab().require_available()?;
        let name = self.tab().display_name();
        if self.tab().protection.is_none() {
            let message = wide(format!("{name} has no password."));
            unsafe {
                crate::confirmation::message_box(self.window, message.as_ptr(), APP_NAME_W, MB_OK | MB_ICONINFORMATION)
            };
            return Ok(());
        }
        let prompt = wide(format!(
            "Remove the password of {name}?\n\nIt is saved as an ordinary file that any program can read."
        ));
        if unsafe {
            crate::confirmation::message_box(
                self.window,
                prompt.as_ptr(),
                w!("Remove Password"),
                MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
            )
        } != IDYES
        {
            return Ok(());
        }
        self.change_protection(None)
    }

    fn change_protection(&mut self, key: Option<encrypted_file::Key>) -> io::Result<()> {
        let index = self.active;
        let previous = std::mem::replace(&mut self.tabs[index].protection, key);
        if self.tabs[index].path.is_some() {
            let pending = std::mem::replace(&mut self.tabs[index].pending_save, true);
            let saved = self.save_in(self.window, false);
            if !matches!(saved, Ok(true)) {
                let tab = &mut self.tabs[index];
                tab.protection = previous;
                tab.pending_save = pending;
                return saved.map(drop);
            }
        }
        self.update_tab_label(index, self.tabs[index].modified);
        self.refresh(true);
        self.session_changed = true;
        Ok(())
    }

    fn replace_tab_contents(
        &mut self,
        index: usize,
        text: &str,
        encoding: Encoding,
        stamp: Option<FileStamp>,
        pending_save: bool,
        to_end: bool,
    ) {
        for pane in Pane::ALL {
            if self.selected_index(pane) == Some(index) {
                self.save_view(pane);
            }
        }
        self.worker.attach_document(self.tabs[index].document);
        let bookmarks = self.tabs[index]
            .unavailable_bookmarks
            .take()
            .unwrap_or_else(|| navigation::bookmarks(self.worker.hwnd()));
        let default_eol = self.editor_settings.new_document.newline as usize;
        macros::without_recording(|| self.worker.set_text_with_default_eol(text, default_eol));
        change_history::reset_document(&self.worker);
        navigation::restore_bookmarks(self.worker.hwnd(), &bookmarks);
        let size = stamp.map_or(text.len() as u64, FileStamp::length);
        let language_hint = (!self.editor_settings.large_files.at_threshold(size))
            .then(|| Editor::content_language_hint(text, encoding))
            .flatten();
        let tab = &mut self.tabs[index];
        tab.encoding = encoding;
        tab.raw_mode = None;
        tab.plugin_mode = None;
        tab.language_hint = language_hint;
        tab.stamp = stamp;
        tab.observed_stamp = None;
        tab.pending_save = pending_save;
        if to_end {
            let line = unsafe { SendMessageW(self.worker.hwnd(), 2154, 0, 0) }
                .saturating_sub(1)
                .max(0) as usize;
            for view in tab.views.iter_mut().flatten() {
                view.anchor = text.len();
                view.caret = text.len();
                view.first_line = line;
                view.x_offset = 0;
            }
        }
        self.worker.set_read_only(tab.effective_read_only());
        for pane in Pane::ALL {
            if self.selected_index(pane) == Some(index) {
                self.display(index, pane);
            }
        }
        self.update_tab_label(index, pending_save);
        if index == self.active {
            self.refresh(true);
        }
        self.session_changed = true;
    }

    fn confirm_overwrite(owner: HWND) -> bool {
        unsafe {
            crate::confirmation::message_box(
                owner,
                w!("The file changed on disk after it was opened. Overwrite the current file?"),
                APP_NAME_W,
                MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
            ) == IDYES
        }
    }

    fn open_file_or_session(&mut self, path: PathBuf) -> io::Result<()> {
        if self.recovery_settings.is_session_path(&path) {
            self.change_recent(|recent| recent.remove(&path));
            return self.apply_snapshot(Snapshot::read_named(&path)?, false);
        }
        self.open(path)
    }

    fn open_paths(&mut self, paths: impl IntoIterator<Item = PathBuf>) {
        for path in paths {
            if let Err(error) = self.open_file_or_session(path.clone()) {
                show_error(
                    self.window,
                    &format!("Could not open {}", path.display()),
                    &error,
                );
            }
        }
    }

    fn open_shell_drop(&mut self, drop: HDROP) -> io::Result<()> {
        let mut point = POINT::default();
        let in_client = unsafe { DragQueryPoint(drop, &mut point) } != 0;
        let paths = drop_paths(drop);
        if paths.is_empty() {
            return Ok(());
        }
        let folders = paths.iter().filter(|path| path.is_dir()).count();
        if !self.editor_settings.drop_folder_open_files && folders != 0 && folders != paths.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Drop files or folders together, or enable opening all files from dropped folders in Preferences.",
            ));
        }
        if in_client {
            let child = unsafe { ChildWindowFromPointEx(self.window, point, CWP_SKIPINVISIBLE) };
            if let Some(pane) = Pane::ALL.into_iter().find(|&pane| {
                let controls = self.controls(pane);
                child == controls.editor.hwnd() || child == controls.tabs
            }) && let Some(index) = self.selected_index(pane)
            {
                self.activate_in(index, pane);
            }
        }
        if folders == 0 {
            self.open_paths(paths);
        } else if self.editor_settings.drop_folder_open_files {
            for path in paths {
                if path.is_dir() {
                    let files = file_ops::startup_files(&path, true)?.unwrap_or_default();
                    if self.confirm_bulk_open(files.len()) {
                        self.open_paths(files);
                    }
                } else {
                    self.open_paths([path]);
                }
            }
        } else {
            for path in paths {
                self.add_workspace_root(path)?;
            }
        }
        self.tray.restore();
        unsafe {
            if IsIconic(self.window) != 0 {
                ShowWindow(self.window, SW_RESTORE);
            }
            SetForegroundWindow(self.window);
        }
        Ok(())
    }

    fn open_startup(state: &RefCell<Self>, startup: &Startup) -> bool {
        let mut opened = false;
        let mut position = startup.position;
        let (window, plugins) = {
            let app = state.borrow();
            (app.window, Rc::clone(&app.plugins))
        };
        for path in &startup.files {
            let (result, events) = {
                let mut app = state.borrow_mut();
                if app.closing {
                    break;
                }
                let result = app.open_startup_path(path, startup, &mut position);
                (result, std::mem::take(app.plugin_events.get_mut()))
            };
            plugins.notify_queued(window, events);
            match result {
                Ok(success) => opened |= success,
                Err(error) => show_error(
                    window,
                    &format!("Could not open {}", path.display()),
                    &error,
                ),
            }
        }
        state.borrow_mut().refresh(false);
        opened
    }

    fn open_startup_path(
        &mut self,
        path: &Path,
        startup: &Startup,
        position: &mut Option<usize>,
    ) -> io::Result<bool> {
        if startup.session_files {
            self.apply_snapshot(Snapshot::read_named(path)?, false)?;
            return Ok(true);
        }
        if startup.folders_as_workspace && path.is_dir() {
            self.add_workspace_root(path.to_owned())?;
            return Ok(true);
        }
        let Some(files) = file_ops::startup_files(path, startup.recursive)? else {
            return self.open_literal_startup_file(path, startup, position);
        };
        if !self.confirm_bulk_open(files.len()) {
            return Ok(false);
        }
        let mut opened = false;
        for file in files {
            match self.open_startup_file(file.clone(), startup, position) {
                Ok(()) => opened = true,
                Err(error) => show_error(
                    self.window,
                    &format!("Could not open {}", file.display()),
                    &error,
                ),
            }
        }
        Ok(opened)
    }

    fn confirm_bulk_open(&self, count: usize) -> bool {
        if count <= 200 {
            return true;
        }
        let prompt = wide(format!("Open all {count} matching files?"));
        unsafe {
            crate::confirmation::message_box(
                self.window,
                prompt.as_ptr(),
                APP_NAME_W,
                MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
            ) == IDYES
        }
    }

    fn open_literal_startup_file(
        &mut self,
        path: &Path,
        startup: &Startup,
        position: &mut Option<usize>,
    ) -> io::Result<bool> {
        match self.open_startup_file(path.to_owned(), startup, position) {
            Ok(()) => return Ok(true),
            Err(error)
                if error.kind() == io::ErrorKind::NotFound
                    && !self.recovery_settings.is_session_path(path) => {}
            Err(error) => return Err(error),
        }

        let absolute = std::path::absolute(path)?;
        let creation_path = session_xml::local_absolute(&absolute, None).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "A new file must have an ordinary local path",
            )
        })?;
        let target = document::SaveTarget::capture(&creation_path)?;
        if target.is_vacant() {
            self.require_write_access()?;
            let prompt = wide(format!(
                "{} does not exist. Create it?",
                creation_path.display()
            ));
            if unsafe {
                crate::confirmation::message_box(
                    self.window,
                    prompt.as_ptr(),
                    w!("Create New File"),
                    MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
                )
            } != IDYES
            {
                return Ok(false);
            }
            document::save_bytes(&creation_path, &[], Some(&target))?;
        }
        self.open_startup_file(path.to_owned(), startup, position)?;
        Ok(true)
    }

    fn open_startup_file(
        &mut self,
        path: PathBuf,
        startup: &Startup,
        position: &mut Option<usize>,
    ) -> io::Result<()> {
        if self.recovery_settings.is_session_path(&path) {
            return self.open_file_or_session(path);
        }
        self.open(path)?;
        if startup.read_only {
            self.set_tab_read_only(self.active, true);
        }
        if startup.monitor && !self.tab().modified {
            self.tabs[self.active].monitoring = true;
            self.set_tab_read_only(self.active, self.tab().read_only);
        }
        if let Some(name) = &startup.user_language
            && let Some(language) = self
                .user_languages
                .iter()
                .find(|lang| lang.name().eq_ignore_ascii_case(name))
        {
            self.set_language_selection(self.active, None, Some(language.name().to_owned()));
        } else if let Some(name) = &startup.language
            && let Some((id, _)) = Editor::supported_languages().find(|(id, label)| {
                id.eq_ignore_ascii_case(name) || label.eq_ignore_ascii_case(name)
            })
        {
            self.set_language_selection(self.active, Some(id.to_owned()), None);
        }
        if let Some(offset) = *position {
            *position = Some(self.active_editor().go_to_startup_position(offset));
        } else if let Some(line) = startup.line {
            self.active_editor()
                .go_to_startup_line(line, startup.column);
        }
        Ok(())
    }

    fn apply_forwarded_startup(state: &RefCell<Self>, window: HWND) {
        unsafe { KillTimer(window, STARTUP_RELAY_TIMER) };
        let Ok(mut app) = state.try_borrow_mut() else {
            unsafe { SetTimer(window, STARTUP_RELAY_TIMER, 250, None) };
            return;
        };
        if !app.startup_relay_ready || app.shutdown_pending {
            unsafe { SetTimer(window, STARTUP_RELAY_TIMER, 250, None) };
            return;
        }
        let Ok(mut queue) = STARTUP_REQUESTS.try_lock() else {
            unsafe { SetTimer(window, STARTUP_RELAY_TIMER, 250, None) };
            return;
        };
        let requests = std::mem::take(&mut *queue);
        drop(queue);
        if requests.is_empty() || app.closing {
            return;
        }
        app.startup_relay_ready = false;
        if !app.tray.restore() {
            unsafe {
                ShowWindow(
                    window,
                    if IsIconic(window) != 0 {
                        SW_RESTORE
                    } else {
                        SW_SHOW
                    },
                );
                SetForegroundWindow(window);
            }
        }
        let plugins = Rc::clone(&app.plugins);
        drop(app);
        for request in requests {
            if state.borrow().closing {
                break;
            }
            if let Some(message) = request.plugin_message.as_deref() {
                plugins.notify_startup_message(window, message);
            }
            Self::open_startup(
                state,
                &Startup {
                    files: request.paths,
                    session_files: request.open_session,
                    folders_as_workspace: request.folders_as_workspace,
                    read_only: request.read_only,
                    recursive: request.recursive,
                    line: request.line,
                    column: request.column,
                    position: request.position,
                    language: request.language,
                    user_language: request.user_language,
                    monitor: request.monitor,
                    ..Startup::default()
                },
            );
        }
        let mut app = state.borrow_mut();
        app.finish_startup_relay();
        if !app.closing {
            unsafe { SetFocus(app.active_editor().hwnd()) };
        }
    }

    fn finish_startup_relay(&mut self) {
        self.startup_relay_ready = true;
        if std::mem::take(&mut self.close_after_startup_relay) {
            unsafe { PostMessageW(self.window, WM_COMMAND, EXIT.into(), 0) };
        } else if !std::mem::replace(&mut self.update_check_started, true) {
            self.start_update_check();
        }
    }

    /// Asks GitHub for a newer release on another thread, once a day, when this copy was
    /// installed by setup and the automatic updates are on.
    fn start_update_check(&self) {
        if updater::mode() == updater::Mode::Off || !updater::installed() || !updater::due() {
            return;
        }
        let window = self.window as usize;
        let _ = std::thread::Builder::new().name("update check".into()).spawn(move || {
            let Ok(release) = updater::latest(&Default::default()) else {
                return;
            };
            updater::record_check();
            if release.version > updater::Version::current() && release.setup.is_some() {
                if let Ok(mut found) = UPDATE_FOUND.lock() {
                    *found = Some(release);
                }
                unsafe { PostMessageW(window as HWND, WM_UPDATE_FOUND, 0, 0) };
            }
        });
    }

    fn update_found(&mut self) {
        let Some(release) = UPDATE_FOUND.lock().ok().and_then(|mut found| found.take()) else {
            return;
        };
        match updater::mode() {
            updater::Mode::AtStartup => self.offer_update(release, true),
            updater::Mode::AtExit => self.pending_update = Some(release),
            updater::Mode::Off => {}
        }
    }

    /// Help > Update NoteX: checks now, whatever the automatic setting.
    fn check_for_updates(&mut self) {
        let release = match file_load::run_described(self.window, "Checking for updates", |progress| {
            updater::latest(progress)
        }) {
            Ok(Some(Ok(release))) => release,
            Ok(None) => return,
            Ok(Some(Err(error))) | Err(error) => {
                show_error(self.window, "Could not check for updates", &error);
                return;
            }
        };
        updater::record_check();
        let current = updater::Version::current();
        if release.version <= current {
            let text = wide(format!("NoteX {current} is the latest version."));
            unsafe {
                crate::confirmation::message_box(self.window, text.as_ptr(), w!("Update NoteX"), MB_OK | MB_ICONINFORMATION)
            };
        } else if updater::installed() && release.setup.is_some() {
            self.offer_update(release, true);
        } else {
            // A portable or development copy is replaced by hand.
            let text = wide(format!(
                "NoteX {} is available. You have {current}.\n\nOpen its download page?",
                release.version
            ));
            if unsafe {
                crate::confirmation::message_box(self.window, text.as_ptr(), w!("Update NoteX"), MB_YESNO | MB_ICONINFORMATION)
            } == IDYES
                && let Err(error) = crate::url_links::open_url(self.window, &release.page)
            {
                show_error(self.window, "Could not open the download page", &error);
            }
        }
    }

    /// Offers `release` and installs it when the user agrees: downloads and checks its setup,
    /// then starts it. With `restart`, NoteX then closes and setup starts it again; otherwise
    /// NoteX is closing already.
    fn offer_update(&mut self, release: updater::Release, restart: bool) {
        let Some(asset) = release.setup.clone() else {
            return;
        };
        let current = updater::Version::current();
        let question = wide(if restart {
            format!(
                "NoteX {} is available. You have {current}.\n\nUpdate now? NoteX closes, Windows asks \
                 for administrator approval, and NoteX starts again with your documents.",
                release.version
            )
        } else {
            format!(
                "NoteX {} is available. You have {current}.\n\nUpdate it as NoteX closes? Windows asks \
                 for administrator approval.",
                release.version
            )
        });
        if unsafe {
            crate::confirmation::message_box(self.window, question.as_ptr(), w!("Update NoteX"), MB_YESNO | MB_ICONINFORMATION)
        } != IDYES
        {
            return;
        }
        let text = format!("Downloading NoteX {}", release.version);
        let setup = match file_load::run_described(self.window, &text, move |progress| {
            updater::download(&asset, progress)
        }) {
            Ok(Some(Ok(setup))) => setup,
            Ok(None) => return,
            Ok(Some(Err(error))) | Err(error) => {
                show_error(self.window, "Could not download the update", &error);
                return;
            }
        };
        match updater::start_setup(self.window, &setup, restart) {
            Ok(true) if restart => {
                self.update_waiting = true;
                unsafe { PostMessageW(self.window, WM_COMMAND, EXIT.into(), 0) };
            }
            Ok(_) => {}
            Err(error) => show_error(self.window, "Could not start the update", &error),
        }
    }

    fn save(&mut self, save_as: bool) -> io::Result<bool> {
        self.save_in(self.window, save_as)
    }

    fn save_in(&mut self, owner: HWND, save_as: bool) -> io::Result<bool> {
        if !save_as && !self.active_editor().is_modified() && !self.tab().pending_save {
            return Ok(true);
        }
        self.tab().require_available()?;
        if !save_as && self.tab().path.is_none() && !Self::can_save_directly(self.tab(), owner) {
            return Ok(false);
        }
        let picker_save = save_as || self.tab().path.is_none();
        let (path, approval) = match (&self.tab().path, save_as) {
            (Some(path), false) => (path.clone(), None),
            _ => {
                let selection = self.choose_document_files(owner, FileDialogPurpose::Save)?;
                let Some(path) = selection.paths.into_iter().next() else {
                    return Ok(false);
                };
                (path, selection.approval)
            }
        };
        let former_path = save_as.then(|| self.tab().path.clone()).flatten();
        let saved = self.save_to_path(
            owner,
            self.active,
            path,
            false,
            !save_as,
            approval
                .as_ref()
                .map(crate::file_dialog_settings::SaveApproval::target),
        )?;
        if saved
            && picker_save
            && let Some(path) = self.tab().path.clone()
        {
            self.change_recent(|recent| {
                let added = former_path
                    .as_deref()
                    .is_some_and(|former| recent.record_close(former));
                recent.remove(&path) || added
            });
        }
        Ok(saved)
    }

    fn can_save_directly(tab: &Tab, owner: HWND) -> bool {
        if !tab.effective_read_only() {
            return true;
        }
        let message = wide(format!(
            "{} is read-only. Remove read-only protection before saving.",
            tab.name()
        ));
        unsafe {
            crate::confirmation::message_box(
                owner,
                message.as_ptr(),
                w!("Save Failed - File is Read-Only"),
                MB_OK | MB_ICONWARNING,
            );
        }
        false
    }

    fn save_copy_as(&mut self) -> io::Result<()> {
        self.tab().require_available()?;
        let selection = self.choose_document_files(self.window, FileDialogPurpose::SaveCopy)?;
        if let Some(path) = selection.paths.into_iter().next() {
            if self.index_for_path(&path) == Some(self.active) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Choose a different file for the copy",
                ));
            }
            if self.save_to_path(
                self.window,
                self.active,
                path.clone(),
                true,
                false,
                selection
                    .approval
                    .as_ref()
                    .map(crate::file_dialog_settings::SaveApproval::target),
            )? && selection.open_copy
            {
                self.open(path)?;
            }
        }
        Ok(())
    }

    fn choose_document_files(
        &mut self,
        owner: HWND,
        purpose: FileDialogPurpose,
    ) -> io::Result<FileSelection> {
        let tab = &self.tabs[self.active];
        let path = tab.path.as_deref();
        let save = purpose != FileDialogPurpose::Open;
        let name = save.then(|| {
            path.and_then(Path::file_name)
                .map_or_else(|| OsString::from(tab.name()), OsStr::to_owned)
        });
        let types = save.then(|| {
            let mut types = crate::file_dialog_settings::SaveTypes::default();
            let user = self.user_language_at(self.active).map(UserLanguage::name);
            let selected = self.effective_language(self.active).unwrap_or("normal");
            for (id, label, defaults, overrides) in Editor::save_file_types(self.theme.as_ref()) {
                types.add(
                    label,
                    defaults
                        .split_whitespace()
                        .chain(overrides.split_whitespace()),
                    user.is_none() && selected == id,
                );
            }
            for language in &self.user_languages {
                types.add(
                    language.name(),
                    language.extensions(),
                    user == Some(language.name()),
                );
            }
            types
        });
        self.file_dialog_settings
            .choose(owner, purpose, path, name.as_deref(), types.as_ref())
    }

    fn rename_file(&mut self) -> io::Result<()> {
        self.require_write_access()?;
        self.tab().require_available()?;
        if self.tab().path.is_none() {
            return self.rename_untitled();
        }
        let source = self.current_path()?.to_owned();
        let captured = crate::file_rename::Source::capture(&source)?;
        let Some(destination) = captured.pick_destination(self.window)? else {
            return Ok(());
        };
        let destination = std::path::absolute(destination)?;
        if source == destination {
            return Ok(());
        }
        let plan = captured.plan(&destination)?;
        if self
            .index_for_path(&destination)
            .is_some_and(|index| index != self.active)
            || self.tabs.iter().enumerate().any(|(index, tab)| {
                index != self.active
                    && tab
                        .path
                        .as_deref()
                        .is_some_and(|path| plan.replaces_file_at(path))
            })
        {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "That file is open in another tab",
            ));
        }
        if plan.requires_confirmation() {
            let prompt = wide(format!(
                "Replace the existing file at {}?",
                destination.display()
            ));
            if unsafe {
                crate::confirmation::message_box(
                    self.window,
                    prompt.as_ptr(),
                    w!("Rename File"),
                    MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
                )
            } != IDYES
            {
                return Ok(());
            }
        }
        self.before_file_notice(NPPN_FILEBEFORERENAME, Some(self.active));
        if let Err(error) = plan.execute() {
            self.plugin_events
                .borrow_mut()
                .push(PluginEvent::window(NPPN_FILERENAMECANCEL, self.tab().id));
            return Err(error);
        }
        let tab = &mut self.tabs[self.active];
        tab.path = Some(destination);
        self.plugin_events
            .borrow_mut()
            .push(PluginEvent::window(NPPN_FILERENAMED, tab.id));
        self.apply_language();
        self.refresh(true);
        self.session_changed = true;
        Ok(())
    }

    fn rename_untitled(&mut self) -> io::Result<()> {
        let original = self.tab().display_name();
        let Some(crate::prompt::InputValue::Text(name)) = crate::prompt::prompt(
            self.window,
            "Rename Current Tab",
            "New name",
            crate::prompt::Input::Text {
                initial: &original,
                numeric: false,
            },
        )?
        else {
            return Ok(());
        };
        self.set_untitled_name(self.active, name.trim()).map(|_| ())
    }

    fn set_untitled_name(&mut self, index: usize, name: &str) -> io::Result<bool> {
        let tab = &self.tabs[index];
        if tab.path.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "The tab has a saved file",
            ));
        }
        if !valid_untitled_name(name) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Use 1 to 63 characters without filename separators or reserved characters",
            ));
        }
        let folded = name.to_lowercase();
        if tab.name().to_lowercase() == folded || tab.display_name().to_lowercase() == folded {
            return Ok(false);
        }
        if self.tabs.iter().enumerate().any(|(other, tab)| {
            other != index && tab.path.is_none() && tab.display_name().to_lowercase() == folded
        }) {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "The specified name is already in use on another tab",
            ));
        }
        self.before_file_notice(NPPN_FILEBEFORERENAME, Some(index));
        let tab = &mut self.tabs[index];
        tab.untitled_name = Some(name.to_owned());
        tab.untitled_caption = None;
        self.plugin_events
            .borrow_mut()
            .push(PluginEvent::window(NPPN_FILERENAMED, tab.id));
        if index == self.active {
            self.refresh(true);
        } else {
            self.update_tab_label(index, self.tabs[index].modified);
        }
        self.session_changed = true;
        Ok(true)
    }

    fn delete_file(&mut self) -> io::Result<()> {
        self.require_write_access()?;
        self.tab().require_available()?;
        let path = self.current_path()?.to_owned();
        let target = file_ops::RecycleTarget::capture(&path)?;
        let prompt = wide(format!(
            "Move {} to the Recycle Bin? Any unsaved edits in the document will be discarded.",
            path.display()
        ));
        if unsafe {
            crate::confirmation::message_box(
                self.window,
                prompt.as_ptr(),
                APP_NAME_W,
                MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
            )
        } != IDYES
        {
            return Ok(());
        }
        let _target_lock = target.lock()?;
        let index = self.active;
        let pane = self.active_pane;
        self.before_file_notice(NPPN_FILEBEFOREDELETE, Some(index));
        let add_placeholder = self.tabs.len() == 1;
        if add_placeholder {
            self.new_tab()?;
        }
        match target.recycle(self.window) {
            Ok(true) => {}
            result => {
                let id = self.tabs[index].id;
                self.plugin_events
                    .borrow_mut()
                    .push(PluginEvent::window(NPPN_FILEDELETEFAILED, id));
                if add_placeholder {
                    let _ = self.remove_tab(self.active);
                    self.activate_in(index, pane);
                }
                return result.map(|_| ());
            }
        }
        let id = self.tabs[index].id;
        self.change_recent(|recent| recent.remove(&path));
        self.remove_tab_with_history(index, false)?;
        self.show_active();
        if add_placeholder {
            self.finish_last_tab_close();
        }
        self.plugin_events
            .borrow_mut()
            .push(PluginEvent::window(NPPN_FILEDELETED, id));
        Ok(())
    }

    fn current_path(&self) -> io::Result<&Path> {
        self.tab()
            .path
            .as_deref()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Save the document first"))
    }

    fn open_selected_path(&mut self, reveal: bool) -> io::Result<()> {
        let editor = self.active_editor();
        if unsafe { SendMessageW(editor.hwnd(), 2570, 0, 0) } != 1 {
            // SCI_GETSELECTIONS
            return Ok(());
        }
        let mut name = [0u16; 2048];
        let found = unsafe {
            plugin_api::file_name_at_cursor(editor, name.len(), name.as_mut_ptr() as isize)
        };
        let length = name
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(name.len());
        if found == 0 || length == 0 {
            return Ok(());
        }
        let name = String::from_utf16(&name[..length]).map_err(io::Error::other)?;
        let expanded = run_commands::expand_environment(&name)?;
        let path = PathBuf::from(OsString::from_wide(&expanded));
        let path = if path.is_absolute() || path.try_exists()? {
            path
        } else if let Some(parent) = self.tab().path.as_deref().and_then(Path::parent) {
            parent.join(path)
        } else {
            path
        };
        let path = std::path::absolute(path)?;
        if reveal {
            if !path.try_exists()? {
                return Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    "The selected path does not exist",
                ));
            }
            file_ops::open(self.window, &path, OpenWith::Explorer)
        } else {
            self.open(path)
        }
    }

    fn copy_open_tabs(&self, paths: bool) -> io::Result<()> {
        let mut seen = std::collections::HashSet::new();
        let mut text = OsString::new();
        let panes = Pane::ALL
            .into_iter()
            .filter(|&pane| !self.window_view.distraction_free() || pane == self.active_pane);
        for index in panes.flat_map(|pane| self.indices_in(pane)) {
            let tab = &self.tabs[index];
            if seen.insert(tab.id) {
                text.push(tab.clipboard_name(paths));
                text.push("\r\n");
            }
        }
        if text.is_empty() {
            return Ok(());
        }
        navigation::write_clipboard_os(self.window, &text)
    }

    fn require_write_access(&self) -> io::Result<()> {
        if self.forbid_saving {
            Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "File changes are disabled in this instance",
            ))
        } else {
            Ok(())
        }
    }

    fn set_text_direction(&mut self, rtl: bool) -> io::Result<()> {
        if rtl && !crate::text_direction::supports_rtl(self.active_editor().hwnd()) {
            return Err(io::Error::other(
                "Right-to-left editing requires the default Windows drawing technology",
            ));
        }
        self.tabs[self.active].rtl = rtl;
        for pane in Pane::ALL {
            if self.selected_index(pane) == Some(self.active) {
                crate::text_direction::apply(self.controls(pane).editor.hwnd(), rtl);
            }
        }
        self.document_map.sync(self.active_editor().hwnd());
        self.session_changed = true;
        Ok(())
    }

    fn set_tab_read_only(&mut self, index: usize, read_only: bool) {
        let tab = &mut self.tabs[index];
        let changed = tab.read_only != read_only;
        tab.read_only = read_only;
        self.worker.attach_document(tab.document);
        let before = self.worker.is_read_only();
        let read_only = tab.effective_read_only();
        self.worker.set_read_only(read_only);
        if changed || before != read_only {
            let status = usize::from(read_only) | (usize::from(tab.modified) << 1);
            self.plugin_events.borrow_mut().push(PluginEvent::source(
                NPPN_READONLYCHANGED,
                status,
                tab.id,
            ));
        }
        self.session_changed = true;
    }

    fn toggle_file_read_only(&mut self) -> io::Result<()> {
        self.tab().require_available()?;
        let path = self.current_path()?.to_owned();
        let mut permissions = std::fs::metadata(&path)?.permissions();
        permissions.set_readonly(!permissions.readonly());
        std::fs::set_permissions(&path, permissions)?;
        self.set_tab_read_only(self.active, self.tab().read_only);
        Ok(())
    }

    fn toggle_monitoring(&mut self) -> io::Result<()> {
        self.current_path()?;
        if !self.tab().monitoring && self.tab().modified {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Save the document before starting monitoring",
            ));
        }
        self.tabs[self.active].monitoring = !self.tab().monitoring;
        self.set_tab_read_only(self.active, self.tab().read_only);
        if self.tab().monitoring {
            self.active_editor()
                .go_to_position(self.active_editor().len());
        }
        Ok(())
    }

    fn check_disk_change(&mut self) {
        if self.closing {
            return;
        }
        let mut prompted = false;
        for observation in self.external_changes.poll() {
            let foreground = unsafe { GetForegroundWindow() } == self.window;
            let Some(index) = self.tabs.iter().position(|tab| {
                tab.id == observation.target.id
                    && tab.path.as_ref() == Some(&observation.target.path)
                    && tab.stamp == observation.target.baseline
                    && tab.unavailable_bookmarks.is_some() == observation.target.placeholder
            }) else {
                continue;
            };
            let action = self.external_reload_action(index, foreground);
            if action == ReloadAction::Ignore {
                continue;
            }
            let stamp = observation.stamp;
            if stamp == self.tabs[index].stamp {
                if self.tabs[index].observed_stamp.take().is_some() && index == self.active {
                    self.refresh(false);
                }
                continue;
            }
            if self.tabs[index].observed_stamp == Some(stamp) {
                continue;
            }
            let needs_prompt = if stamp.is_none() {
                foreground
            } else {
                matches!(action, ReloadAction::Prompt { .. })
            };
            if needs_prompt && prompted {
                continue;
            }
            prompted |= needs_prompt;
            self.tabs[index].observed_stamp = Some(stamp);
            if index == self.active {
                self.refresh(false);
            }
            if stamp.is_none() {
                if let Err(error) = self.external_file_missing(index, needs_prompt) {
                    show_error(self.window, "Could not close the missing file", &error);
                }
                continue;
            }
            let (to_end, automatic) = match action {
                ReloadAction::Ignore => continue,
                ReloadAction::Reload { to_end } => (to_end, true),
                ReloadAction::Prompt { to_end } => {
                    self.activate(index);
                    let name = self.tab().name();
                    let details = if self.tab().modified {
                        " Reloading discards unsaved edits."
                    } else {
                        ""
                    };
                    let message = if observation.target.placeholder {
                        wide(format!("{name} is available again. Open it?"))
                    } else {
                        wide(format!("{name} changed on disk. Reload it?{details}"))
                    };
                    if unsafe {
                        crate::confirmation::message_box(
                            self.window,
                            message.as_ptr(),
                            APP_NAME_W,
                            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
                        )
                    } != IDYES
                    {
                        if !observation.target.placeholder {
                            self.keep_external_contents(index);
                        }
                        continue;
                    }
                    (to_end, false)
                }
            };
            if let Err(error) = self.reload_tab(index, None, false, to_end) {
                if !automatic {
                    show_error(self.window, "Could not reload the file", &error);
                } else if observation.target.placeholder
                    && session_xml::document_unavailable(&error)
                {
                    self.tabs[index].observed_stamp = None;
                }
            }
        }

        if !self.external_changes.idle() {
            return;
        }
        let foreground = unsafe { GetForegroundWindow() } == self.window;
        let targets = self
            .tabs
            .iter()
            .enumerate()
            .filter_map(|(index, tab)| {
                if self.external_reload_action(index, foreground) == ReloadAction::Ignore {
                    return None;
                }
                Some(external_reload::Target {
                    id: tab.id,
                    path: tab.path.clone()?,
                    baseline: tab.stamp,
                    placeholder: tab.unavailable_bookmarks.is_some(),
                })
            })
            .collect();
        if let Err(error) = self.external_changes.request(targets) {
            eprintln!("NoteX: could not check file status: {error}");
        }
    }

    fn external_reload_action(&self, index: usize, foreground: bool) -> ReloadAction {
        let visible = Pane::ALL.into_iter().any(|pane| {
            (pane == self.active_pane || !self.window_view.distraction_free())
                && self.selected_index(pane) == Some(index)
        });
        let tab = &self.tabs[index];
        self.editor_settings.external_reload.action(
            visible,
            tab.monitoring,
            foreground,
            tab.modified,
        )
    }

    fn keep_external_contents(&mut self, index: usize) {
        self.tabs[index].pending_save = true;
        self.update_tab_label(index, true);
        self.session_changed = true;
    }

    fn external_file_missing(&mut self, index: usize, prompt: bool) -> io::Result<()> {
        self.plugin_events
            .borrow_mut()
            .push(PluginEvent::window(NPPN_FILEDELETED, self.tabs[index].id));
        let was_modified = self.tabs[index].modified;
        self.keep_external_contents(index);
        let tab = &mut self.tabs[index];
        tab.monitoring = false;
        self.worker.attach_document(tab.document);
        if self.worker.is_read_only() != tab.read_only {
            self.worker.set_read_only(tab.read_only);
            let status = usize::from(tab.read_only) | (usize::from(tab.modified) << 1);
            self.plugin_events.borrow_mut().push(PluginEvent::source(
                NPPN_READONLYCHANGED,
                status,
                tab.id,
            ));
        }
        if index == self.active {
            self.refresh(false);
        }
        if !prompt {
            return Ok(());
        }
        self.activate(index);
        let message = wide(format!(
            "{} is missing from disk. Keep it open?",
            self.tab().name()
        ));
        if unsafe {
            crate::confirmation::message_box(
                self.window,
                message.as_ptr(),
                APP_NAME_W,
                MB_YESNO | MB_ICONWARNING,
            )
        } != IDNO
            || (was_modified && !self.confirm_replacement())
        {
            return Ok(());
        }
        let last_tab = self.tabs.len() == 1;
        if last_tab {
            self.new_tab()?;
        }
        self.remove_tab(index)?;
        self.show_active();
        if last_tab {
            self.finish_last_tab_close();
        }
        Ok(())
    }

    fn set_topmost(&self, topmost: bool) {
        unsafe {
            SetWindowPos(
                self.window,
                if topmost {
                    HWND_TOPMOST
                } else {
                    HWND_NOTOPMOST
                },
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            )
        };
    }

    fn save_to_path(
        &mut self,
        owner: HWND,
        index: usize,
        path: PathBuf,
        as_copy: bool,
        protect_external: bool,
        picker_approval: Option<&document::SaveTarget>,
    ) -> io::Result<bool> {
        self.require_write_access()?;
        self.tabs[index].require_available()?;
        let path = std::path::absolute(path)?;
        if self
            .index_for_path(&path)
            .is_some_and(|other| other != index)
        {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "That file is open in another tab",
            ));
        }
        let tab = &self.tabs[index];
        if protect_external && !Self::can_save_directly(tab, owner) {
            return Ok(false);
        }
        let path_changed = tab.path.as_ref() != Some(&path);
        let direct_approval = (protect_external && !path_changed && picker_approval.is_none())
            .then(|| document::SaveTarget::capture(&path))
            .transpose()?;
        if let Some(approval) = &direct_approval
            && !approval.matches_stamp(tab.stamp)
            && !Self::confirm_overwrite(owner)
        {
            return Ok(false);
        }
        let approval = picker_approval.or(direct_approval.as_ref());
        // The elevated helper must retain the destination approved before the
        // first write, rather than accepting a different target after denial.
        let fallback_approval = approval.is_none()
            .then(|| document::SaveTarget::capture(&path)).transpose()?;
        let approval = approval.or(fallback_approval.as_ref());
        let target_lock = approval.map(|approval| approval.lock(&path)).transpose()?;
        // The first protected save keeps no plain copy of the file it replaces.
        let first_protection = tab.protection.is_some() && !encrypted_file::is_protected(&path);
        if protect_external
            && !path_changed
            && !as_copy
            && !tab.large_file
            && !first_protection
            && let Err(error) = file_backup::backup_previous(
                &path,
                self.recovery_settings.backup_mode,
                self.recovery_settings.backup_directory().as_deref(),
            )
        {
            let message = wide(format!(
                "Could not back up {}.\n\n{error}\n\nSave without a backup?",
                path.display()
            ));
            if unsafe {
                crate::confirmation::message_box(
                    owner,
                    message.as_ptr(),
                    APP_NAME_W,
                    MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
                )
            } != IDYES
            {
                return Ok(false);
            }
        }
        // The staged save checks the approved identity again at commit. Keep
        // only that commit's verification handle open during replacement.
        drop(target_lock);
        if !as_copy {
            self.before_file_notice(NPPN_FILEBEFORESAVE, Some(index));
        }
        self.worker.attach_document(tab.document);
        let raw_file_bytes = tab
            .raw_mode
            .is_some_and(|mode| mode != PluginEncoding::Utf8 || tab.encoding.code_page().is_none());
        let text = if let Some(key) = tab.protection.clone() {
            // Encrypted as it is written: the plain text never reaches the disk.
            let encoding = tab.encoding;
            let (text, bytes) = if raw_file_bytes {
                (None, Some(self.worker.bytes()))
            } else {
                let text = self
                    .worker
                    .text()
                    .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
                (Some(text), None)
            };
            let write = |writer: &mut dyn io::Write| -> io::Result<()> {
                let mut sealed = encrypted_file::Writer::new(writer, &key)?;
                match (&text, &bytes) {
                    (Some(text), _) => document::write_document(&mut sealed, text, encoding)?,
                    (None, Some(bytes)) => io::Write::write_all(&mut sealed, bytes)?,
                    (None, None) => unreachable!("text or bytes"),
                }
                sealed.finish().map(drop)
            };
            if let Err(error) = document::save_with_writer(&path, approval, write)
                && !crate::elevated_save::retry_with_writer(owner, &path, approval.unwrap(), error, write)?
            {
                return Ok(false);
            }
            text
        } else if raw_file_bytes {
            let bytes = self.worker.bytes();
            if let Err(error) = document::save_bytes(&path, &bytes, approval)
                && !crate::elevated_save::retry(owner, &path, &bytes, approval.unwrap(), error)?
            {
                return Ok(false);
            }
            None
        } else {
            let text = self
                .worker
                .text()
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
            if let Err(error) = document::save_approved(&path, &text, tab.encoding, approval) {
                // Encode only after the normal streaming save was denied.
                if !crate::elevated_save::retry_with_writer(
                    owner, &path, approval.unwrap(), error,
                    |writer| document::write_document(writer, &text, tab.encoding),
                )? {
                    return Ok(false);
                }
            }
            Some(text)
        };
        if as_copy {
            return Ok(true);
        }
        let stamp = FileStamp::read(&path).ok().flatten();
        let policy = self.editor_settings.large_files;
        let tab = &mut self.tabs[index];
        tab.path = Some(path);
        tab.untitled_name = None;
        tab.untitled_caption = None;
        if path_changed {
            tab.language_hint = text.as_deref().and_then(|text| {
                (!policy.at_threshold(stamp.map_or(text.len() as u64, FileStamp::length)))
                    .then(|| Editor::content_language_hint(text, tab.encoding))
                    .flatten()
            });
        }
        tab.pending_save = false;
        tab.encoding_provenance.commit_conversion(tab.encoding);
        tab.stamp = stamp;
        tab.observed_stamp = None;
        self.worker.mark_saved();
        self.worker.set_read_only(tab.effective_read_only());
        if path_changed
            && let Some(pane) = Pane::ALL
                .into_iter()
                .find(|&pane| self.selected_index(pane) == Some(index))
        {
            self.apply_language_at(index, pane);
        }
        self.update_tab_label(index, false);
        if index == self.active {
            self.refresh(true);
        }
        self.session_changed = true;
        self.plugin_events
            .borrow_mut()
            .push(PluginEvent::window(NPPN_FILESAVED, self.tabs[index].id));
        Ok(true)
    }

    fn confirm_replacement(&mut self) -> bool {
        self.confirm_replacement_in(self.window)
    }

    fn confirm_replacement_in(&mut self, owner: HWND) -> bool {
        if !self.active_editor().is_modified() && !self.tab().pending_save {
            return true;
        }
        let prompt = wide(format!("Save changes to {}?", self.tab().display_name()));
        let answer = unsafe {
            crate::confirmation::message_box(
                owner,
                prompt.as_ptr(),
                APP_NAME_W,
                MB_YESNOCANCEL | MB_ICONQUESTION,
            )
        };
        match answer {
            IDYES => self.save_before_close(owner),
            IDNO => true,
            _ => false,
        }
    }

    fn save_before_close(&mut self, owner: HWND) -> bool {
        match self.save_in(owner, false) {
            Ok(saved) => saved,
            Err(error) => {
                show_error(owner, "Could not save the file", &error);
                false
            }
        }
    }

    fn new_tab(&mut self) -> io::Result<()> {
        let defaults = self.editor_settings.new_document;
        self.add_tab(
            TabContent {
                path: None,
                untitled_name: None,
                untitled_number: None,
                tab_color: None,
                eol_mode: Some(defaults.newline as u8),
                encoding: defaults.encoding,
                encoding_provenance: Default::default(),
                raw_recovery: None,
                view: ViewState::default(),
                folded_lines: Vec::new(),
                pending_save: false,
                stamp: None,
                language: defaults.language(),
                user_language: self.default_user_language(),
                pinned: false,
                read_only: false,
                rtl: false,
                unavailable_bookmarks: None,
                protection: None,
                locked: None,
            },
            "",
            self.active_pane,
            false,
        )
    }

    fn next_untitled_number(&self, preferred: Option<u32>, exclude: Option<usize>) -> u32 {
        let used: std::collections::BTreeSet<_> = self
            .tabs
            .iter()
            .enumerate()
            .filter_map(|(index, tab)| {
                if Some(index) == exclude || tab.path.is_some() {
                    return None;
                }
                match tab.untitled_name.as_deref() {
                    Some(name) => name.strip_prefix(tab.untitled_prefix)?.parse().ok(),
                    None => Some(tab.untitled_number),
                }
            })
            .collect();
        preferred
            .filter(|number| *number > 0 && !used.contains(number))
            .unwrap_or_else(|| {
                (1..)
                    .find(|number| !used.contains(number))
                    .expect("an unused document number")
            })
    }

    fn close_tab(&mut self) -> io::Result<bool> {
        if self.comparison_view.is_some() {
            return self.close_matching_in(self.window, vec![self.active], None);
        }
        let pane = self.active_pane;
        let is_clone = self.tab().visible_in(pane.other());
        if !is_clone && !self.confirm_replacement() {
            return Ok(false);
        }
        let index = self.active;
        let last_tab = !is_clone && self.tabs.len() == 1;
        if last_tab {
            self.new_tab()?;
        }
        self.remove_view(index, pane)?;
        if last_tab {
            self.finish_last_tab_close();
        }
        self.announce_active();
        unsafe { SetFocus(self.active_editor().hwnd()) };
        Ok(true)
    }

    fn finish_last_tab_close(&mut self) {
        self.tabs[self.active].untitled_number = 1;
        self.update_tab_label(self.active, false);
        if self.editor_settings.quit_on_empty && !self.shutdown_pending {
            unsafe { PostMessageW(self.window, WM_COMMAND, EXIT.into(), 0) };
        }
    }

    fn remove_tab(&mut self, index: usize) -> io::Result<()> {
        self.remove_tab_with_history(index, true)
    }

    fn remove_tab_with_history(&mut self, index: usize, retain_history: bool) -> io::Result<()> {
        if self.comparison_view.is_some() {
            self.close_comparison_view()?;
        }
        for pane in Pane::ALL {
            if self.tabs[index].visible_in(pane) {
                let last = !self.tabs[index].visible_in(pane.other());
                self.remove_view_with_history(index, pane, retain_history)?;
                if last {
                    break;
                }
            }
        }
        Ok(())
    }

    fn remove_view(&mut self, index: usize, pane: Pane) -> io::Result<()> {
        self.remove_view_with_history(index, pane, true)
    }

    fn remove_view_with_history(
        &mut self,
        index: usize,
        pane: Pane,
        retain_history: bool,
    ) -> io::Result<()> {
        self.before_file_notice(NPPN_FILEBEFORECLOSE, Some(index));
        let position = self.local_index(index, pane);
        tab_drag::delete_item(self.controls(pane).tabs, position, self.tabs[index].id)?;
        let was_selected = self.selected_index(pane) == Some(index);
        let was_active = self.active == index && self.active_pane == pane;
        self.pane_order[pane as usize].remove(position);
        self.tabs[index].views[pane as usize] = None;
        self.tabs[index].folded_lines[pane as usize].clear();
        if !self.tabs[index].visible_in(pane.other()) {
            let tab = self.tabs.remove(index);
            for position in self.pane_order.iter_mut().flatten() {
                if *position > index {
                    *position -= 1;
                }
            }
            if index < self.active {
                self.active -= 1;
            }
            self.release_tab(tab, retain_history);
        }
        if was_selected {
            self.clear_pane(pane);
            let fallback = self
                .indices_in(pane)
                .nth(position)
                .or_else(|| self.indices_in(pane).last());
            if let Some(fallback) = fallback {
                self.display(fallback, pane);
            }
            if was_active {
                self.active_pane = if self.selected_index(pane).is_some() {
                    pane
                } else {
                    pane.other()
                };
                self.active = self
                    .selected_index(self.active_pane)
                    .expect("a tab remains");
            }
        }
        self.session_changed = true;
        self.layout();
        Ok(())
    }

    fn open_in_new_instance(&mut self, move_view: bool) -> io::Result<bool> {
        let tab = self.tab();
        let Some(path) = &tab.path else {
            return Ok(false);
        };
        if tab.modified
            || tab.pending_save
            || tab.unavailable_bookmarks.is_some()
            || self.active_editor().is_modified()
        {
            return Ok(false);
        }
        if !std::fs::File::open(path)?.metadata()?.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Expected a file",
            ));
        }

        let (line, column) = self.active_editor().caret_line_column();
        let mut child = std::process::Command::new(std::env::current_exe()?);
        child.args(["--multi-instance", "--no-session"]);
        if let Some(profile) = crate::identity::profile_dir() {
            child.arg("--profile").arg(std::path::absolute(profile)?);
        }
        if self.user_language_at(self.active).is_none()
            && let Some(language) = self.effective_language(self.active)
            && Editor::supported_languages().any(|(id, _)| id == language)
        {
            child.arg(format!("-l{language}"));
        }
        child
            .arg(format!("-n{line}"))
            .arg(format!("-c{column}"))
            .arg("--")
            .arg(path)
            .spawn()?;

        if move_view {
            if !self.close_tab()? {
                return Ok(false);
            }
            if self.tabs.len() == 1 && self.tab().path.is_none() && !self.tab().modified {
                unsafe { PostMessageW(self.window, WM_CLOSE, 0, 0) };
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn move_to_other_view(&mut self) -> io::Result<()> {
        let index = self.active;
        let from = self.active_pane;
        let to = from.other();
        if self.tabs.len() == 1 && !self.tab().visible_in(to) {
            self.new_tab()?;
            self.activate(index);
        }
        self.clone_to_other_view()?;
        self.remove_view(index, from)?;
        self.activate_in(index, to);
        Ok(())
    }

    fn add_view(
        &mut self,
        index: usize,
        pane: Pane,
        state: ViewState,
        folded_lines: Vec<usize>,
    ) -> io::Result<()> {
        if !self.tabs[index].visible_in(pane) {
            let position = if self.tabs[index].pinned {
                self.indices_in(pane)
                    .take_while(|&candidate| self.tabs[candidate].pinned)
                    .count()
            } else {
                self.pane_order[pane as usize].len()
            };
            tab_item(
                self.controls(pane).tabs,
                LVM_INSERTITEMW,
                position,
                &self.tabs[index],
                self.editor_settings.tab_label_limit,
            )?;
            self.tabs[index].views[pane as usize] = Some(state);
            self.tabs[index].folded_lines[pane as usize] = folded_lines;
            self.pane_order[pane as usize].insert(position, index);
        }
        Ok(())
    }

    fn clone_to_other_view(&mut self) -> io::Result<()> {
        let index = self.active;
        let pane = self.active_pane.other();
        let editor = self.active_editor();
        self.add_view(index, pane, editor.view_state(), folding::capture(editor))?;
        if self.selected_index(pane) != Some(index) {
            self.display(index, pane);
        }
        self.layout();
        self.activate_in(index, pane);
        Ok(())
    }

    fn release_tab(&mut self, tab: Tab, retain_history: bool) {
        if self.compare.first == Some(tab.id) {
            self.compare.first = None;
        }
        self.function_list.forget_document(tab.id);
        self.switcher.forget(tab.id);
        self.worker.release_document(tab.document);
        self.plugin_events
            .borrow_mut()
            .push(PluginEvent::window(NPPN_FILECLOSED, tab.id));
        if !retain_history {
            return;
        }
        if self.recent.is_some()
            && let Some(path) = tab.recent_close_path()
        {
            self.change_recent(|recent| recent.record_close(path));
        }
        if let Some(path) = tab.path {
            if self.closed_tabs.len() == 32 {
                self.closed_tabs.remove(0);
            }
            self.closed_tabs.push(path);
        }
    }

    fn close_matching(&mut self, indices: Vec<usize>, pane: Option<Pane>) -> io::Result<()> {
        self.close_matching_in(self.window, indices, pane)
            .map(|_| ())
    }

    fn close_file_menu(&mut self, id: u16) -> io::Result<bool> {
        if id == 41003 {
            return self.close_tab();
        }
        let pane = self.active_pane;
        let (indices, scope) = match id {
            41004 | 41005 => (
                (0..self.tabs.len())
                    .filter(|&index| id == 41004 || index != self.active)
                    .collect(),
                None,
            ),
            41009 | 41018 => {
                let current = self.local_index(self.active, pane);
                let indices = self
                    .indices_in(pane)
                    .enumerate()
                    .filter(|&(position, _)| {
                        if id == 41009 {
                            position < current
                        } else {
                            position > current
                        }
                    })
                    .map(|(_, index)| index)
                    .collect();
                (indices, Some(pane))
            }
            41024 | 41026 => (
                self.tabs
                    .iter()
                    .enumerate()
                    .filter_map(|(index, tab)| {
                        (if id == 41024 {
                            !tab.modified
                        } else {
                            !tab.pinned
                        })
                        .then_some(index)
                    })
                    .collect(),
                None,
            ),
            _ => unreachable!("validated file close command"),
        };
        self.close_matching_in(self.window, indices, scope)
    }

    fn close_view_order(&self) -> impl Iterator<Item = (usize, Pane)> + '_ {
        [self.active_pane.other(), self.active_pane]
            .into_iter()
            .flat_map(|pane| {
                self.pane_order[pane as usize]
                    .iter()
                    .rev()
                    .map(move |&index| (index, pane))
            })
    }

    fn close_matching_in(
        &mut self,
        owner: HWND,
        indices: Vec<usize>,
        pane: Option<Pane>,
    ) -> io::Result<bool> {
        let pane = if self.comparison_view.is_some() {
            None
        } else {
            pane
        };
        if indices.is_empty() {
            return Ok(true);
        }
        if !self.confirm_tab_changes(owner, indices.iter().copied(), pane) {
            return Ok(false);
        }
        self.close_confirmed_views(indices, pane)?;
        Ok(true)
    }

    fn close_confirmed_views(&mut self, indices: Vec<usize>, pane: Option<Pane>) -> io::Result<()> {
        let (indices, pane) = if self.comparison_view.is_some() {
            let ids: Vec<_> = indices.iter().map(|&index| self.tabs[index].id).collect();
            self.close_comparison_view()?;
            let indices = ids
                .into_iter()
                .filter_map(|id| self.tabs.iter().position(|tab| tab.id == id))
                .collect();
            (indices, None)
        } else {
            (indices, pane)
        };
        let all_tabs = indices.len() == self.tabs.len()
            && pane.is_none_or(|pane| {
                indices
                    .iter()
                    .all(|&index| !self.tabs[index].visible_in(pane.other()))
            });
        let mut selected = vec![false; self.tabs.len()];
        for index in indices {
            selected[index] = true;
        }
        let views: Vec<_> = self
            .close_view_order()
            .filter(|&(index, view)| selected[index] && pane.is_none_or(|pane| pane == view))
            .map(|(index, view)| (self.tabs[index].id, view))
            .collect();
        if all_tabs {
            self.new_tab()?;
        }
        for (id, view) in views {
            let index = self
                .tabs
                .iter()
                .position(|tab| tab.id == id)
                .expect("the tab retains its pending view");
            self.remove_view(index, view)?;
        }
        if all_tabs {
            self.finish_last_tab_close();
        }
        self.show_active();
        Ok(())
    }

    fn reopen_tab(&mut self) -> io::Result<()> {
        if let Some(path) = self.closed_tabs.last().cloned() {
            self.open(path)?;
            self.closed_tabs.pop();
        }
        Ok(())
    }

    fn save_all(&mut self) -> io::Result<bool> {
        self.save_all_status().map(|(saved, _)| saved)
    }

    // The plugin ABI reports whether any file was saved. Macro playback
    // additionally needs to stop after a refusal, including a partial save.
    fn save_all_status(&mut self) -> io::Result<(bool, bool)> {
        let dirty: Vec<_> = self
            .tabs
            .iter()
            .enumerate()
            // A locked tab keeps its encrypted changes until its password is entered.
            .filter_map(|(index, tab)| (tab.modified && tab.locked.is_none()).then_some(index))
            .collect();
        if dirty.is_empty() {
            return Ok((false, true));
        }
        let original = (self.active, self.active_pane);
        if self.editor_settings.save_all_confirm && dirty.as_slice() != [self.active] {
            match preferences::confirm_save_all(self.window)? {
                IDYES => {}
                IDRETRY => {
                    let previous = self.editor_settings;
                    let next = Settings {
                        save_all_confirm: false,
                        ..previous
                    };
                    match next.save(previous) {
                        Ok(()) => self.editor_settings = next,
                        Err(error) => show_error(
                            self.window,
                            "Could not remember the Save All preference",
                            &error,
                        ),
                    }
                }
                _ => return Ok((false, false)),
            }
        }
        let result = (|| {
            let mut saved = false;
            for index in dirty {
                self.activate(index);
                if !self.save(false)? {
                    return Ok((saved, false));
                }
                saved = true;
            }
            Ok((saved, true))
        })();
        self.activate_in(original.0, original.1);
        result
    }

    fn confirm_tab_changes(
        &mut self,
        owner: HWND,
        indices: impl IntoIterator<Item = usize>,
        pane: Option<Pane>,
    ) -> bool {
        let mut dirty = indices
            .into_iter()
            .filter(|&index| {
                let tab = &self.tabs[index];
                tab.modified && pane.is_none_or(|pane| !tab.visible_in(pane.other()))
            })
            .collect::<Vec<_>>()
            .into_iter()
            .peekable();
        if dirty.peek().is_none() {
            return true;
        }
        let original = (self.active, self.active_pane);
        let confirmed = (|| {
            let mut save_all = false;
            while let Some(index) = dirty.next() {
                self.activate(index);
                if !self.active_editor().is_modified() && !self.tab().pending_save {
                    continue;
                }
                if self.tab().locked.is_some() {
                    let prompt = wide(format!(
                        "{} has unsaved changes that open only with its password.\n\nClose it without them?",
                        self.tab().display_name()
                    ));
                    if unsafe {
                        crate::confirmation::message_box(
                            owner,
                            prompt.as_ptr(),
                            APP_NAME_W,
                            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
                        )
                    } != IDYES
                    {
                        return false;
                    }
                    continue;
                }
                if save_all {
                    if !self.save_before_close(owner) {
                        return false;
                    }
                    continue;
                }
                if dirty.peek().is_none() {
                    return self.confirm_replacement_in(owner);
                }
                let prompt = format!("Save changes to {}?", self.tab().display_name());
                match preferences::confirm_close_documents(owner, &prompt) {
                    Ok(answer @ (IDYES | IDRETRY)) => {
                        if !self.save_before_close(owner) {
                            return false;
                        }
                        save_all = answer == IDRETRY;
                    }
                    Ok(IDIGNORE) => return true,
                    Ok(IDNO) => continue,
                    Ok(_) => return false,
                    Err(error) => {
                        show_error(owner, "Could not confirm closing documents", &error);
                        return false;
                    }
                }
            }
            true
        })();
        self.activate_in(original.0, original.1);
        confirmed
    }

    fn close(&mut self) -> bool {
        match self.projects.confirm_close() {
            Ok(true) => {}
            Ok(false) => return false,
            Err(error) => {
                show_error(self.window, "Could not close the project panels", &error);
                return false;
            }
        }
        let snapshot = self.snapshot_enabled();
        let snapshot_saved = snapshot
            && match self.write_session(true) {
                Ok(()) => true,
                Err(error) => {
                    self.session_error = true;
                    self.refresh(false);
                    if self.tabs.iter().any(|tab| tab.modified) {
                        show_error(self.window, "Could not save the recovery snapshot", &error);
                    }
                    false
                }
            };
        if !snapshot_saved {
            if !self.confirm_tab_changes(self.window, 0..self.tabs.len(), None) {
                return false;
            }
            // A successful clean write supersedes any older dirty checkpoint
            // after the user has explicitly saved or discarded the edits.
            if let Err(error) = self.write_session(false) {
                if snapshot {
                    let prompt = wide(format!(
                        "Could not update the session.\n\n{error}\n\nClose anyway? Any previous recovery data remains and may reopen on the next launch."
                    ));
                    let answer = unsafe {
                        crate::confirmation::message_box(
                            self.window,
                            prompt.as_ptr(),
                            APP_NAME_W,
                            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
                        )
                    };
                    if answer != IDYES {
                        return false;
                    }
                } else {
                    show_error(self.window, "Could not update the session", &error);
                }
            }
        }
        if !self.recovery_settings.remember_session && self.recent.is_some() {
            let paths: Vec<_> = self
                .close_view_order()
                .filter(|&(index, pane)| {
                    pane == self.active_pane || !self.tabs[index].visible_in(self.active_pane)
                })
                .filter_map(|(index, _)| self.tabs[index].recent_close_path().map(Path::to_owned))
                .collect();
            if let Some(recent) = &mut self.recent {
                for path in paths {
                    recent.record_close(&path);
                }
            }
        }
        if let Some(recent) = &mut self.recent {
            let _ = recent.save();
        }
        let _ = self
            .window_view
            .save_placement(self.tray.startup_maximized());
        self.save_view_preferences();
        if let Err(error) = self.plugin_host.save_dock_snapshot(self.session_disabled) {
            eprintln!("Could not save dock state: {error}");
        }
        self.closing = true;
        true
    }

    fn release_documents(&mut self) {
        for pane in Pane::ALL {
            self.controls(pane).editor.detach_document();
        }
        self.worker.detach_document();
        for tab in self.tabs.drain(..) {
            self.worker.release_document(tab.document);
        }
    }

    fn snapshot_enabled(&self) -> bool {
        self.recovery_settings
            .snapshot_enabled(self.session.is_some() && !self.session_restore_failed)
    }

    fn update_recovery_timer(&self) {
        unsafe {
            KillTimer(self.window, SESSION_TIMER);
            if self.snapshot_enabled() {
                SetTimer(
                    self.window,
                    SESSION_TIMER,
                    self.recovery_settings.interval_ms(),
                    None,
                );
            }
        }
    }

    fn change_recovery_settings(&mut self, command: u16) -> io::Result<()> {
        let current = &self.recovery_settings;
        let mut updated = current.clone();
        match command {
            RECOVERY_REMEMBER => updated.remember_session = !updated.remember_session,
            RECOVERY_SNAPSHOT => updated.snapshot = !updated.snapshot,
            RECOVERY_INTERVAL => {
                let initial = current.interval_seconds.to_string();
                let Some(crate::prompt::InputValue::Text(value)) = crate::prompt::prompt(
                    self.window,
                    "Recovery Interval",
                    "Seconds between snapshots",
                    crate::prompt::Input::Text {
                        initial: &initial,
                        numeric: true,
                    },
                )?
                else {
                    return Ok(());
                };
                updated.interval_seconds = value.trim().parse().map_err(io::Error::other)?;
            }
            BACKUP_NONE => updated.backup_mode = BackupMode::None,
            BACKUP_SIMPLE => updated.backup_mode = BackupMode::Simple,
            BACKUP_VERBOSE => updated.backup_mode = BackupMode::Verbose,
            BACKUP_DIRECTORY => {
                let Some(path) = Workspace::pick_folder(self.window)? else {
                    return Ok(());
                };
                updated.set_backup_directory(Some(&path))?;
            }
            BACKUP_ADJACENT => updated.set_backup_directory(None)?,
            _ => return Ok(()),
        }
        if updated != *current {
            let new_session = self.prepare_recovery_session(&updated)?;
            updated.save(current)?;
            self.apply_recovery_settings(updated, new_session);
        }
        Ok(())
    }

    fn prepare_recovery_session(
        &self,
        updated: &recovery_settings::Settings,
    ) -> io::Result<Option<Session>> {
        if updated.remember_session
            && !self.recovery_settings.remember_session
            && !self.session_disabled
            && self.session.is_none()
        {
            Session::open()
        } else {
            Ok(None)
        }
    }

    fn apply_recovery_settings(
        &mut self,
        settings: recovery_settings::Settings,
        new_session: Option<Session>,
    ) {
        self.recovery_settings = settings;
        if !self.recovery_settings.remember_session {
            self.session = None;
        } else if let Some(session) = new_session {
            self.session = Some(session);
        }
        self.session_changed = true;
        self.session_error = false;
        self.update_recovery_timer();
        self.update_recovery_menu();
    }

    fn configure_preferences(&mut self) -> io::Result<()> {
        let previous = self.editor_settings;
        let Some(changes) = preferences::show(
            self.window,
            previous,
            &self.recovery_settings,
            &self.user_languages,
            self.default_user_language.as_deref(),
            self.ui_locale,
        )?
        else {
            return Ok(());
        };
        let recovery_changed = changes.recovery != self.recovery_settings;
        let session = self.prepare_recovery_session(&changes.recovery)?;
        let locale = changes.locale();
        let open_styles = changes.open_style_configurator;
        changes.commit(previous, &self.recovery_settings, self.default_user_language.as_deref())?;
        self.default_user_language = changes.default_udl;
        self.apply_editor_settings(changes.editor);
        self.apply_appearance_languages();
        for editor in self.editor_handles() {
            self.character_display.apply_representations(editor);
        }
        self.toolbar.refresh_preference_images()?;
        self.update_tab_label(self.active, self.tabs[self.active].modified);
        self.file_dialog_settings = crate::file_dialog_settings::Settings::load()?;
        if let Some(profile) = crate::identity::profile_dir() {
            self.recent = Some(RecentFiles::load(&profile)?);
            self.url_schemes = crate::url_scheme_settings::load(Some(&profile))?;
        }
        self.refresh_recent_menu();
        self.edge_guides = edge_guides::Settings::load()?;
        self.apply_edge_guides();
        self.configure_tab_input();
        preferences::extra::menu::apply(self.window, self.window_view.menu());
        self.apply_dark_controls();
        self.refresh_toolbar();
        self.layout();
        self.refresh(false);
        self.schedule_urls();
        if recovery_changed {
            self.apply_recovery_settings(changes.recovery, session);
        }
        if locale.is_some_and(|locale| locale.id != self.ui_locale.id) {
            unsafe { crate::confirmation::message_box(self.window,
                w!("Restart NoteX to apply the menu language."), APP_NAME_W,
                MB_OK | MB_ICONINFORMATION); }
        }
        if open_styles
            && unsafe { PostMessageW(self.window, WM_COMMAND, style_configurator::COMMAND.into(), 0) } == 0
        { return Err(io::Error::last_os_error()); }
        Ok(())
    }

    fn update_recovery_menu(&self) {
        let settings = &self.recovery_settings;
        for (id, checked) in [
            (RECOVERY_REMEMBER, settings.remember_session),
            (RECOVERY_SNAPSHOT, settings.snapshot),
            (BACKUP_NONE, settings.backup_mode == BackupMode::None),
            (BACKUP_SIMPLE, settings.backup_mode == BackupMode::Simple),
            (BACKUP_VERBOSE, settings.backup_mode == BackupMode::Verbose),
            (BACKUP_DIRECTORY, settings.backup_directory().is_some()),
            (BACKUP_ADJACENT, settings.backup_directory().is_none()),
        ] {
            self.check_view_command(id, checked);
        }
    }

    fn restore_session(&mut self) -> io::Result<(Vec<PluginEvent>, bool)> {
        let Some(session) = &self.session else {
            return Ok((Vec::new(), false));
        };
        let Some(snapshot) = session.read()? else {
            return Ok((Vec::new(), false));
        };
        self.apply_snapshot(snapshot, true)?;
        self.session_changed = false;
        // At this point startup arguments and plugins have not run.
        // Only restored dirty documents have pending_save, one tab per buffer.
        let events = self
            .tabs
            .iter()
            .filter(|tab| tab.pending_save)
            .map(|tab| PluginEvent::source(NPPN_SNAPSHOTDIRTYFILELOADED, tab.id, 0))
            .collect();
        Ok((events, true))
    }

    fn load_profile_theme(&mut self) -> io::Result<()> {
        let Some(profile) = crate::identity::profile_dir() else {
            return Ok(());
        };
        if let Some(source) = crate::theme_preferences::load(&profile, self.app_theme.dark())? {
            self.change_theme(source)?;
        }
        Ok(())
    }

    fn load_named_session(&mut self) -> io::Result<()> {
        if let Some(path) = crate::file_dialog_settings::choose_session_to_load(
            self.window,
            self.recovery_settings.session_extension(),
        )? {
            let pristine = self
                .tabs
                .iter()
                .all(|tab| tab.path.is_none() && !tab.modified && !tab.pending_save)
                && Pane::ALL
                    .into_iter()
                    .all(|pane| self.pane_order[pane as usize].len() < 2);
            if !pristine && instance::open_sessions_in_new_window() {
                instance::launch_session_window(&path)?;
            } else {
                self.apply_snapshot(Snapshot::read_named(&path)?, false)?;
            }
        }
        Ok(())
    }

    fn save_named_session(&mut self) -> io::Result<()> {
        self.require_write_access()?;
        if let Some(selection) = crate::file_dialog_settings::choose_session_to_save(
            self.window,
            self.recovery_settings.session_extension(),
            self.show_workspace,
        )? {
            self.check_session_destination(&selection.path)?;
            let mut snapshot = self.capture_snapshot(true)?;
            if !selection.include_workspace {
                snapshot.workspace_roots.clear();
                snapshot.workspace_expanded.clear();
            }
            snapshot.workspace_visible = !snapshot.workspace_roots.is_empty();
            if selection.legacy_utf16 {
                session_xml::write_legacy_approved(
                    &selection.path,
                    &snapshot,
                    Some(selection.approval.target()),
                )?;
            } else {
                snapshot.write_named(
                    &selection.path,
                    self.recovery_settings.is_session_path(&selection.path),
                    Some(selection.approval.target()),
                )?;
            }
        }
        Ok(())
    }

    fn export_shortcuts(&self) -> io::Result<()> {
        self.require_write_access()?;
        let Some((path, approval)) =
            crate::file_dialog_settings::choose_shortcuts_export(self.window)?
        else {
            return Ok(());
        };
        if self.index_for_path(&path).is_some() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "The shortcuts export destination is open as a document",
            ));
        }
        if let Some(profile) = crate::identity::profile_dir() {
            match approval.target().refers_to(&profile.join("shortcuts.xml")) {
                Ok(true) => {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        "Choose a destination outside the active profile's shortcuts.xml",
                    ));
                }
                Ok(false) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
        let mut original_ids = std::collections::HashMap::new();
        for original in (41001..=50011).chain([1001]).chain(10001..=10006) {
            if let Some(command) = legacy_command(original as LPARAM) {
                original_ids.entry(command).or_insert(original);
            }
        }
        crate::shortcuts_xml::export(
            &path,
            approval.target(),
            &self.run_commands,
            self.shortcut_mapper.as_ref(),
            |command| original_ids.get(&command).copied(),
        )
    }

    fn check_session_destination(&self, path: &Path) -> io::Result<()> {
        self.require_write_access()?;
        if self.index_for_path(path).is_some() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "The session destination is open as a document",
            ));
        }
        Ok(())
    }

    fn apply_snapshot(&mut self, snapshot: Snapshot, restore_theme: bool) -> io::Result<()> {
        if restore_theme && snapshot.document_list_visible {
            self.set_document_list_visible(true);
        }
        if restore_theme && snapshot.document_map_visible {
            self.show_document_map = true;
            self.check_view_command(document_map::DOCUMENT_MAP, true);
        }
        if restore_theme {
            for (index, visible) in snapshot.project_panels_visible.into_iter().enumerate() {
                if visible
                    && !self.projects.is_visible(index)
                    && let Err(error) = self.toggle_project_panel(index)
                {
                    show_error(self.window, "Could not restore a project panel", &error);
                }
            }
        }
        let mut remaining_expansions = session::MAX_WORKSPACE_EXPANSIONS;
        for (index, path) in snapshot.workspace_roots.into_iter().enumerate() {
            let root = PathBuf::from(OsString::from_wide(&path));
            let added = self.workspace.add_root(root.clone()).is_ok();
            if let Some(expanded) = snapshot.workspace_expanded.get(index) {
                let count = expanded.len().min(remaining_expansions);
                remaining_expansions -= count;
                if added {
                    for units in expanded[..count]
                        .iter()
                        .filter(|units| units.len() <= 32_767)
                    {
                        let path = PathBuf::from(OsString::from_wide(units));
                        let _ = self.workspace.restore_expansion(&root, &path);
                    }
                }
            }
        }
        if snapshot.workspace_visible {
            self.set_workspace_visible(true);
        }
        if !(restore_theme && self.catalog_overrides_session)
            && let Err(error) = self.merge_user_languages(snapshot.user_language_sources, false)
        {
            show_error(
                self.window,
                "Could not restore the session's user languages",
                &error,
            );
        }
        self.update_user_language_menu()?;
        if restore_theme
            && !matches!(snapshot.theme, ThemeSource::Default)
            && !crate::theme_preferences::has_selection()
            && let Err(error) = self.change_theme(snapshot.theme)
        {
            show_error(self.window, "Could not restore the editor theme", &error);
        }
        self.split_ratio = snapshot.split_ratio.clamp(150, 850);
        self.split_direction = snapshot.split_direction;
        let mut restored = vec![None; snapshot.tabs.len()];
        let mut first = true;
        for (index, mut entry) in snapshot.tabs.into_iter().enumerate() {
            let path = entry
                .path
                .map(|path| PathBuf::from(OsString::from_wide(&path)));
            if let Some(existing) = path.as_deref().and_then(|path| self.index_for_path(path)) {
                if self.tabs[existing].unavailable_bookmarks.is_some()
                    && let Some(text) = entry.recovery.take()
                {
                    self.tabs[existing].unavailable_bookmarks =
                        Some(std::mem::take(&mut entry.bookmarks));
                    self.tabs[existing].encoding_provenance = entry.encoding_provenance;
                    self.replace_tab_contents(
                        existing,
                        &text,
                        entry.encoding,
                        entry.stamp,
                        true,
                        false,
                    );
                }
                if let Some(color) = entry.tab_color.filter(|&color| color < tab_colors::COUNT) {
                    self.tabs[existing].tab_color = Some(color);
                    self.update_tab_strip_label(existing);
                }
                self.add_view(
                    existing,
                    entry.pane,
                    entry.view,
                    std::mem::take(&mut entry.folded_lines[entry.pane as usize]),
                )?;
                if let Some(view) = entry.other_view {
                    let other = entry.pane.other();
                    self.add_view(
                        existing,
                        other,
                        view,
                        std::mem::take(&mut entry.folded_lines[other as usize]),
                    )?;
                }
                for pane in Pane::ALL {
                    if self.tabs[existing].visible_in(pane) && self.selected_index(pane).is_none() {
                        self.display(existing, pane);
                    }
                }
                restored[index] = Some(existing);
                first = false;
                continue;
            }
            let raw_recovery = entry.raw_recovery.take();
            // A protected document waits for its password: it opens when it is shown.
            let protected = entry.protected.take();
            let locked = if protected.is_some()
                || (entry.recovery.is_none()
                    && raw_recovery.is_none()
                    && path.as_deref().is_some_and(encrypted_file::is_protected))
            {
                let recovery = protected.and_then(|protected| protected.recovery).filter(|name| {
                    session::protected_recovery_path(name).is_some_and(|path| path.is_file())
                });
                if path.is_none() && recovery.is_none() {
                    continue;
                }
                Some(Locked { recovery, bookmarks: std::mem::take(&mut entry.bookmarks) })
            } else {
                None
            };
            if locked.is_some() {
                entry.recovery = None;
            }
            let protection = None;
            let pending_save = entry.recovery.is_some()
                || raw_recovery.is_some()
                || locked.as_ref().is_some_and(|locked| locked.recovery.is_some());
            let mut unavailable_bookmarks = None;
            let mut prepared = None;
            let (text, encoding, stamp) = if raw_recovery.is_some() || locked.is_some() {
                (String::new(), entry.encoding, entry.stamp)
            } else {
                match (entry.recovery, &path) {
                    (Some(text), _) => (text, entry.encoding, entry.stamp),
                    (None, Some(path)) => {
                        self.before_file_notice(NPPN_FILEBEFORELOAD, None);
                        let known_encoding = entry
                            .encoding_provenance
                            .reopen
                            .map(ReopenEncoding::Remembered)
                            .or_else(|| {
                                entry
                                    .stamp
                                    .filter(|stamp| {
                                        !entry.encoding_provenance.pending_conversion
                                            && FileStamp::read(path).ok().flatten() == Some(*stamp)
                                    })
                                    .map(|_| ReopenEncoding::Exact(entry.encoding))
                            });
                        match self.read_plain_contents(path, known_encoding) {
                            Ok(Some(FileContents::Prepared(loaded))) => {
                                prepared = Some(loaded.document);
                                (loaded.language_sample, loaded.encoding, Some(loaded.stamp))
                            }
                            Ok(Some(FileContents::Text(text, encoding, stamp))) => {
                                (text, encoding, stamp)
                            }
                            // Stopped by the user: the file stays closed.
                            Ok(None) => continue,
                            Err(error)
                                if self.recovery_settings.keep_unavailable
                                    && session_xml::document_unavailable(&error)
                                    && session_xml::can_keep_unavailable(path) =>
                            {
                                unavailable_bookmarks = Some(std::mem::take(&mut entry.bookmarks));
                                (String::new(), entry.encoding, None)
                            }
                            Err(_) => {
                                self.plugin_events
                                    .borrow_mut()
                                    .push(PluginEvent::window(NPPN_FILELOADFAILED, 0));
                                continue;
                            }
                        }
                    }
                    (None, None) => (String::new(), entry.encoding, None),
                }
            };
            entry.encoding_provenance.pending_conversion &= pending_save || path.is_none();
            let opening_file = path.is_some() && unavailable_bookmarks.is_none() && locked.is_none();
            self.add_tab_with_document(
                TabContent {
                    untitled_name: entry
                        .untitled_name
                        .filter(|name| path.is_none() && valid_untitled_name(name)),
                    untitled_number: entry.untitled_number,
                    tab_color: entry.tab_color.filter(|&color| color < tab_colors::COUNT),
                    eol_mode: entry.eol_mode.filter(|&mode| mode <= 2),
                    path,
                    encoding,
                    encoding_provenance: entry.encoding_provenance,
                    raw_recovery,
                    view: entry.view,
                    folded_lines: std::mem::take(&mut entry.folded_lines[entry.pane as usize]),
                    pending_save,
                    stamp,
                    language: entry.language,
                    user_language: entry.user_language,
                    pinned: entry.pinned,
                    read_only: entry.read_only,
                    rtl: entry.rtl,
                    unavailable_bookmarks,
                    protection,
                    locked,
                },
                &text,
                entry.pane,
                first,
                prepared,
                opening_file,
            )?;
            if let Some(view) = entry.other_view {
                let other = entry.pane.other();
                self.add_view(
                    self.active,
                    other,
                    view,
                    std::mem::take(&mut entry.folded_lines[other as usize]),
                )?;
                if self.selected_index(other).is_none() {
                    self.display(self.active, other);
                }
            }
            self.worker.attach_document(self.tab().document);
            navigation::restore_bookmarks(self.worker.hwnd(), &entry.bookmarks);
            if opening_file {
                self.plugin_events
                    .borrow_mut()
                    .push(PluginEvent::window(NPPN_FILEOPENED, self.tab().id));
            }
            self.tabs[self.active].preview = entry.preview;
            first = false;
            restored[index] = Some(self.active);
        }
        if self.recent.is_some() {
            let paths: Vec<_> = restored
                .iter()
                .flatten()
                .filter_map(|&index| self.tabs[index].path.clone())
                .collect();
            self.change_recent(|recent| {
                let mut changed = false;
                for path in paths {
                    changed |= recent.remove(&path);
                }
                changed
            });
        }
        for pane in Pane::ALL {
            let saved_order = &snapshot.tab_order[pane as usize];
            if saved_order.is_empty() {
                continue;
            }
            let original = &self.pane_order[pane as usize];
            let mut rank = vec![None; self.tabs.len()];
            for (position, index) in saved_order.iter().enumerate() {
                if let Some(index) = restored.get(*index).copied().flatten() {
                    rank[index].get_or_insert(position);
                }
            }
            let mut imported: Vec<_> = original
                .iter()
                .copied()
                .filter(|&index| rank[index].is_some())
                .collect();
            imported.sort_unstable_by_key(|&index| rank[index]);
            let mut imported = imported.into_iter();
            let order: Vec<_> = original
                .iter()
                .map(|&index| {
                    if rank[index].is_some() {
                        imported.next().expect("same imported tabs")
                    } else {
                        index
                    }
                })
                .collect();
            if &order != original {
                self.set_pane_order(pane, order)?;
            }
        }
        for (pane, selection) in Pane::ALL.into_iter().zip(snapshot.selected) {
            if let Some(index) = selection.and_then(|index| restored.get(index).copied().flatten())
                && self.tabs[index].visible_in(pane)
                && self.selected_index(pane) != Some(index)
            {
                self.display(index, pane);
            }
        }
        self.active = restored
            .get(snapshot.active)
            .copied()
            .flatten()
            .unwrap_or(self.active);
        self.active_pane = snapshot
            .active_pane
            .filter(|&pane| self.tab().visible_in(pane))
            .unwrap_or_else(|| self.tab().first_pane());
        if self.selected_index(self.active_pane) != Some(self.active) {
            self.display(self.active, self.active_pane);
        }
        self.layout();
        self.announce_active();
        unsafe { SetFocus(self.active_editor().hwnd()) };
        Ok(())
    }

    fn write_session(&mut self, recover_edits: bool) -> io::Result<()> {
        if self.session.is_none() || self.session_restore_failed {
            return Ok(());
        }
        let snapshot = self.capture_snapshot(recover_edits)?;
        self.session
            .as_ref()
            .expect("session is enabled")
            .write(&snapshot)?;
        self.session_changed = false;
        remove_unused_protected_recovery(&snapshot);
        Ok(())
    }

    fn capture_snapshot(&mut self, recover_edits: bool) -> io::Result<Snapshot> {
        for pane in Pane::ALL {
            self.save_view(pane);
        }
        for tab in &mut self.tabs {
            if tab.protection.is_some() && tab.recovery_name.is_none() {
                tab.recovery_name = Some(new_protected_recovery_name()?);
            }
        }
        let mut active = 0;
        let mut selected = [None; 2];
        let mut tabs = Vec::new();
        let mut saved_indices = vec![None; self.tabs.len()];
        let mut recovery_bytes = 0u64;
        let mut omitted_startup = None;
        for (index, tab) in self.tabs.iter().enumerate() {
            self.worker.attach_document(tab.document);
            // Startup will add a fresh blank. Preserve this one if it acquired
            // content or a distinct tab identity during the current run.
            if self.startup_document_id == Some(tab.id)
                && tab.path.is_none()
                && tab.untitled_name.is_none()
                && !tab.modified
                && !tab.pinned
                && tab.tab_color.is_none()
                && tab.views.iter().flatten().count() == 1
                && self.worker.is_empty()
                && navigation::bookmarks(self.worker.hwnd()).is_empty()
            {
                omitted_startup = Some(index);
                continue;
            }
            let protected = tab.protection.is_some() || tab.locked.is_some();
            let (recovery, raw_recovery) = if recover_edits && tab.modified && !protected {
                let size = self.worker.len() as u64;
                let serialized_size = if tab.raw_mode.is_some() {
                    size.saturating_mul(4)
                } else {
                    size
                };
                recovery_bytes = recovery_bytes.saturating_add(serialized_size);
                if recovery_bytes > session::MAX_BYTES {
                    return Err(io::Error::other(
                        "Session exceeds the 64 MiB recovery limit",
                    ));
                }
                if let Some(mode) = tab.raw_mode {
                    (
                        None,
                        Some(session::RawRecovery {
                            mode,
                            bytes: self.worker.bytes(),
                        }),
                    )
                } else {
                    let text = self
                        .worker
                        .text()
                        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
                    (Some(text), None)
                }
            } else {
                (None, None)
            };
            // Unsaved changes of a protected document go to an encrypted copy, and an
            // untitled one has nothing else to keep it.
            let protected = if let Some(locked) = &tab.locked {
                Some(session::Protected { recovery: locked.recovery.clone() })
            } else if let Some(key) = &tab.protection {
                let keep = recover_edits && (tab.modified || tab.path.is_none());
                let recovery = if keep {
                    let name = tab.recovery_name.clone().expect("protected tabs have a recovery name");
                    write_protected_recovery(&self.worker, tab.encoding, key, &name)?;
                    Some(name)
                } else {
                    None
                };
                Some(session::Protected { recovery })
            } else {
                None
            };
            let kept_protected = protected.as_ref().is_some_and(|protected| protected.recovery.is_some());
            if tab.path.is_none()
                && recovery.is_none()
                && raw_recovery.is_none()
                && !kept_protected
                && (tab.modified || protected.is_some())
            {
                continue;
            }
            if index == self.active {
                active = tabs.len();
            }
            saved_indices[index] = Some(tabs.len());
            for pane in Pane::ALL {
                if self.controls(pane).selected == Some(tab.id) {
                    selected[pane as usize] = Some(tabs.len());
                }
            }
            let mut views = tab.views;
            if let Some(comparison) = &self.comparison_view {
                for &(id, pane) in &comparison.temporary {
                    if id == tab.id {
                        views[pane as usize] = None;
                    }
                }
            }
            let pane = Pane::ALL
                .into_iter()
                .find(|&pane| views[pane as usize].is_some())
                .expect("document retains its original view");
            tabs.push(session::Entry {
                path: tab
                    .path
                    .as_ref()
                    .map(|path| path.as_os_str().encode_wide().collect()),
                untitled_name: tab.untitled_name.clone(),
                untitled_number: (tab.path.is_none() && tab.untitled_name.is_none())
                    .then_some(tab.untitled_number),
                tab_color: tab.tab_color,
                eol_mode: (tab.path.is_none()
                    || tab.unavailable_bookmarks.is_some()
                    || raw_recovery.is_some())
                .then(|| self.worker.eol_mode() as u8),
                encoding: tab.encoding,
                encoding_provenance: tab.encoding_provenance,
                view: views[pane as usize].expect("one view remains"),
                recovery,
                raw_recovery,
                stamp: tab.stamp,
                language: tab.language.clone(),
                pane,
                other_view: views[pane.other() as usize],
                user_language: tab.user_language.clone(),
                pinned: tab.pinned,
                read_only: tab.read_only,
                rtl: tab.rtl,
                preview: tab.preview,
                bookmarks: tab
                    .unavailable_bookmarks
                    .clone()
                    .or_else(|| tab.locked.as_ref().map(|locked| locked.bookmarks.clone()))
                    .unwrap_or_else(|| navigation::bookmarks(self.worker.hwnd())),
                protected,
                folded_lines: Pane::ALL.map(|pane| {
                    if views[pane as usize].is_some() {
                        tab.folded_lines[pane as usize].clone()
                    } else {
                        Vec::new()
                    }
                }),
            });
        }
        let tab_order: [Vec<usize>; 2] = Pane::ALL.map(|pane| {
            self.indices_in(pane)
                .filter(|&index| {
                    self.comparison_view.as_ref().is_none_or(|comparison| {
                        !comparison.temporary.contains(&(self.tabs[index].id, pane))
                    })
                })
                .filter_map(|index| saved_indices[index])
                .collect()
        });
        let mut active_pane = Some(self.active_pane);
        if let Some(comparison) = &self.comparison_view {
            selected = comparison.selected.map(|id| {
                self.tabs
                    .iter()
                    .position(|tab| Some(tab.id) == id)
                    .and_then(|index| saved_indices[index])
            });
            let pane = [self.active_pane, self.active_pane.other()]
                .into_iter()
                .find(|&pane| {
                    self.tab().visible_in(pane)
                        && !comparison.temporary.contains(&(self.tab().id, pane))
                })
                .expect("active file retains its original view");
            active_pane = Some(pane);
            selected[pane as usize] = saved_indices[self.active];
        }
        if let Some(index) = omitted_startup {
            let pane = self.tabs[index].first_pane();
            if selected[pane as usize].is_none() {
                selected[pane as usize] = tab_order[pane as usize].last().copied();
            }
            if index == self.active {
                active_pane = [pane, pane.other()]
                    .into_iter()
                    .find(|&pane| !tab_order[pane as usize].is_empty());
                if let Some(pane) = active_pane {
                    let last = *tab_order[pane as usize].last().expect("pane has tabs");
                    active = *selected[pane as usize].get_or_insert(last);
                }
            }
        }
        let mut snapshot = Snapshot::new(active, tabs);
        snapshot.active_pane = active_pane;
        snapshot.selected = selected;
        snapshot.tab_order = tab_order;
        snapshot.split_ratio = self.split_ratio;
        snapshot.split_direction = self.split_direction;
        snapshot.theme = self.theme_source.clone();
        snapshot.user_language_sources = self.user_language_sources.clone();
        snapshot.workspace_roots = self
            .workspace
            .roots()
            .iter()
            .map(|path| path.as_os_str().encode_wide().collect())
            .collect();
        snapshot.workspace_expanded = self
            .workspace
            .expanded_folders(session::MAX_WORKSPACE_EXPANSIONS)
            .into_iter()
            .map(|paths| {
                paths
                    .into_iter()
                    .map(|path| path.as_os_str().encode_wide().collect())
                    .collect()
            })
            .collect();
        snapshot.workspace_visible = self.show_workspace;
        snapshot.document_list_visible = self.show_document_list;
        snapshot.document_map_visible = self.show_document_map;
        snapshot.project_panels_visible =
            std::array::from_fn(|index| self.projects.is_visible(index));
        Ok(snapshot)
    }

    fn apply_macro_menu(&mut self, id: u16) -> io::Result<bool> {
        let editor = self.active_editor().hwnd();
        match id {
            10001 => self.move_to_other_view()?,
            10002 => self.clone_to_other_view()?,
            MOVE_TO_NEW_INSTANCE | OPEN_IN_NEW_INSTANCE => {
                return self.open_in_new_instance(id == MOVE_TO_NEW_INSTANCE);
            }
            44100..=44103 => {
                let Some(path) = self.tab().path.as_deref() else {
                    return Ok(false);
                };
                file_ops::open_in_browser(self.window, id, path)?;
            }
            41001 => self.new_tab()?,
            41003..=41005 | 41009 | 41018 | 41024 | 41026 => return self.close_file_menu(id),
            41014 => return self.reload_tab(self.active, None, true, false),
            41007 => return self.save_all_status().map(|(_, completed)| completed),
            42001 => self
                .active_editor()
                .cut(self.editor_settings.view_options.line_copy_cut),
            42002 => self
                .active_editor()
                .copy(self.editor_settings.view_options.line_copy_cut),
            42003 => self.active_editor().undo(),
            42004 => self.active_editor().redo(),
            42005 => {
                if !clipboard_formats::paste_column_into_stream(self.window, editor)? {
                    self.active_editor().paste();
                }
            }
            42029..=42031 => {
                let text = if id == 42031 {
                    self.tab()
                        .path
                        .as_deref()
                        .and_then(Path::parent)
                        .map(|path| path.as_os_str().to_os_string())
                        .unwrap_or_default()
                } else {
                    self.tab().clipboard_name(id == 42029)
                };
                navigation::write_clipboard_os(self.window, &text)?;
            }
            42033 => self
                .require_write_access()
                .and_then(|()| self.toggle_file_read_only())?,
            COPY_OPEN_NAMES | COPY_OPEN_PATHS => self.copy_open_tabs(id == COPY_OPEN_PATHS)?,
            TAB_TO_START | TAB_TO_END | TAB_FORWARD | TAB_BACKWARD => self.move_tab_in_group(id)?,
            crate::selection_mark::STREAM | crate::selection_mark::COLUMN => {
                crate::selection_mark::toggle(editor, id);
                crate::selection_mark::sync_menu(self.window_view.menu(), editor);
            }
            id if comments::is_command(id) => {
                let syntax = self
                    .external_lexer_at(self.active)
                    .and_then(ExternalLexer::comment_syntax)
                    .or_else(|| {
                        Editor::language_id_from_legacy(self.language_type(self.active))
                            .and_then(comments::language_syntax)
                    });
                comments::command(id, editor, syntax)?;
            }
            crate::text_direction::RTL | crate::text_direction::LTR => {
                self.set_text_direction(id == crate::text_direction::RTL)?;
            }
            42028 | 42102 | 42103 => {
                self.require_write_access()?;
                if id == 42028 {
                    self.set_tab_read_only(self.active, !self.tab().read_only);
                } else {
                    for index in 0..self.tabs.len() {
                        self.set_tab_read_only(index, id == 42102);
                    }
                }
            }
            crate::date_time::SHORT | crate::date_time::LONG | crate::date_time::CUSTOM => {
                self.require_write_access()?;
                let text = crate::date_time::insert(id)?;
                let text = std::ffi::CString::new(text).map_err(io::Error::other)?;
                unsafe { SendMessageW(editor, 2170, 0, text.as_ptr() as isize) }; // SCI_REPLACESEL
            }
            42092..=42099 => {
                self.search.multi_select(id, editor);
            }
            edit_ops::REDACT_SELECTION => {
                let legacy = self
                    .tab()
                    .encoding
                    .code_page()
                    .is_some_and(|page| page != 65001);
                edit_ops::command(id, editor, legacy, self.edge_guides.last_column())?;
            }
            43002 | 43010 | 43014 | 43015 | 43048 | 43049 => {
                let command = match id {
                    43002 => FIND_NEXT,
                    43010 => FIND_PREVIOUS,
                    _ => id,
                };
                self.search.command(command, self.window, editor)?;
            }
            SWITCH_NEXT | SWITCH_PREVIOUS => {
                let (current, entries) = self.document_switcher_entries();
                // A recorded command contains only the initial direction.
                if let Some(target) =
                    self.switcher
                        .immediate_target(current, entries, id == SWITCH_PREVIOUS)
                {
                    self.activate_switcher_target(target);
                }
            }
            id if navigation::is_command(id) => {
                navigation::command(id, self.window, editor)?;
            }
            id if search::is_styled_mark(id) => search::styled_mark(id, self.window, editor)?,
            id if folding::handle_command(self.active_editor(), id) => {
                self.save_view(self.active_pane);
            }
            view_settings::WORD_WRAP => {
                let enabled = !self.character_display.enabled(id, editor);
                self.remember_word_wrap(enabled)?;
                if !enabled {
                    self.prepare_unwrap();
                }
                let editors = self.editor_handles();
                self.character_display.toggle(id, editor, editors);
                self.sync_character_display_menu(editor);
            }
            view_mode::FULL_SCREEN => {
                self.window_view.toggle(id)?;
                self.layout();
            }
            44034 => {
                let topmost = (unsafe { GetWindowLongW(self.window, GWL_EXSTYLE) } as u32
                    & WS_EX_TOPMOST)
                    != 0;
                self.set_topmost(!topmost);
            }
            view_settings::SYNC_VERTICAL | view_settings::SYNC_HORIZONTAL => {
                let enabled = self.scroll_sync.toggle(id, self.editor_handles());
                self.check_view_command(id, enabled);
            }
            45001..=45003 => {
                let editor = self.active_editor();
                if !editor.is_read_only() {
                    editor.convert_eol([0, 2, 1][usize::from(id - 45001)]);
                }
            }
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "Unsupported macro menu action",
                ));
            }
        }
        Ok(true)
    }

    fn command(&mut self, command: u16) {
        if self.markdown_preview.live() {
            // Text that an input method still holds belongs to the document first.
            self.markdown_preview.flush();
            if matches!(command, UNDO | REDO) && !self.editor_handles().contains(&unsafe { GetFocus() }) {
                self.markdown_preview.undo(command == REDO);
                return;
            }
        }
        let editor = self.active_editor().hwnd();
        // These work on the source, even when they find nothing or the caret stays.
        if matches!(
            command,
            FIND | REPLACE | FIND_NEXT | FIND_PREVIOUS | search::MARK | incremental_search::TOGGLE | navigation::GO_TO_LINE
        ) && self.preview_full()
        {
            self.set_preview_full(false);
        }
        let clipboard_message = match command {
            CUT => Some(WM_CUT),
            COPY => Some(WM_COPY),
            PASTE => Some(WM_PASTE),
            _ => None,
        };
        if let Some(message) = clipboard_message {
            let focused = unsafe { GetFocus() };
            if !focused.is_null()
                && focused != self.window
                && !self.editor_handles().contains(&focused)
            {
                if command == COPY
                    && self
                        .latest_results()
                        .is_some_and(|(_, list)| list.owns_control(focused))
                {
                    let source = unsafe { GetParent(focused) };
                    if let Err(error) =
                        self.finder_action(search::result_listbox::COPY_ROWS, Some(source))
                    {
                        show_error(self.window, "Could not copy search results", &error);
                    }
                } else {
                    unsafe { SendMessageW(focused, message, 0, 0) };
                }
                return;
            }
        }
        let incremental_command = if self.incremental_search.input_focused() {
            match command {
                FIND_NEXT => incremental_search::NEXT,
                FIND_PREVIOUS => incremental_search::PREVIOUS,
                _ => command,
            }
        } else {
            command
        };
        if incremental_command == incremental_search::TOGGLE
            || (incremental_search::UPDATE..=incremental_search::MOVE)
                .contains(&incremental_command)
        {
            self.incremental_command(incremental_command);
            return;
        }
        if matches!(command, SWITCH_NEXT | SWITCH_PREVIOUS) {
            if let Err(error) = self.open_document_switcher(command == SWITCH_PREVIOUS) {
                show_error(self.window, "Could not open the document switcher", &error);
            } else {
                macros::record_menu(command);
            }
            return;
        }
        let original = match command {
            NEW => 41001,
            CLOSE_TAB => 41003,
            CLOSE_ALL => 41004,
            CLOSE_OTHERS => 41005,
            SAVE_ALL => 41007,
            CLOSE_TABS_LEFT => 41009,
            RELOAD => 41014,
            CLOSE_TABS_RIGHT => 41018,
            CLOSE_UNCHANGED => 41024,
            CLOSE_UNPINNED => 41026,
            CUT => 42001,
            COPY => 42002,
            UNDO => 42003,
            REDO => 42004,
            PASTE => 42005,
            COPY_TAB_PATH => 42029,
            COPY_TAB_NAME => 42030,
            COPY_TAB_DIRECTORY => 42031,
            TOGGLE_FILE_READ_ONLY => 42033,
            FIND_NEXT => 43002,
            FIND_PREVIOUS => 43010,
            EOL_CRLF => 45001,
            EOL_LF => 45002,
            EOL_CR => 45003,
            TOGGLE_READ_ONLY => 42028,
            ALL_READ_ONLY => 42102,
            ALL_WRITABLE => 42103,
            TOGGLE_WRAP => view_settings::WORD_WRAP,
            TOGGLE_ALWAYS_ON_TOP => 44034,
            MOVE_TO_OTHER_VIEW => 10001,
            CLONE_TO_OTHER_VIEW => 10002,
            _ => command,
        };
        if macros::is_local_menu(original) || comments::is_command(original) {
            let recording = macros::record_menu(original);
            let mut apply = || self.apply_macro_menu(original);
            let result = if recording {
                macros::without_recording(apply)
            } else {
                apply()
            };
            if let Err(error) = result {
                show_error(self.window, "Could not complete the command", &error);
            }
            self.session_changed = true;
            self.refresh(false);
            self.schedule_function_list();
            unsafe { SetFocus(self.active_editor().hwnd()) };
            return;
        }
        if self.search.multi_select(command, editor) {
            self.refresh(false);
            unsafe { SetFocus(editor) };
            return;
        }
        if (hash_tools::FIRST..=hash_tools::LAST).contains(&command) {
            let editor = &self.panes[self.active_pane as usize].editor;
            if let Err(error) = self.hash_tools.command(command, self.window, editor) {
                show_error(self.window, "Could not generate the hash", &error);
            }
            return;
        }
        if let Some((encoding, convert)) = encoding_command(command) {
            let result = if convert || self.tab().path.is_none() {
                self.convert_encoding(encoding)
            } else {
                self.reload(Some(encoding))
            };
            if let Err(error) = result {
                show_error(
                    self.window,
                    "Could not change the document encoding",
                    &error,
                );
            }
            self.refresh(false);
            unsafe { SetFocus(editor) };
            return;
        }
        let display_command = match command {
            TOGGLE_WHITESPACE => view_settings::SHOW_WHITESPACE,
            _ => command,
        };
        if view_settings::is_display_command(display_command) {
            if display_command == view_settings::SHOW_WRAP_MARKERS {
                let previous = self.editor_settings;
                let mut updated = previous;
                updated.view_options.wrap_markers =
                    !self.character_display.enabled(display_command, editor);
                if updated != previous {
                    if let Err(error) = updated.save(previous) {
                        show_error(self.window, "Could not save wrap marker settings", &error);
                        return;
                    }
                    self.editor_settings = updated;
                }
            }
            if display_command == view_settings::SHOW_INDENT_GUIDES {
                let previous = self.editor_settings;
                let mut updated = previous;
                updated.view_options.show_indent_guides =
                    !self.character_display.enabled(display_command, editor);
                if updated != previous {
                    if let Err(error) = updated.save(previous) {
                        show_error(self.window, "Could not save indent guide settings", &error);
                        return;
                    }
                    self.editor_settings = updated;
                }
                for pane in Pane::ALL {
                    self.apply_indent_guides(self.selected_index(pane), pane);
                }
            } else {
                let editors = self.editor_handles();
                self.character_display
                    .toggle(display_command, editor, editors);
            }
            self.sync_character_display_menu(editor);
            unsafe { SetFocus(editor) };
            return;
        }
        if change_history::handle_command(self.active_editor(), command) {
            if command == change_history::CLEAR {
                let other = self.controls(self.active_pane.other()).editor.hwnd();
                unsafe { windows_sys::Win32::Graphics::Gdi::InvalidateRect(other, null(), 0) };
            }
            self.refresh(false);
            self.session_changed = true;
            unsafe { SetFocus(editor) };
            return;
        }
        if matches!(
            command,
            COMPLETE_API
                | COMPLETE_DOCUMENT
                | COMPLETE_PATH
                | SHOW_CALL_TIP
                | PREVIOUS_CALL_TIP
                | NEXT_CALL_TIP
        ) {
            if !self.completion_allowed(self.active) {
                return;
            }
            let language = self.language_type(self.active);
            let name = self.completion_language_name(self.active);
            self.completion
                .set_custom_language(language, name.as_deref());
            unsafe { SetFocus(editor) };
            let editor = &self.panes[self.active_pane as usize].editor;
            let result = match command {
                COMPLETE_API => self.completion.complete_with_settings(
                    editor,
                    language,
                    CompletionMode::Language,
                    self.editor_settings.completion(),
                ),
                COMPLETE_DOCUMENT => self.completion.complete_with_settings(
                    editor,
                    language,
                    CompletionMode::Document,
                    self.editor_settings.completion(),
                ),
                COMPLETE_PATH => self.completion.complete_path(editor),
                SHOW_CALL_TIP => self.completion.show_call_tip(editor, language),
                PREVIOUS_CALL_TIP => self.completion.cycle_call_tip(editor, language, -1),
                _ => self.completion.cycle_call_tip(editor, language, 1),
            };
            if let Err(error) = result {
                show_error(self.window, "Could not complete code assistance", &error);
            }
            return;
        }
        if navigation::is_command(command) {
            if let Err(error) = navigation::command(command, self.window, editor) {
                show_error(self.window, "Could not complete navigation", &error);
            }
            self.session_changed = true;
            self.refresh(false);
            self.schedule_function_list();
            if command != navigation::GO_TO_LINE {
                unsafe { SetFocus(editor) };
            }
            return;
        }
        if edit_ops::is_command(command) {
            let legacy_encoding = self
                .tab()
                .encoding
                .code_page()
                .is_some_and(|page| page != 65001);
            let edit = || {
                edit_ops::command(
                    command,
                    editor,
                    legacy_encoding,
                    self.edge_guides.last_column(),
                )
            };
            let result = if macros::record_menu(command) {
                macros::without_recording(edit)
            } else {
                edit()
            };
            if let Err(error) = result {
                show_error(self.window, "Could not complete the edit", &error);
            }
            self.session_changed = true;
            self.refresh(false);
            self.schedule_function_list();
            unsafe { SetFocus(editor) };
            return;
        }
        let mut macro_feedback = None;
        let mut macro_replace_stop = None;
        let last_edge = self.edge_guides.last_column();
        let editors = (editor, self.worker.hwnd());
        let window = self.window;
        let apply = |step: macros::ApplicationStep<'_>| match step {
            macros::ApplicationStep::Save => self.save(false),
            macros::ApplicationStep::NavigateTab(id) => {
                self.navigate_tab(id);
                Ok(true)
            }
            macros::ApplicationStep::Menu(id, editor) => {
                let completed = self.apply_macro_menu(id)?;
                *editor = self.active_editor().hwnd();
                Ok(completed)
            }
            macros::ApplicationStep::Search(search, undo) => {
                if let Some(projects) = search.command.file_search_in_projects() {
                    let panels = projects
                        .then(|| std::array::from_fn(|index| self.projects.is_visible(index)));
                    self.find_files.open_recorded(self.window, panels)?;
                    return self
                        .find_files
                        .run_recorded(search, self, |worker| undo.join(worker));
                }
                if matches!(search.command, search::MacroCommand::ReplaceAllOpen) {
                    if let Some(feedback) =
                        self.replace_all_open(Some(&search.options), |worker| undo.join(worker))?
                    {
                        macro_feedback = Some(feedback);
                    }
                    return Ok(true);
                }
                if matches!(
                    search.command,
                    search::MacroCommand::FindAllCurrent | search::MacroCommand::FindAllOpen
                ) {
                    self.find_all_documents(
                        matches!(search.command, search::MacroCommand::FindAllCurrent),
                        Some(&search.options),
                    )?;
                    return Ok(true);
                }
                let replace_stop = matches!(search.command, search::MacroCommand::Replace)
                    && *macro_replace_stop.get_or_insert_with(|| self.search.replace_stops());
                let (changed, result) = search.execute(
                    self.active_editor().hwnd(),
                    self.editor_handles(),
                    replace_stop,
                );
                if changed {
                    self.finish_global_replacement([self.tab().id]);
                }
                macro_feedback = Some(result?);
                Ok(true)
            }
        };
        match macros::command(command, window, editors, last_edge, apply) {
            Ok(false) => {}
            result => {
                if let Err(error) = result {
                    show_error(self.window, "Macro could not complete", &error);
                }
                self.session_changed = true;
                self.refresh(false);
                if let Some(feedback) = macro_feedback.filter(|text| !text.is_empty()) {
                    self.status
                        .set_text(status_bar::DOCUMENT_TYPE, &wide(feedback));
                }
                self.schedule_function_list();
                return;
            }
        }
        if command == search::REPLACE_ALL {
            let views = self.editor_handles();
            match self.search.replace_all(self.window, editor, views) {
                Ok(result) if result.changed => self.finish_global_replacement([self.tab().id]),
                Ok(_) => {}
                Err(error) => show_error(self.window, "Search could not complete", &error),
            }
            return;
        }
        if command == search::REPLACE_ALL_OPEN {
            if let Err(error) = self.replace_all_open(None, |_| {}) {
                show_error(self.window, "Search could not complete", &error);
            }
            return;
        }
        match self.search.command(command, self.window, editor) {
            Ok(false) => {}
            result => {
                if let Err(error) = result {
                    show_error(self.window, "Search could not complete", &error);
                }
                if command != search::PREVIEW_REFRESH {
                    self.session_changed = true;
                    self.refresh(false);
                    self.schedule_function_list();
                }
                return;
            }
        }
        match self.find_char.command(command, self.window, editor) {
            Ok(false) => {}
            result => {
                if let Err(error) = result {
                    show_error(
                        self.window,
                        "Could not find a character in that range",
                        &error,
                    );
                }
                self.session_changed = true;
                self.refresh(false);
                return;
            }
        }
        match self.column_editor.command(command, self.window, editor) {
            Ok(false) => {}
            result => {
                if let Err(error) = result {
                    show_error(self.window, "Could not apply the column edit", &error);
                }
                self.refresh(false);
                self.session_changed = true;
                self.schedule_function_list();
                return;
            }
        }
        {
            let editor = &self.panes[self.active_pane as usize].editor;
            let tab = &self.tabs[self.active];
            let result = self
                .run_commands
                .command(command, self.window, editor, || tab.clipboard_name(true));
            if self.run_commands.take_menu_changed() {
                self.refresh_run_menu();
                if let Err(error) = self.refresh_macro_shortcuts() {
                    show_error(
                        self.window,
                        "Could not update saved macro shortcuts",
                        &error,
                    );
                }
            }
            match result {
                Ok(false) => {}
                Ok(true) => return,
                Err(error) => {
                    show_error(self.window, "Could not complete the Run command", &error);
                    return;
                }
            }
        }
        let result = match command {
            workbench::MENU | workbench::PREFERENCES => {
                self.show_workbench_menu(command)
            }
            workbench::RAIL_COMPARE | workbench::RAIL_MACROS | workbench::RAIL_OVERFLOW => {
                self.show_rail_menu(command)
            }
            command if workbench::is_title_menu(command) => self.show_title_menus(command),
            workbench::RECENT_FILES => {
                let anchor = self.header.recent_anchor();
                unsafe {
                    translate_menu(self.recent_menu);
                    let selected = TrackPopupMenuEx(
                        self.recent_menu,
                        TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
                        anchor.x,
                        anchor.y,
                        self.window,
                        null(),
                    );
                    if selected != 0 {
                        PostMessageW(self.window, WM_COMMAND, selected as usize, 0);
                    }
                }
                Ok(())
            }
            workbench::TOOLBAR_COMMANDS => {
                let anchor = self.header.menu_anchor(true);
                if let Some(selected) = self.toolbar_band.commands(
                    self.window,
                    POINT {
                        x: anchor.right,
                        y: anchor.top,
                    },
                ) {
                    unsafe {
                        PostMessageW(self.window, WM_COMMAND, usize::from(selected), 0);
                    }
                }
                Ok(())
            }
            workbench::MINIMIZE | workbench::MAXIMIZE | workbench::CLOSE => {
                let action = match command {
                    workbench::MINIMIZE => SC_MINIMIZE,
                    workbench::MAXIMIZE if unsafe { IsZoomed(self.window) } != 0 => SC_RESTORE,
                    workbench::MAXIMIZE => SC_MAXIMIZE,
                    _ => SC_CLOSE,
                };
                unsafe {
                    PostMessageW(self.window, WM_SYSCOMMAND, action as usize, 0);
                }
                Ok(())
            }
            EXPORT_SHORTCUTS => self.export_shortcuts(),
            crate::internet_search::SEARCH => {
                crate::internet_search::open(self.window, self.active_editor())
            }
            crate::internet_search::CONFIGURE => crate::internet_search::configure(self.window),
            crate::url_scheme_settings::COMMAND => {
                crate::url_scheme_settings::edit(self.window, &self.url_schemes).map(|schemes| {
                    if let Some(schemes) = schemes {
                        self.url_schemes = schemes;
                        self.refresh_urls();
                    }
                })
            }
            url_links::COPY_LINK => {
                url_links::copy_at_caret(self.window, self.active_editor(), &self.url_schemes)
            }
            OPEN_SELECTED_FILE | REVEAL_SELECTED_PATH => {
                self.open_selected_path(command == REVEAL_SELECTED_PATH)
            }
            id if search::is_styled_mark(id) => search::styled_mark(id, self.window, editor),
            clipboard_formats::COPY_BINARY
            | clipboard_formats::CUT_BINARY
            | clipboard_formats::PASTE_BINARY
            | clipboard_formats::PASTE_HTML
            | clipboard_formats::PASTE_RTF => {
                clipboard_formats::command(command, self.window, editor, self.tab().encoding)
            }
            character_panel::CHARACTER_PANEL => {
                self.show_character_panel = !self.show_character_panel;
                self.check_view_command(command, self.show_character_panel);
                self.refresh(false);
                self.layout();
                Ok(())
            }
            style_configurator::COMMAND => self.configure_styles(),
            app_info::ABOUT => app_info::about(self.window).map(|license| {
                if let Some(path) = license { self.open_paths([path]); }
            }),
            updater::COMMAND => {
                self.check_for_updates();
                Ok(())
            }
            app_info::ARGUMENTS => app_info::arguments(self.window),
            app_info::DEBUG => app_info::debug(
                self.window,
                self.ui_locale.source_filename(),
                self.plugins.loaded_paths(),
            ),
            plugin_admin::COMMAND if PLUGINS_SUPPORTED => {
                let loaded: Vec<_> = self.plugins.loaded_paths().map(Path::to_owned).collect();
                plugin_admin::show(self.window, &loaded).and_then(|restart| {
                    if restart {
                        if unsafe { PostMessageW(self.window, WM_COMMAND, EXIT.into(), 0) } == 0 {
                            return Err(io::Error::last_os_error());
                        }
                        self.restart_for_plugins = true;
                    }
                    Ok(())
                })
            }
            preferences::COMMAND => self.configure_preferences(),
            crate::language_menu_editor::COMMAND => self.configure_language_menu(),
            crate::file_dialog_settings::COMMAND => self.file_dialog_settings.edit(self.window),
            crate::date_time::SETTINGS => crate::date_time::configure(self.window),
            shortcut_mapper::SHORTCUT_MAPPER => self.edit_shortcuts(),
            clipboard_history::TOGGLE => {
                let shown = !self.show_clipboard_history;
                self.clipboard_history.set_tracking(shown).map(|()| {
                    self.show_clipboard_history = shown;
                    self.check_view_command(command, shown);
                    self.layout();
                })
            }
            clipboard_history::PASTE_SELECTED => {
                if !self.active_editor().is_read_only()
                    && let Some(text) = self.clipboard_history.selected_text()
                    && let Ok(text) = std::ffi::CString::new(text)
                {
                    unsafe { SendMessageW(editor, 2170, 0, text.as_ptr() as isize) }; // SCI_REPLACESEL
                }
                Ok(())
            }
            FIND_ALL_CURRENT | FIND_ALL_OPEN => {
                self.find_all_documents(command == FIND_ALL_CURRENT, None)
            }
            OPEN_DOCUMENT_MATCH => {
                if let Err(error) = self.open_document_match() {
                    show_error(
                        self.window,
                        "Could not open the selected search result",
                        &error,
                    );
                }
                return;
            }
            search::REFINE_DOCUMENT_RESULTS
            | search::BACK_DOCUMENT_RESULTS
            | search_files::REFINE_FILE_RESULTS
            | search_files::BACK_FILE_RESULTS => {
                let result = match command {
                    search::REFINE_DOCUMENT_RESULTS => self.refine_document_results(),
                    search::BACK_DOCUMENT_RESULTS => self.search.back_document_results(),
                    search_files::REFINE_FILE_RESULTS => self.find_files.refine_results(),
                    _ => self.find_files.previous_results(),
                };
                if let Err(error) = result {
                    let results = if matches!(
                        command,
                        search::REFINE_DOCUMENT_RESULTS | search::BACK_DOCUMENT_RESULTS
                    ) {
                        self.search.results_dialog()
                    } else {
                        self.find_files.results_dialog()
                    };
                    let owner = if results.is_null() {
                        self.window
                    } else {
                        results
                    };
                    show_error(owner, "Could not update the search results", &error);
                }
                return;
            }
            search::results_panel::SHOW_DOCUMENT_RESULTS => {
                self.search.show_document_results();
                return;
            }
            search::results_panel::SHOW_FILE_RESULTS => {
                self.find_files.show_results();
                return;
            }
            search::result_groups_ui::CLEAR_ALL
            | search::result_groups_ui::TOGGLE_PURGE
            | search::result_groups_ui::TOGGLE_WRAP
            | search::result_groups_ui::TOGGLE_LINE_GROUPING => {
                let result = match command {
                    search::result_groups_ui::CLEAR_ALL => self.clear_result_groups(),
                    search::result_groups_ui::TOGGLE_WRAP => {
                        search::result_groups_ui::toggle_wrap().map(|()| self.layout())
                    }
                    search::result_groups_ui::TOGGLE_LINE_GROUPING => {
                        search::result_groups_ui::toggle_line_grouping()
                    }
                    _ => search::result_groups_ui::toggle_purge(),
                };
                if let Err(error) = result {
                    show_error(self.window, "Could not update the search results", &error);
                }
                return;
            }
            search::result_listbox::COPY_ROWS..=search::result_listbox::OPEN_PATHS
            | search::result_listbox::REMOVE_SELECTED
            | search::result_listbox::REMOVE_GROUP
            | search::result_listbox::FOLD_ALL
            | search::result_listbox::UNFOLD_ALL
            | search::result_listbox::SHOW_FILE_GROUPS
            | search::result_listbox::TOGGLE_FILE_GROUP => {
                if let Err(error) = self.finder_action(command, None) {
                    show_error(
                        self.window,
                        "Could not use the selected search results",
                        &error,
                    );
                }
                return;
            }
            editor_settings::AUTO_INDENT_OFF
            | editor_settings::AUTO_INDENT_BASIC
            | editor_settings::AUTO_INDENT_ADVANCED
            | editor_settings::TAB_WIDTH
            | editor_settings::INSERT_SPACES
            | editor_settings::AUTOMATIC_COMPLETION
            | editor_settings::PAIR_PARENTHESES..=editor_settings::URL_MODE_LAST
            | editor_settings::HISTORY_MODE_FIRST..=editor_settings::HISTORY_MODE_LAST
            | editor_settings::TRAY_MODE_FIRST..=editor_settings::TRAY_MODE_LAST
            | editor_settings::LINE_NUMBER_DYNAMIC
            | editor_settings::LINE_NUMBER_CONSTANT
            | editor_settings::APPEARANCE_FIRST..=editor_settings::APPEARANCE_LAST
            | editor_settings::CARET_WIDTH_FIRST..=editor_settings::VIRTUAL_SPACE
            | editor_settings::TAB_CLOSE_BUTTONS
            | editor_settings::TAB_INACTIVE_BUTTONS
            | editor_settings::TAB_PIN_BUTTONS
            | editor_settings::TAB_PINNED_ONLY
            | editor_settings::WRAP_INDENT_FIRST..=editor_settings::WRAP_INDENT_LAST
            | editor_settings::KEEP_SELECTION_ON_RIGHT_CLICK
            | editor_settings::SHOW_LINE_NUMBER_MARGIN
            | editor_settings::SHOW_BOOKMARK_MARGIN
            | editor_settings::CURRENT_LINE_FIRST..=editor_settings::DISTRACTION_DIVISOR
            | editor_settings::FOLD_MARKERS_FIRST..=editor_settings::FOLD_MARKERS_LAST
            | editor_settings::SMOOTH_EDITOR_FONT
            | editor_settings::EDITOR_BORDER_EDGE
            | editor_settings::LINE_COPY_CUT
            | editor_settings::DRAG_SELECTION
            | editor_settings::MULTIPLE_SELECTION
            | editor_settings::COLUMN_TO_MULTI
            | editor_settings::EOL_APPEARANCE_FIRST..=editor_settings::EOL_APPEARANCE_LAST => {
                self.change_editor_settings(command)
            }
            edge_guides::SET_COLUMNS | edge_guides::TOGGLE_BACKGROUND => {
                self.change_edge_guides(command)
            }
            RECOVERY_REMEMBER..=BACKUP_ADJACENT => self.change_recovery_settings(command),
            UI_LANGUAGE => self.choose_ui_language(),
            document_info::SUMMARY => document_info::show_summary(
                self.window,
                self.active_editor(),
                self.tab().path.as_deref(),
            ),
            QUICK_SWITCH => {
                let (_, entries) = self.document_switcher_entries();
                crate::quick_open::open(
                    self.window,
                    workbench::Palette::new(&self.app_theme),
                    entries,
                )
                .map(|target| {
                    if let Some(target) = target {
                        self.activate_switcher_target(target);
                    }
                    unsafe {
                        SetFocus(self.active_editor().hwnd());
                    }
                })
            }
            crate::command_finder::COMMAND => crate::command_finder::open(
                self.window,
                workbench::Palette::new(&self.app_theme),
                self.window_view.menu(),
            )
            .map(|command| unsafe {
                // Commands work on the editor, as after a click on a menu.
                SetFocus(self.active_editor().hwnd());
                if let Some(command) = command {
                    PostMessageW(self.window, WM_COMMAND, command.into(), 0);
                }
            }),
            OPEN => self
                .choose_document_files(self.window, FileDialogPurpose::Open)
                .map(|selection| self.open_paths(selection.paths)),
            RECENT_OPEN_ALL => {
                let paths = self
                    .recent
                    .as_ref()
                    .map_or_else(Vec::new, |recent| recent.paths().to_vec());
                let mut first_error = None;
                for path in paths.into_iter().rev() {
                    if let Err(error) = self.open_file_or_session(path) {
                        first_error.get_or_insert(error);
                    }
                }
                first_error.map_or(Ok(()), Err)
            }
            RECENT_CLEAR => {
                self.change_recent(RecentFiles::clear);
                Ok(())
            }
            RECENT_LIMIT_CUSTOM => self.choose_recent_limit(),
            id if (RECENT_PATH_START..RECENT_PATH_START + recent::MAX_LIMIT as u16)
                .contains(&id) =>
            {
                let path = self.recent.as_ref().and_then(|recent| {
                    recent
                        .paths()
                        .get(usize::from(id - RECENT_PATH_START))
                        .cloned()
                });
                path.map_or(Ok(()), |path| self.open_file_or_session(path))
            }
            id if (RECENT_LIMIT_START..RECENT_LIMIT_START + RECENT_LIMITS.len() as u16)
                .contains(&id) =>
            {
                let limit = RECENT_LIMITS[usize::from(id - RECENT_LIMIT_START)];
                self.change_recent(|recent| recent.set_limit(limit));
                Ok(())
            }
            FIND_IN_FILES | search::SWITCH_TO_FILES => {
                // From the Find dialog's tab, Find in Files opens in its place.
                let handed = (command == search::SWITCH_TO_FILES)
                    .then(|| self.search.hand_over())
                    .flatten();
                search::hand_over_origin(handed.as_ref().map(|(origin, _)| *origin));
                let directory = self
                    .tab()
                    .path
                    .as_deref()
                    .and_then(Path::parent)
                    .map(Path::to_owned);
                let opened = self.find_files.open(self.window, directory.as_deref());
                search::hand_over_origin(None);
                if let Err(error) = opened {
                    show_error(self.window, "Could not open Find in Files", &error);
                } else if let Some((_, text)) = handed {
                    // Shown in place before the Find dialog goes, so it never blinks.
                    self.find_files.take_over(&text);
                    self.search.finish_hand_over();
                }
                return;
            }
            search_files::SWITCH_TO_FIND
            | search_files::SWITCH_TO_REPLACE
            | search_files::SWITCH_TO_MARK => {
                // From a tab of Find in Files, the Find dialog opens in its place.
                let Some((origin, text)) = self.find_files.hand_over() else {
                    return;
                };
                let page = match command {
                    search_files::SWITCH_TO_FIND => FIND,
                    search_files::SWITCH_TO_REPLACE => REPLACE,
                    _ => search::MARK,
                };
                let editor = self.active_editor().hwnd();
                search::hand_over_origin(Some(origin));
                let shown = self.search.command(page, self.window, editor);
                search::hand_over_origin(None);
                match shown {
                    Ok(_) => {
                        self.search.take_over(&text);
                        self.find_files.finish_hand_over();
                    }
                    Err(error) => show_error(self.window, "Search could not complete", &error),
                }
                return;
            }
            search_files::USE_ACTIVE_DIRECTORY => {
                self.find_files
                    .fill_active_directory(self.tab().path.as_deref());
                return;
            }
            search_files::FIND_IN_PROJECTS => {
                let panels = std::array::from_fn(|index| self.projects.is_visible(index));
                if let Err(error) = self.find_files.open_projects(self.window, panels) {
                    show_error(self.window, "Could not open Find in Projects", &error);
                }
                return;
            }
            id if (projects::FIND_IN_PANEL_FIRST..projects::FIND_IN_PANEL_FIRST + 3)
                .contains(&id) =>
            {
                let panel = usize::from(id - projects::FIND_IN_PANEL_FIRST);
                let panels = std::array::from_fn(|index| self.projects.is_visible(index));
                if let Err(error) =
                    self.find_files
                        .open_projects_selected(self.window, panels, panel)
                {
                    show_error(self.window, "Could not open Find in Projects", &error);
                }
                return;
            }
            OPEN_FILE_MATCH => self.open_file_match(),
            id @ (crate::results_navigation::FOCUS
            | crate::results_navigation::NEXT
            | crate::results_navigation::PREVIOUS) => self.navigate_results(id),
            SAVE | SAVE_AS => self.save(command == SAVE_AS).map(|saved| {
                if command == SAVE && saved {
                    macros::record_menu(41006);
                }
            }),
            SAVE_COPY_AS => self.save_copy_as(),
            SET_PASSWORD => self.set_password(),
            REMOVE_PASSWORD => self.remove_password(),
            workbench::RAIL_PROTECTION | workbench::FILE_PROTECTION => self.protection_button(command),
            UNLOCK_DOCUMENT => {
                self.unlock_prompted = Some(self.tab().id);
                self.unlock_tab(self.active).map(drop)
            }
            LOAD_SESSION => self.load_named_session(),
            SAVE_SESSION => self.save_named_session(),
            PAGE_SETUP => self.printing.page_setup(self.window),
            PRINT_SELECTION => {
                let title = self.tab().name();
                let path = self.tab().path.clone();
                self.printing.set_document_path(path.as_deref());
                self.printing.print_selection(self.window, editor, &title)
            }
            PRINT | PRINT_NOW => {
                let title = self.tab().name();
                let path = self.tab().path.clone();
                self.printing.set_document_path(path.as_deref());
                self.printing
                    .print(self.window, editor, &title, command == PRINT)
            }
            RENAME_FILE => self.rename_file(),
            DELETE_FILE => self.delete_file(),
            OPEN_FOLDER_WORKSPACE => self.choose_workspace_root(),
            CONTAINING_FOLDER_WORKSPACE => self.reveal_current_file_in_workspace(),
            OPEN_CONTAINING_FOLDER
            | OPEN_DEFAULT_VIEWER
            | OPEN_COMMAND_PROMPT
            | OPEN_POWERSHELL => {
                let mode = match command {
                    OPEN_CONTAINING_FOLDER => OpenWith::Explorer,
                    OPEN_DEFAULT_VIEWER => OpenWith::DefaultViewer,
                    OPEN_COMMAND_PROMPT => OpenWith::CommandPrompt,
                    _ => OpenWith::PowerShell,
                };
                self.current_path()
                    .and_then(|path| file_ops::open(self.window, path, mode))
            }
            window_manager::COMMAND => self.open_window_manager(),
            window_manager::SORT_FIRST..=window_manager::SORT_LAST => {
                self.sort_window_tabs(command)
            }
            window_manager::DOCUMENT_FIRST..=window_manager::DOCUMENT_LAST => {
                let pane = self.active_pane;
                let position = usize::from(command - window_manager::DOCUMENT_FIRST);
                let target = self.indices_in(pane).nth(position);
                if let Some(index) = target {
                    self.activate_in(index, pane);
                }
                Ok(())
            }
            PIN_TAB => self.toggle_tab_pin(self.active),
            TOGGLE_TAB_BARS | TOGGLE_STATUS_BAR | TOGGLE_TOOLBAR | TOGGLE_MENU_BAR => {
                self.toggle_shell_bar(command)
            }
            TOOLBAR_ICONS_FIRST..=TOOLBAR_ICONS_LAST => {
                let choice = ToolbarIcons::CHOICES[usize::from(command - TOOLBAR_ICONS_FIRST)];
                self.set_toolbar_icons(choice)
            }
            FOCUS_OPEN_EDITORS => {
                let tabs = self.controls(self.active_pane).tabs;
                if unsafe { IsWindowVisible(tabs) } != 0 {
                    unsafe { SetFocus(tabs) };
                }
                Ok(())
            }
            view_mode::POST_IT | view_mode::DISTRACTION_FREE | view_mode::LEAVE_SPECIAL_VIEW => {
                self.window_view.toggle(command).map(|()| {
                    self.layout();
                    unsafe { SetFocus(self.active_editor().hwnd()) };
                })
            }
            ZOOM_IN | ZOOM_OUT | RESTORE_ZOOM | SYNC_ZOOM => {
                if command == SYNC_ZOOM {
                    self.sync_zoom = !self.sync_zoom;
                    self.check_view_command(SYNC_ZOOM, self.sync_zoom);
                } else {
                    let message = match command {
                        ZOOM_IN => 2333,  // SCI_ZOOMIN
                        ZOOM_OUT => 2334, // SCI_ZOOMOUT
                        _ => SCI_SETZOOM,
                    };
                    unsafe { SendMessageW(editor, message, 0, 0) };
                }
                self.sync_zoom_from(self.active_pane);
                for pane in Pane::ALL {
                    self.controls(pane).editor.refresh_line_number_margin();
                }
                Ok(())
            }
            TOGGLE_WORKSPACE => {
                self.set_workspace_visible(!self.show_workspace);
                Ok(())
            }
            document_list::DOCUMENT_LIST => {
                self.set_document_list_visible(!self.show_document_list);
                Ok(())
            }
            document_map::DOCUMENT_MAP => {
                self.show_document_map = !self.show_document_map;
                self.check_view_command(command, self.show_document_map);
                self.layout();
                self.session_changed = true;
                Ok(())
            }
            id if (projects::FIRST_PANEL..projects::FIRST_PANEL + projects::PANEL_COUNT as u16)
                .contains(&id) =>
            {
                self.toggle_project_panel(usize::from(id - projects::FIRST_PANEL))
            }
            id if (projects::OPEN_FILE_FIRST
                ..projects::OPEN_FILE_FIRST + projects::PANEL_COUNT as u16)
                .contains(&id) =>
            {
                let panel = usize::from(id - projects::OPEN_FILE_FIRST);
                self.projects
                    .selected_file(panel)
                    .and_then(|path| path.map_or(Ok(()), |path| self.open(path)))
            }
            document_list::CLOSE_SELECTED
            | document_list::CLOSE_OTHERS
            | document_list::COPY_NAMES
            | document_list::TOGGLE_GROUPS
            | document_list::TOGGLE_EXTENSION
            | document_list::TOGGLE_FOLDER
            | document_list::SAVE_COLUMNS
            | document_list::COPY_PATHS => self.document_list_action(command),
            TOGGLE_MONITORING => self.toggle_monitoring(),
            REFRESH_WORKSPACE => self.workspace.refresh(),
            REMOVE_WORKSPACE_ROOT => {
                self.session_changed |= self.workspace.remove_selected_root();
                Ok(())
            }
            REVEAL_WORKSPACE_FILE => {
                let result = self.current_path().map(Path::to_owned);
                result.and_then(|path| {
                    if self.workspace.reveal(&path)? {
                        self.set_workspace_visible(true);
                    }
                    Ok(())
                })
            }
            REOPEN_TAB => self.reopen_tab(),
            tab_colors::CLEAR..=tab_colors::LAST => {
                self.set_tab_color(command.checked_sub(tab_colors::FIRST).map(|id| id as u8));
                Ok(())
            }
            TOGGLE_FUNCTION_LIST => self.toggle_function_list(),
            compare::FIRST => {
                self.clear_comparison();
                self.compare.first = Some(self.tab().id);
                self.refresh(false);
                Ok(())
            }
            workbench::COMPARE_CLOSE => self.close_comparison_view().map(|()| {
                self.compare.first = None;
            }),
            compare::CLEAR => {
                self.clear_comparison();
                self.compare.first = None;
                self.refresh(false);
                Ok(())
            }
            compare::NEXT | compare::PREVIOUS => {
                let editors = [&self.panes[0].editor, &self.panes[1].editor];
                if self.compare.navigate(command == compare::NEXT, editors) {
                    self.refresh(false);
                }
                Ok(())
            }
            id if let Some((_, algorithm, _, _)) =
                compare::ALGORITHMS.iter().find(|entry| entry.0 == id) =>
            {
                self.compare_documents(*algorithm)
            }
            file_ops::DEFAULT_BROWSER => self.view_in_browser(),
            markdown_preview::COMMAND => self.toggle_markdown_preview(),
            markdown_preview::FULL_COMMAND => self.toggle_full_preview(),
            markdown_preview::EDIT_COMMAND => self.toggle_preview_editing(),
            markdown_preview::STYLE_MENU..=markdown_preview::MORE_MENU => self.format_preview(command),
            workbench::FILE_PREVIEW | workbench::RAIL_PREVIEW => {
                self.toggle_markdown_preview().map(|()| {
                    unsafe { SetFocus(self.active_editor().hwnd()) };
                })
            }
            function_list::FOCUS_COMMAND => {
                let result = if self.show_function_list {
                    Ok(())
                } else {
                    self.toggle_function_list()
                };
                result.map(|()| self.function_list.focus())
            }
            FOCUS_OTHER_VIEW => {
                let pane = self.active_pane.other();
                if let Some(index) = self.selected_index(pane) {
                    self.activate_in(index, pane);
                }
                Ok(())
            }
            AUTO_LANGUAGE => {
                self.set_language_selection(self.active, None, None);
                Ok(())
            }
            id if let Some(lexer) = self
                .plugins
                .external_lexers()
                .iter()
                .find(|lexer| lexer.command() == id) =>
            {
                self.set_language_selection(self.active, Some(lexer.name().to_owned()), None);
                Ok(())
            }
            LOAD_THEME => self.load_theme_dialog(),
            MANAGE_USER_LANGUAGES => self.manage_user_languages(),
            IMPORT_USER_LANGUAGE => self.import_user_language_dialog(),
            id if (FIRST_USER_LANGUAGE..FIRST_USER_LANGUAGE + MAX_USER_LANGUAGES as u16)
                .contains(&id) =>
            {
                let Some(language) = self.user_languages.get((id - FIRST_USER_LANGUAGE) as usize)
                else {
                    return;
                };
                self.set_language_selection(self.active, None, Some(language.name().to_owned()));
                Ok(())
            }
            NEXT_TAB | PREVIOUS_TAB | macros::TAB_FIRST..=macros::TAB_PREVIOUS => {
                let original = match command {
                    NEXT_TAB => macros::TAB_NEXT,
                    PREVIOUS_TAB => macros::TAB_PREVIOUS,
                    id => id,
                };
                if macros::record_menu(original) {
                    macros::without_recording(|| self.navigate_tab(original));
                } else {
                    self.navigate_tab(original);
                }
                Ok(())
            }
            id if id >= FIRST_THEME => {
                let Some((name, _)) = Theme::bundled().nth((id - FIRST_THEME) as usize) else {
                    return;
                };
                self.set_theme(
                    if id == FIRST_THEME {
                        ThemeSource::Default
                    } else {
                        ThemeSource::Bundled(name.to_owned())
                    },
                    true,
                )
            }
            id if id >= FIRST_LANGUAGE => {
                let Some((language, _)) =
                    Editor::supported_languages().nth((id - FIRST_LANGUAGE) as usize)
                else {
                    return;
                };
                self.set_language_selection(self.active, Some(language.to_owned()), None);
                Ok(())
            }
            SELECT_ALL if self.markdown_preview.enabled()
                && unsafe { GetFocus() } == self.markdown_preview.hwnd() =>
            {
                self.markdown_preview.select_all();
                Ok(())
            }
            SELECT_ALL => {
                let edit = || self.active_editor().select_all();
                if macros::record_menu(42007) {
                    macros::without_recording(edit);
                } else {
                    edit();
                }
                self.session_changed = true;
                Ok(())
            }
            _ => return,
        };
        if let Err(error) = result {
            let context = if matches!(command, SAVE | SAVE_AS | SAVE_ALL | SAVE_COPY_AS) {
                "Could not save the file"
            } else {
                "Could not complete the command"
            };
            show_error(self.window, context, &error);
        }
        self.refresh(false);
        self.schedule_function_list();
        if !matches!(
            command,
            crate::results_navigation::FOCUS | function_list::FOCUS_COMMAND
        ) {
            unsafe { SetFocus(self.active_editor().hwnd()) };
        }
    }

    fn tray_callback(&mut self, wparam: WPARAM, lparam: LPARAM) {
        let Some(action) = self.tray.callback(wparam, lparam) else {
            return;
        };
        if action == tray::Action::CloseIcon {
            if self.tray.close_icon() {
                unsafe { PostMessageW(self.window, WM_CLOSE, 0, 0) };
            }
            return;
        }
        self.tray.restore();
        match action {
            tray::Action::Open => self.command(OPEN),
            tray::Action::FindInFiles => self.command(FIND_IN_FILES),
            tray::Action::New => self.command(NEW),
            tray::Action::NewAndPaste => {
                if self.tab().path.is_none() && self.active_editor().is_empty() {
                    self.command(PASTE);
                } else {
                    match self.new_tab() {
                        Ok(()) => self.command(PASTE),
                        Err(error) => show_error(self.window, "Could not create the tab", &error),
                    }
                }
            }
            _ => {}
        }
    }

    fn incremental_command(&mut self, command: u16) {
        use search::IncrementalDirection;
        let direction = match command {
            incremental_search::CLOSE => {
                for editor in self.editor_handles() {
                    search::clear_incremental(editor);
                }
                self.incremental_search.set_open(false);
                self.layout();
                unsafe { SetFocus(self.active_editor().hwnd()) };
                return;
            }
            incremental_search::MOVE => {
                let mut settings = self.incremental_search.settings();
                settings.top = !settings.top;
                if let Err(error) = self.save_incremental_settings(settings) {
                    self.incremental_search.feedback(&error.to_string());
                }
                self.layout();
                return;
            }
            incremental_search::TOGGLE if !self.incremental_search.input_focused() => {
                self.incremental_search.set_open(true);
                self.layout();
                if !self.incremental_search.dialog().is_null() {
                    self.incremental_search.focus();
                }
                IncrementalDirection::Current
            }
            incremental_search::TOGGLE | incremental_search::NEXT => IncrementalDirection::Next,
            incremental_search::PREVIOUS => IncrementalDirection::Previous,
            _ => IncrementalDirection::Current,
        };
        if self.incremental_search.dialog().is_null() {
            return;
        }
        if let Err(error) = self.save_incremental_settings(self.incremental_search.settings()) {
            self.incremental_search
                .apply_settings(self.editor_settings.incremental_search);
            self.incremental_search.feedback(&error.to_string());
            return;
        }
        let result = self.incremental_search.options().and_then(|options| {
            search::incremental(self.active_editor().hwnd(), &options, direction)
        });
        match result {
            Ok(message) => self.incremental_search.feedback(&message),
            Err(error) => self.incremental_search.feedback(&error.to_string()),
        }
        self.refresh(false);
    }

    fn save_incremental_settings(
        &mut self,
        settings: incremental_search::Settings,
    ) -> io::Result<()> {
        let previous = self.editor_settings;
        if settings != previous.incremental_search {
            let updated = Settings {
                incremental_search: settings,
                ..previous
            };
            updated.save(previous)?;
            self.editor_settings = updated;
            self.incremental_search.apply_settings(settings);
        }
        Ok(())
    }

    fn edit_shortcuts(&mut self) -> io::Result<()> {
        if let Some(mapper) = &mut self.shortcut_mapper
            && mapper.edit(self.window)?
        {
            self.plugin_events.borrow_mut().extend(
                mapper
                    .take_plugin_changes()
                    .into_iter()
                    .map(|(id, key)| PluginEvent::shortcut(id, key)),
            );
            mapper.update_menu(self.window_view.menu())?;
            unsafe { DrawMenuBar(self.window) };
            self.refresh_macro_shortcuts()?;
        }
        Ok(())
    }

    fn refresh_macro_shortcuts(&self) -> io::Result<()> {
        let bindings = [
            self.shortcut_mapper.as_ref().map(ShortcutMapper::table),
            self.run_commands.accelerators(),
        ]
        .into_iter()
        .flatten()
        .flat_map(|table| table.bindings())
        .collect();
        macros::refresh_accelerators(bindings)
    }

    fn replace_all_open(
        &mut self,
        options: Option<&search::MacroOptions>,
        before_change: impl FnMut(HWND),
    ) -> io::Result<Option<String>> {
        let views = self.editor_handles();
        let worker = &self.worker;
        let sources = self.tabs.iter().filter_map(|tab| {
            if tab.read_only || tab.monitoring || is_read_only_file(tab.path.as_deref()) {
                return None;
            }
            worker.attach_document(tab.document);
            (!worker.is_read_only()).then(|| SearchDocument {
                buffer_id: tab.id,
                label: tab.search_label(),
                path: None,
                saved: None,
                editor: worker.hwnd(),
            })
        });
        let result =
            self.search
                .replace_all_open(self.window, views, sources, options, before_change)?;
        if !result.changed_buffers.is_empty() {
            self.finish_global_replacement(result.changed_buffers);
        }
        Ok(result.feedback)
    }

    fn finish_global_replacement(&mut self, ids: impl IntoIterator<Item = usize>) {
        for id in ids {
            let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else {
                continue;
            };
            let tab = &self.tabs[index];
            self.worker.attach_document(tab.document);
            let modified = tab.pending_save || self.worker.is_modified();
            let was_modified = tab.modified;
            if self.update_untitled_caption(index, None) || modified != was_modified {
                self.update_tab_label(index, modified);
            }
            self.plugin_events
                .borrow_mut()
                .push(PluginEvent::source(NPPN_GLOBALMODIFIED, 0, id));
        }
        self.session_changed = true;
        self.refresh(false);
        self.schedule_function_list();
        self.schedule_urls();
        self.search.schedule_preview();
        if self.show_document_map {
            self.document_map.refresh_styles();
        }
    }

    fn plugin_message(&mut self, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        let by_id = || self.tabs.iter().find(|tab| tab.id == wparam);
        let pointer_access = || unsafe { InSendMessageEx(null_mut()) == ISMEX_NOSEND };
        if message == plugin_api::NPPM_ADDSCNMODIFIEDFLAGS {
            let editors = self.editor_handles();
            return Some(
                self.plugin_host
                    .add_scintilla_modified_flags(lparam, editors),
            );
        }
        if matches!(
            message,
            plugin_api::NPPM_GETEXTERNALLEXERAUTOINDENTMODE
                | plugin_api::NPPM_SETEXTERNALLEXERAUTOINDENTMODE
        ) {
            if !pointer_access() {
                return Some(0);
            }
            let result = unsafe {
                plugin_api::external_indent_message(
                    self.plugins.external_lexers(),
                    message,
                    wparam,
                    lparam,
                )
            };
            if result != 0 && message == plugin_api::NPPM_SETEXTERNALLEXERAUTOINDENTMODE {
                for pane in Pane::ALL {
                    if let Some(index) = self.selected_index(pane) {
                        self.configure_editing(index, pane);
                    }
                }
            }
            return Some(result);
        }
        if message == plugin_api::NPPM_ISDARKMODEENABLED {
            return Some(self.app_theme.dark() as LRESULT);
        }
        if message == plugin_api::NPPM_DARKMODESUBCLASSANDTHEME {
            return Some(if pointer_access() {
                self.app_theme
                    .apply_plugin_theme(lparam as HWND, wparam as u32) as LRESULT
            } else {
                0
            });
        }
        if message == plugin_api::NPPM_GETDARKMODECOLORS {
            let colors = lparam as *mut dark_mode::Colors;
            if pointer_access()
                && wparam == std::mem::size_of::<dark_mode::Colors>()
                && !colors.is_null()
                && colors.is_aligned()
            {
                unsafe { colors.write(self.app_theme.colors()) };
                return Some(1);
            }
            return Some(0);
        }
        if plugin_session::is_pointer_message(message) {
            if !pointer_access() {
                return Some(0);
            }
            if let Some(result) = unsafe { plugin_session::query(message, wparam, lparam) } {
                return Some(result);
            }
            if self.closing {
                return Some(0);
            }
            if message == plugin_session::NPPM_LOADSESSION {
                return Some(
                    unsafe { plugin_session::path(lparam) }
                        .and_then(|path| session_xml::read(&path).ok())
                        .is_some_and(|snapshot| self.apply_snapshot(snapshot, false).is_ok())
                        as isize,
                );
            }
            let result = unsafe { plugin_session::save_request(message, lparam) }
                .and_then(|request| self.save_plugin_session(request).ok());
            return Some(result.unwrap_or(0));
        }
        if let Some(result) = unsafe {
            self.plugin_host
                .message(message, wparam, lparam, pointer_access())
        } {
            if result != 0
                && matches!(
                    message,
                    plugin_api::NPPM_DMMREGASDCKDLG
                        | plugin_api::NPPM_DMMSHOW
                        | plugin_api::NPPM_DMMHIDE
                        | plugin_api::NPPM_DMMVIEWOTHERTAB
                )
            {
                self.layout();
                if message == plugin_api::NPPM_DMMREGASDCKDLG {
                    self.plugin_host.apply_dock_theme(&self.app_theme);
                }
            }
            return Some(result);
        }
        if let Some(result) =
            plugin_api::editor_option_message(message, lparam, self.editor_handles())
        {
            return Some(result);
        }
        Some(match message {
            NPPM_GETENABLETHEMETEXTUREFUNC_DEPRECATED if pointer_access() => {
                windows_sys::Win32::UI::Controls::EnableThemeDialogTexture as *const () as LRESULT
            }
            NPPM_TRIGGERTABBARCONTEXTMENU if !self.closing => {
                let pane = Pane::ALL.get(wparam).copied().unwrap_or(self.active_pane);
                let index = usize::try_from(lparam)
                    .ok()
                    .and_then(|position| self.indices_in(pane).nth(position));
                let mut cursor = POINT::default();
                (unsafe { GetCursorPos(&mut cursor) } != 0
                    && index
                        .is_some_and(|index| self.show_tab_context_at(index, pane, cursor).is_ok()))
                    as LRESULT
            }
            NPPM_GETTOOLBARICONSETCHOICE => self.toolbar.choice() as LRESULT,
            plugin_api::NPPM_LAUNCHFINDINFILESDLG if pointer_access() && !self.closing => {
                if let Some(request) = unsafe { plugin_api::find_in_files_request(wparam, lparam) }
                {
                    let directory = self
                        .tab()
                        .path
                        .as_deref()
                        .and_then(Path::parent)
                        .map(Path::to_owned);
                    return Some(
                        self.find_files
                            .open_with_options(
                                self.window,
                                directory.as_deref(),
                                request.directory.as_deref(),
                                request.filters.as_deref(),
                            )
                            .is_ok() as LRESULT,
                    );
                }
                0
            }
            plugin_api::NPPM_GETFILENAMEATCURSOR if pointer_access() => unsafe {
                plugin_api::file_name_at_cursor(self.active_editor(), wparam, lparam)
            },
            plugin_api::NPPM_SETLINENUMBERWIDTHMODE => match lparam {
                0 => self
                    .change_editor_settings(editor_settings::LINE_NUMBER_DYNAMIC)
                    .is_ok() as LRESULT,
                1 => self
                    .change_editor_settings(editor_settings::LINE_NUMBER_CONSTANT)
                    .is_ok() as LRESULT,
                _ => 0,
            },
            plugin_api::NPPM_GETLINENUMBERWIDTHMODE => {
                self.active_editor().line_number_width_mode()
            }
            plugin_api::NPPM_GETOPENFILENAMES_DEPRECATED
            | plugin_api::NPPM_GETOPENFILENAMESPRIMARY_DEPRECATED
            | plugin_api::NPPM_GETOPENFILENAMESSECOND_DEPRECATED
                if pointer_access() =>
            {
                let paths = Pane::ALL
                    .into_iter()
                    .filter(|pane| match message {
                        plugin_api::NPPM_GETOPENFILENAMESPRIMARY_DEPRECATED => {
                            *pane == Pane::Primary
                        }
                        plugin_api::NPPM_GETOPENFILENAMESSECOND_DEPRECATED => {
                            *pane == Pane::Secondary
                        }
                        _ => true,
                    })
                    .flat_map(|pane| self.indices_in(pane))
                    .map(|index| {
                        let tab = &self.tabs[index];
                        tab.path
                            .as_ref()
                            .map_or_else(|| wide(tab.name()), |path| wide(path.as_os_str()))
                    });
                unsafe { plugin_api::write_open_file_names(wparam, lparam, paths) }
            }
            plugin_api::NPPM_MAKECURRENTBUFFERDIRTY if !self.closing => {
                self.tabs[self.active].pending_save = true;
                self.session_changed = true;
                self.refresh(false);
                1
            }
            plugin_api::NPPM_SHOWDOCLIST if !self.closing => {
                self.set_document_list_visible(lparam != 0);
                1
            }
            plugin_api::NPPM_ISDOCLISTSHOWN => {
                (unsafe { IsWindowVisible(self.document_list.hwnd()) }) as LRESULT
            }
            plugin_api::NPPM_DOCLISTDISABLEEXTCOLUMN
            | plugin_api::NPPM_DOCLISTDISABLEPATHCOLUMN
                if !self.closing =>
            {
                let column = if message == plugin_api::NPPM_DOCLISTDISABLEEXTCOLUMN {
                    1
                } else {
                    2
                };
                self.document_list.set_column_hidden(column, lparam != 0) as LRESULT
            }
            plugin_api::NPPM_ISAUTOINDENTON => self.editor_settings.indent_mode as LRESULT,
            plugin_api::NPPM_SETUNTITLEDNAME if pointer_access() && !self.closing => {
                let index = if wparam == 0 || wparam == usize::MAX {
                    Some(self.active)
                } else {
                    self.tabs.iter().position(|tab| tab.id == wparam)
                };
                index
                    .zip(unsafe { plugin_api::untitled_name(lparam) })
                    .is_some_and(|(index, name)| {
                        self.set_untitled_name(index, &name).unwrap_or(false)
                    }) as LRESULT
            }
            plugin_api::NPPM_CREATESCINTILLAHANDLE if pointer_access() && !self.closing => {
                self.plugin_host.create_scintilla(lparam as HWND)
            }
            plugin_api::NPPM_DESTROYSCINTILLAHANDLE_DEPRECATED => 1,
            plugin_api::NPPM_HIDETOOLBAR => {
                let visible = !self.toolbar_hidden();
                let hide = lparam == 1;
                if self.hide_toolbar != hide {
                    self.hide_toolbar = hide;
                    self.layout();
                }
                visible as LRESULT
            }
            plugin_api::NPPM_ISTOOLBARHIDDEN => self.toolbar_hidden() as LRESULT,
            plugin_api::NPPM_ADDTOOLBARICON_DEPRECATED
            | plugin_api::NPPM_ADDTOOLBARICON_FORDARKMODE
                if pointer_access() && !self.closing && lparam != 0 =>
            {
                let Ok(id) = u16::try_from(wparam) else {
                    return Some(0);
                };
                let pointer = lparam as *const plugin_api::ToolbarIcons;
                if !pointer.is_aligned() {
                    return Some(0);
                }
                let icons = unsafe { &*pointer };
                let dark_icon = if message == plugin_api::NPPM_ADDTOOLBARICON_FORDARKMODE {
                    unsafe { (*(lparam as *const plugin_api::ToolbarIconsWithDarkMode)).dark_icon }
                } else {
                    null_mut()
                };
                let label = self
                    .plugins
                    .menus()
                    .flat_map(|(_, items)| items.iter())
                    .find_map(|item| {
                        if let MenuItem::Command {
                            id: candidate,
                            label,
                            ..
                        } = item
                            && *candidate == id
                        {
                            Some(
                                String::from_utf16_lossy(label)
                                    .trim_end_matches('\0')
                                    .to_owned(),
                            )
                        } else {
                            None
                        }
                    })
                    .unwrap_or_else(|| format!("Plugin command {id}"));
                let added = self
                    .toolbar
                    .add_plugin_button(id, icons.bitmap, icons.icon, dark_icon, &label)
                    .is_ok();
                if added {
                    self.layout();
                }
                added as LRESULT
            }
            plugin_api::NPPM_CREATELEXER if pointer_access() && !self.closing => unsafe {
                plugin_api::create_lexer(lparam)
            },
            plugin_api::NPPM_GETNBUSERLANG if pointer_access() => {
                let output = lparam as *mut i32;
                if !output.is_aligned() {
                    return Some(0);
                }
                if !output.is_null() {
                    unsafe { output.write(i32::from(FIRST_USER_LANGUAGE)) };
                }
                self.user_languages.len() as LRESULT
            }
            plugin_api::NPPM_GETNATIVELANGFILENAME if pointer_access() || lparam == 0 => {
                let Some(name) = self.native_language_filename.as_deref().map(str::as_bytes) else {
                    return Some(0);
                };
                if lparam != 0 {
                    if wparam <= name.len() {
                        return Some(0);
                    }
                    let output = lparam as *mut u8;
                    unsafe {
                        std::ptr::copy_nonoverlapping(name.as_ptr(), output, name.len());
                        output.add(name.len()).write(0);
                    }
                }
                name.len() as LRESULT
            }
            plugin_api::NPPM_GETEDITORDEFAULTFOREGROUNDCOLOR
            | plugin_api::NPPM_GETEDITORDEFAULTBACKGROUNDCOLOR => {
                plugin_api::editor_default_color(self.active_editor().hwnd(), message)
            }
            plugin_api::NPPM_GETSHORTCUTBYCMDID if pointer_access() && lparam != 0 => {
                if let Some(key) = u16::try_from(wparam)
                    .ok()
                    .and_then(|id| self.shortcut_mapper.as_ref()?.plugin_shortcut(id))
                {
                    unsafe { (lparam as *mut ShortcutKey).write(key) };
                    1
                } else {
                    0
                }
            }
            // Portable updates are user-initiated.
            NPPM_DISABLEAUTOUPDATE => 1,
            NPPM_REMOVESHORTCUTBYCMDID if !self.closing => {
                let removed = u16::try_from(wparam)
                    .ok()
                    .and_then(|id| self.shortcut_mapper.as_mut()?.remove_fixed(id).ok())
                    .unwrap_or(false);
                if removed && let Some(mapper) = &self.shortcut_mapper {
                    let _ = mapper.update_menu(self.window_view.menu());
                    unsafe { DrawMenuBar(self.window) };
                    let _ = self.refresh_macro_shortcuts();
                }
                removed as LRESULT
            }
            NPPM_GETCURRENTSCINTILLA if pointer_access() && lparam != 0 => {
                unsafe { (lparam as *mut i32).write(self.active_pane as i32) };
                1
            }
            NPPM_GETCURRENTLANGTYPE if pointer_access() && lparam != 0 => {
                unsafe { (lparam as *mut i32).write(self.language_type(self.active) as i32) };
                1
            }
            NPPM_SETCURRENTLANGTYPE if !self.closing => {
                self.set_plugin_language(self.active, lparam) as isize
            }
            NPPM_ACTIVATEDOC if !self.closing => {
                let selection = pane_from_param(wparam as isize).and_then(|pane| {
                    usize::try_from(lparam)
                        .ok()
                        .and_then(|position| self.indices_in(pane).nth(position))
                        .map(|index| (index, pane))
                });
                if let Some((index, pane)) = selection {
                    self.activate_in(index, pane);
                    unsafe { SetFocus(self.active_editor().hwnd()) };
                    1
                } else {
                    0
                }
            }
            NPPM_SWITCHTOFILE | NPPM_RELOADFILE | NPPM_SAVEFILE
                if !self.closing && pointer_access() && lparam != 0 =>
            {
                let Some(path) = (unsafe { plugin_path(lparam) }) else {
                    return Some(0);
                };
                let Some(index) = self.index_for_path(&path) else {
                    return Some(0);
                };
                match message {
                    NPPM_SWITCHTOFILE => {
                        self.activate(index);
                        1
                    }
                    NPPM_RELOADFILE => self
                        .reload_tab(index, None, wparam != 0, false)
                        .unwrap_or(false) as isize,
                    _ if !self.tabs[index].modified => 0,
                    _ => self.tabs[index].path.clone().is_some_and(|path| {
                        self.save_to_path(self.window, index, path, false, true, None)
                            .unwrap_or(false)
                    }) as isize,
                }
            }
            NPPM_RELOADBUFFERID if !self.closing => {
                let index = self.tabs.iter().position(|tab| tab.id == wparam);
                index.is_some_and(|index| {
                    self.reload_tab(index, None, lparam != 0, false)
                        .unwrap_or(false)
                }) as isize
            }
            NPPM_SAVECURRENTFILE if !self.closing => {
                (self.tab().modified && self.save(false).unwrap_or(false)) as isize
            }
            NPPM_SAVEALLFILES if !self.closing => self.save_all().unwrap_or(false) as isize,
            NPPM_SAVECURRENTFILEAS if !self.closing && pointer_access() && lparam != 0 => {
                (unsafe { plugin_path(lparam) }).is_some_and(|path| {
                    self.save_to_path(self.window, self.active, path, wparam != 0, false, None)
                        .unwrap_or(false)
                }) as isize
            }
            NPPM_SETMENUITEMCHECK if !self.plugin_menu.is_null() => {
                if let Ok(command) = u16::try_from(wparam) {
                    self.toolbar.check(command, lparam != 0);
                }
                let flags = MF_BYCOMMAND
                    | if lparam == 0 {
                        MF_UNCHECKED
                    } else {
                        MF_CHECKED
                    };
                (unsafe { CheckMenuItem(self.plugin_menu, wparam as u32, flags) } != u32::MAX)
                    as isize
            }
            NPPM_GETLANGUAGENAME | NPPM_GETLANGUAGEDESC if pointer_access() => {
                let id = wparam as i32;
                let (short, long) = Editor::legacy_language_names(id);
                let name = if let Some(lexer) = self
                    .plugins
                    .external_lexers()
                    .iter()
                    .find(|lexer| lexer.id() == id as isize)
                {
                    lexer.name()
                } else if message == NPPM_GETLANGUAGENAME {
                    short
                } else {
                    long
                };
                let output = lparam as *mut u16;
                if !output.is_aligned() {
                    return Some(0);
                }
                let mut value: Vec<_> = name.encode_utf16().collect();
                if id as isize == UserLanguage::legacy_id()
                    && let Some(language) = self.user_language_at(self.active)
                {
                    value.extend(" - ".encode_utf16());
                    value.extend(language.name().encode_utf16());
                }
                if !output.is_null() {
                    unsafe {
                        std::ptr::copy_nonoverlapping(value.as_ptr(), output, value.len());
                        output.add(value.len()).write(0);
                    }
                }
                value.len() as isize
            }
            NPPM_GETNBOPENFILES => match lparam {
                0 => Pane::ALL
                    .into_iter()
                    .map(|pane| self.indices_in(pane).count())
                    .sum::<usize>() as isize,
                1 => self.indices_in(Pane::Primary).count() as isize,
                2 => self.indices_in(Pane::Secondary).count() as isize,
                _ => 0,
            },
            NPPM_GETCURRENTDOCINDEX => pane_from_param(lparam)
                .and_then(|pane| {
                    self.selected_index(pane)
                        .map(|index| self.local_index(index, pane) as isize)
                })
                .unwrap_or(-1),
            NPPM_GETCURRENTVIEW => self.active_pane as isize,
            NPPM_GETTABCOLORID => {
                let pane = pane_from_param(wparam as i32 as LPARAM).unwrap_or(self.active_pane);
                let index = match lparam as i32 {
                    -1 => self.selected_index(pane),
                    tab => usize::try_from(tab)
                        .ok()
                        .and_then(|tab| self.indices_in(pane).nth(tab)),
                };
                index
                    .and_then(|index| self.tabs[index].tab_color)
                    .map_or(-1, LRESULT::from)
            }
            macros::NPPM_GETCURRENTMACROSTATUS => macros::status(),
            NPPM_GETBOOKMARKID => navigation::BOOKMARK_MARKER as isize,
            plugin_api::NPPM_HIDETABBAR => {
                let hidden = self.hide_tab_bars;
                let hide = lparam != 0;
                if hidden != hide {
                    self.hide_tab_bars = hide;
                    self.layout();
                }
                hidden as LRESULT
            }
            plugin_api::NPPM_ISTABBARHIDDEN => self.hide_tab_bars as LRESULT,
            plugin_api::NPPM_HIDESTATUSBAR => {
                let hidden = self.hide_status_bar;
                let hide = lparam == 1;
                if hidden != hide {
                    self.hide_status_bar = hide;
                    self.layout();
                }
                !hidden as LRESULT
            }
            plugin_api::NPPM_ISSTATUSBARHIDDEN => self.hide_status_bar as LRESULT,
            plugin_api::NPPM_HIDEMENU => {
                let hidden = self.window_view.menu_hidden();
                let hide = lparam == 1;
                if hidden != hide {
                    self.window_view.set_menu_hidden(hide);
                    self.layout();
                }
                hidden as LRESULT
            }
            plugin_api::NPPM_ISMENUHIDDEN => self.window_view.menu_hidden() as isize,
            NPPM_GETMENUHANDLE => match wparam {
                0 => self.plugin_menu as isize,
                1 => self.window_view.menu() as isize,
                _ => 0,
            },
            // A plugin writes the original's six parts, not the word wrap switch.
            NPPM_SETSTATUSBAR if pointer_access() && wparam < status_bar::WORD_WRAP => {
                let text = lparam as *const u16;
                if text.is_null() || !text.is_aligned() {
                    return Some(0);
                }
                let Some(length) = (0..4096)
                    .find(|&index| unsafe { text.add(index).read() == 0 })
                    .filter(|&length| length != 0)
                else {
                    return Some(0);
                };
                let text = unsafe { std::slice::from_raw_parts(text, length + 1) };
                self.status.set_text(wparam, text) as LRESULT
            }
            NPPM_GETPOSFROMBUFFERID => {
                self.tabs
                    .iter()
                    .position(|tab| tab.id == wparam)
                    .map_or(-1, |index| {
                        let tab = &self.tabs[index];
                        let pane = pane_from_param(lparam)
                            .filter(|&pane| tab.visible_in(pane))
                            .unwrap_or_else(|| tab.first_pane());
                        ((pane as isize) << 30) | self.local_index(index, pane) as isize
                    })
            }
            NPPM_GETBUFFERIDFROMPOS => pane_from_param(lparam)
                .and_then(|pane| self.indices_in(pane).nth(wparam))
                .map_or(0, |index| self.tabs[index].id as isize),
            NPPM_GETCURRENTBUFFERID => self.tab().id as isize,
            NPPM_GETFULLPATHFROMBUFFERID if pointer_access() => match by_id() {
                Some(tab) => {
                    let path = tab.path.as_deref().map_or_else(|| wide(tab.name()), wide);
                    unsafe { reply_buffer_path(&path, lparam) }
                }
                None => -1,
            },
            NPPM_GETBUFFERLANGTYPE => self
                .tabs
                .iter()
                .position(|tab| tab.id == wparam)
                .map_or(-1, |index| self.language_type(index)),
            NPPM_SETBUFFERLANGTYPE if !self.closing => {
                let index = self.tabs.iter().position(|tab| tab.id == wparam);
                index.is_some_and(|index| self.set_plugin_language(index, lparam)) as isize
            }
            NPPM_ENCODESCI | NPPM_DECODESCI if !self.closing => self
                .plugin_convert_buffer(wparam, message == NPPM_ENCODESCI)
                .unwrap_or(-1),
            NPPM_GETBUFFERENCODING => by_id().map_or(-1, |tab| {
                tab.plugin_mode
                    .map_or_else(|| tab.encoding.plugin_id(), |mode| mode as isize)
            }),
            NPPM_SETBUFFERENCODING if !self.closing => {
                let Some(index) = self.tabs.iter().position(|tab| tab.id == wparam) else {
                    return Some(0);
                };
                let Some(mode) = PluginEncoding::from_id(lparam) else {
                    return Some(0);
                };
                if self.tabs[index].path.is_some() || self.tabs[index].modified {
                    return Some(0);
                }
                self.worker.attach_document(self.tabs[index].document);
                if !self.worker.is_empty() {
                    return Some(0);
                }
                self.tabs[index].encoding = mode.encoding();
                self.tabs[index].raw_mode = None;
                self.tabs[index].plugin_mode = Some(mode);
                self.session_changed = true;
                if index == self.active {
                    self.refresh(false);
                }
                1
            }
            NPPM_GETBUFFERFORMAT => by_id().map_or(-1, |tab| {
                self.worker.attach_document(tab.document);
                self.worker.eol_mode()
            }),
            NPPM_SETBUFFERFORMAT if !self.closing && (0..=2).contains(&lparam) => {
                let Some(tab) = by_id() else {
                    return Some(0);
                };
                self.worker.attach_document(tab.document);
                self.worker.set_eol_mode(lparam as usize);
                self.session_changed = true;
                if tab.id == self.tab().id {
                    self.refresh(false);
                }
                1
            }
            NPPM_DOOPEN if !self.closing && pointer_access() && lparam != 0 => {
                unsafe { plugin_path(lparam) }.is_some_and(|path| self.open(path).is_ok()) as isize
            }
            NPPM_GETFULLCURRENTPATH
            | NPPM_GETCURRENTDIRECTORY
            | NPPM_GETFILENAME
            | plugin_api::NPPM_GETNAMEPART
            | plugin_api::NPPM_GETEXTPART
                if pointer_access() && lparam != 0 =>
            {
                let tab = self.tab();
                let untitled;
                let path = if let Some(path) = tab.path.as_deref() {
                    path.as_os_str()
                } else {
                    untitled = tab.name();
                    OsStr::new(&untitled)
                };
                unsafe { plugin_api::current_path_message(message, path, wparam, lparam) }
            }
            NPPM_GETCURRENTLINE => {
                self.active_editor().caret_line_column().0.saturating_sub(1) as isize
            }
            NPPM_GETCURRENTWORD | NPPM_GETCURRENTLINESTR if pointer_access() && lparam != 0 => unsafe {
                plugin_api::current_text_message(message, self.active_editor(), wparam, lparam)
            },
            NPPM_GETCURRENTCOLUMN => {
                self.active_editor().caret_line_column().1.saturating_sub(1) as isize
            }
            _ => return None,
        })
    }

    fn find_all_documents(
        &mut self,
        current_only: bool,
        recorded: Option<&search::MacroOptions>,
    ) -> io::Result<()> {
        if current_only {
            let tab = self.tab();
            let source = SearchDocument {
                buffer_id: tab.id,
                label: tab.search_label(),
                path: tab.path.as_deref().map(Rc::from),
                saved: tab.finder_saved_source(),
                editor: self.active_editor().hwnd(),
            };
            return self.search.find_all(self.window, true, [source], recorded);
        }
        let sources = self.tabs.iter().map(|tab| {
            self.worker.attach_document(tab.document);
            SearchDocument {
                buffer_id: tab.id,
                label: tab.search_label(),
                path: tab.path.as_deref().map(Rc::from),
                saved: tab.finder_saved_source(),
                editor: self.worker.hwnd(),
            }
        });
        self.search.find_all(self.window, false, sources, recorded)
    }

    fn refine_document_results(&mut self) -> io::Result<()> {
        let source_ids = self.search.document_result_sources();
        let sources = self
            .tabs
            .iter()
            .filter(|tab| source_ids.contains(&tab.id) && tab.unavailable_bookmarks.is_none())
            .map(|tab| {
                self.worker.attach_document(tab.document);
                SearchDocument {
                    buffer_id: tab.id,
                    label: tab.search_label(),
                    path: tab.path.as_deref().map(Rc::from),
                    saved: tab.finder_saved_source(),
                    editor: self.worker.hwnd(),
                }
            });
        let open_tabs = self.tabs.iter().map(|tab| (tab.id, tab.path.as_deref()));
        self.search
            .refine_document_results(self.window, sources, open_tabs)
    }

    fn plugin_convert_buffer(&mut self, view: WPARAM, encode: bool) -> io::Result<isize> {
        let Some(pane) = pane_from_param(view as isize) else {
            return Ok(-1);
        };
        let Some(index) = self.selected_index(pane) else {
            return Ok(-1);
        };
        let tab = &self.tabs[index];
        self.require_write_access()?;
        tab.require_available()?;
        if tab.effective_read_only() {
            return Ok(-1);
        }
        if !encode && let Some(mode) = tab.raw_mode {
            return Ok(mode as isize);
        }
        self.worker.attach_document(tab.document);
        let original = self.worker.bytes();
        let previous_encoding = tab.encoding;
        let (mode, bytes, raw, encoding) = if encode {
            let mode = PluginEncoding::detect(&original);
            let raw = mode == PluginEncoding::Ansi;
            let encoding = if matches!(mode, PluginEncoding::Utf8 | PluginEncoding::Ascii)
                && previous_encoding.code_page().is_some()
                && PluginEncoding::from_encoding(previous_encoding) == PluginEncoding::Utf8
            {
                previous_encoding
            } else {
                mode.encoding()
            };
            (mode, mode.into_editor_bytes(original)?, raw, encoding)
        } else {
            let mode = tab
                .plugin_mode
                .unwrap_or_else(|| PluginEncoding::from_encoding(previous_encoding));
            let bytes = if mode == PluginEncoding::Ansi {
                let text = std::str::from_utf8(&original).map_err(io::Error::other)?;
                document::encoded_bytes(text, previous_encoding)?
            } else {
                mode.to_native_bytes(&original)?
            };
            (mode, bytes, true, previous_encoding)
        };
        let modified = encode || !bytes.is_empty() || tab.modified;
        macros::without_recording(|| self.worker.set_plugin_bytes(&bytes, !raw));
        change_history::reset_document(&self.worker);
        self.controls(pane).editor.go_to_position(0);
        let tab = &mut self.tabs[index];
        tab.encoding = encoding;
        tab.raw_mode = raw.then_some(mode);
        tab.plugin_mode = Some(mode);
        tab.pending_save = modified;
        self.update_tab_label(index, modified);
        if index == self.active {
            self.refresh(false);
        }
        self.session_changed = true;
        Ok(mode as isize)
    }

    fn convert_encoding(&mut self, encoding: Encoding) -> io::Result<()> {
        if encoding == self.tab().encoding {
            return Ok(());
        }
        self.require_write_access()?;
        self.tab().require_available()?;
        if self.tab().raw_mode.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Encode the plugin byte buffer before changing its file encoding",
            ));
        }
        if encoding.code_page().is_some() {
            let text = self.active_editor().text().map_err(io::Error::other)?;
            document::validate_encoding(&text, encoding)?;
        }
        let has_contents = !self.active_editor().is_empty();
        let tab = &mut self.tabs[self.active];
        tab.encoding = encoding;
        tab.encoding_provenance.pending_conversion = true;
        tab.plugin_mode = None;
        tab.pending_save |= tab.path.is_some() || has_contents;
        self.session_changed = true;
        Ok(())
    }

    fn open_file_match(&mut self) -> io::Result<()> {
        let Some(location) = self.find_files.selected_match() else {
            return Ok(());
        };
        self.open_file_hit(location)
    }

    fn open_file_hit(&mut self, location: search_files::MatchLocation) -> io::Result<()> {
        let (index, path) = if let Some(buffer) = location.open_buffer() {
            (self.tabs.iter().position(|tab| tab.id == buffer), None)
        } else if let Some(path) = location.current_disk_path() {
            (self.index_for_path(&path), Some(path))
        } else {
            (None, None)
        };
        if let Some(index) = index {
            let tab = &self.tabs[index];
            self.worker.attach_document(tab.document);
            if !location.verify_in(self.worker.hwnd(), tab.id, tab.stamp) {
                self.find_files.report_stale_result(location.is_refined());
                return Ok(());
            }
            self.activate(index);
        } else if let Some(path) = path
            && let Some((text, encoding, stamp)) = location.read_disk_match(&path)
        {
            self.open_loaded_path(path, &text, encoding, Some(stamp), None, None)?;
        } else {
            self.find_files.report_stale_result(location.is_refined());
            return Ok(());
        }
        let tab = self.tab();
        let editor = self.active_editor().hwnd();
        if !location.select_in(editor, tab.id, tab.stamp) {
            self.find_files.report_stale_result(location.is_refined());
            return Ok(());
        }
        self.refresh(false);
        self.session_changed = true;
        unsafe { SetFocus(editor) };
        Ok(())
    }

    fn clear_result_groups(&mut self) -> io::Result<()> {
        if self.find_files.results_busy() {
            return Err(io::Error::other(
                "Stop the file search before clearing its results.",
            ));
        }
        let (document, files) = self.result_orders();
        self.search.clear_result_groups(document >= files)?;
        self.find_files.clear_result_groups(files > document)?;
        self.layout();
        Ok(())
    }

    fn result_orders(&self) -> (u64, u64) {
        (
            self.search.result_list().map_or(0, |list| list.order),
            self.find_files
                .results_panel()
                .map_or(0, |panel| panel.order()),
        )
    }

    fn latest_results(&self) -> Option<(bool, crate::results_navigation::List)> {
        [
            (true, self.search.result_list()),
            (false, self.find_files.result_list()),
        ]
        .into_iter()
        .filter_map(|(document, list)| list.map(|list| (document, list)))
        .max_by_key(|(_, list)| list.order)
    }

    fn finder_action(&mut self, command: u16, source: Option<HWND>) -> io::Result<()> {
        use search::result_listbox as listbox;
        let results = match source {
            None => self.latest_results(),
            Some(window) if self.search.owns_results_panel(window) => {
                self.search.result_list().map(|list| (true, list))
            }
            Some(window)
                if self
                    .find_files
                    .results_panel()
                    .is_some_and(|panel| panel.hwnd() == window) =>
            {
                self.find_files.result_list().map(|list| (false, list))
            }
            Some(_) => None,
        };
        let Some((document, results)) = results else {
            return Ok(());
        };
        match command {
            listbox::SELECT_ALL => results.select_all(),
            listbox::SHOW_FILE_GROUPS | listbox::TOGGLE_FILE_GROUP => {
                let selected_file = command == listbox::TOGGLE_FILE_GROUP;
                if document {
                    self.search.toggle_file_result_groups(selected_file)?;
                } else {
                    self.find_files.toggle_file_result_groups(selected_file)?;
                }
            }
            listbox::FOLD_ALL | listbox::UNFOLD_ALL => {
                let folded = command == listbox::FOLD_ALL;
                if document {
                    self.search.set_result_folds(folded)?;
                } else {
                    self.find_files.set_result_folds(folded)?;
                }
            }
            listbox::REMOVE_GROUP => {
                if document {
                    self.search.remove_result_group()?;
                } else {
                    self.find_files.remove_result_group()?;
                }
            }
            listbox::REMOVE_SELECTED => {
                if document {
                    self.search.remove_selected_results()?;
                } else {
                    self.find_files.remove_selected_results()?;
                }
            }
            listbox::COPY_ROWS | listbox::COPY_LINES => {
                let whole_rows = command == listbox::COPY_ROWS;
                let text = if document {
                    self.search.selected_result_text(whole_rows)
                } else {
                    self.find_files.selected_result_text(whole_rows)
                };
                if !text.is_empty() {
                    crate::navigation::write_clipboard(self.window, &text)?;
                }
            }
            listbox::COPY_PATHS | listbox::OPEN_PATHS => {
                let paths = if document {
                    self.search.selected_result_paths()
                } else {
                    self.find_files.selected_result_paths()
                };
                let paths = listbox::unique_paths(paths);
                if paths.is_empty() {
                    return Ok(());
                }
                if command == listbox::COPY_PATHS {
                    crate::navigation::write_clipboard_os(
                        self.window,
                        &listbox::path_text(&paths),
                    )?;
                } else {
                    let mut first_error = None;
                    for path in paths {
                        if let Err(error) = self.open(path) {
                            first_error.get_or_insert(error);
                        }
                    }
                    unsafe { SetFocus(self.active_editor().hwnd()) };
                    if let Some(error) = first_error {
                        return Err(error);
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn navigate_results(&mut self, command: u16) -> io::Result<()> {
        use crate::results_navigation::{FOCUS, PREVIOUS};
        let Some((document, _)) = self.latest_results() else {
            return Ok(());
        };
        if command == FOCUS {
            let editor = self.active_editor().hwnd();
            if document {
                self.search.toggle_results_focus(editor);
            } else {
                self.find_files.toggle_results_focus(editor);
            }
        } else if document {
            if let Some(hit) = self.search.step_document_match(command == PREVIOUS) {
                self.open_document_hit(hit)?;
            }
        } else if let Some(hit) = self.find_files.step_match(command == PREVIOUS) {
            self.open_file_hit(hit)?;
        }
        Ok(())
    }

    fn open_document_match(&mut self) -> io::Result<()> {
        let Some(hit) = self.search.selected_document_match() else {
            return Ok(());
        };
        self.open_document_hit(hit)
    }

    fn open_document_hit(&mut self, hit: search::DocumentMatch) -> io::Result<()> {
        if let Some(index) = self.tabs.iter().position(|tab| tab.id == hit.buffer_id) {
            if hit.is_refined() {
                let tab = &self.tabs[index];
                self.worker.attach_document(tab.document);
                if !hit.verify_refined(self.worker.hwnd()) {
                    self.search.report_stale_document_match(true);
                    return Ok(());
                }
            }
            self.activate(index);
        } else if !self.reopen_saved_document_hit(&hit)? {
            self.search.report_stale_document_match(hit.is_refined());
            return Ok(());
        }
        let editor = self.active_editor().hwnd();
        if !search::select_document_match(editor, &hit) && hit.is_refined() {
            self.search.report_stale_document_match(true);
            return Ok(());
        }
        self.refresh(false);
        self.session_changed = true;
        unsafe { SetFocus(editor) };
        Ok(())
    }

    fn reopen_saved_document_hit(&mut self, hit: &search::DocumentMatch) -> io::Result<bool> {
        let Some((path, snapshot)) = hit.reopen_snapshot() else {
            return Ok(false);
        };
        let Some(path) = crate::session_xml::existing_local_file(path) else {
            return Ok(false);
        };
        if let Some(index) = self.index_for_path(&path) {
            let tab = &self.tabs[index];
            if tab.finder_saved_source().is_none()
                || FileStamp::read(&path).ok().flatten() != Some(snapshot.source.stamp)
            {
                return Ok(false);
            }
            self.worker.attach_document(tab.document);
            if self.worker.is_modified()
                || !snapshot.source.bounded(self.worker.len())
                || !search::verify_file_range(self.worker.hwnd(), &hit.range, |bytes| {
                    snapshot.matches(tab.stamp, bytes)
                })
            {
                return Ok(false);
            }
            self.activate(index);
            return Ok(true);
        }
        let Ok(Some(text)) = snapshot.read_exact(&path) else {
            return Ok(false);
        };
        if text.get(hit.range.clone()).is_none() {
            return Ok(false);
        }
        self.open_loaded_path(
            path,
            &text,
            snapshot.source.encoding,
            Some(snapshot.source.stamp),
            None,
            None,
        )?;
        Ok(true)
    }

    fn save_plugin_session(&mut self, request: plugin_session::SaveRequest) -> io::Result<LRESULT> {
        let path = std::path::absolute(&request.path)?;
        self.check_session_destination(&path)?;
        let snapshot = match request.defined {
            Some(snapshot) => snapshot,
            None => self.capture_snapshot(true)?,
        };
        session_xml::write(&path, &snapshot)?;
        Ok(request.return_value)
    }

    fn language_type(&self, index: usize) -> isize {
        if self.user_language_at(index).is_some() {
            UserLanguage::legacy_id()
        } else if let Some(lexer) = self.external_lexer_at(index) {
            lexer.id()
        } else {
            Editor::legacy_language_id(None, self.effective_language(index))
        }
    }

    fn effective_language(&self, index: usize) -> Option<&str> {
        if self.tabs[index].large_file {
            return Some("normal");
        }
        if let Some(lexer) = self.external_lexer_at(index) {
            return Some(lexer.name());
        }
        let tab = &self.tabs[index];
        tab.language
            .as_deref()
            .filter(|&id| Editor::supported_languages().any(|(key, _)| key == id))
            .or_else(|| {
                Editor::detect_language(tab.path.as_deref(), tab.language_hint, self.theme.as_ref())
            })
    }

    fn external_lexer_at(&self, index: usize) -> Option<&ExternalLexer> {
        let lexers = self.plugins.external_lexers();
        if self.tabs[index].large_file
            || lexers.is_empty()
            || self.user_language_at(index).is_some()
        {
            return None;
        }
        let tab = &self.tabs[index];
        if let Some(name) = tab.language.as_deref().or(tab.user_language.as_deref()) {
            return lexers
                .iter()
                .find(|lexer| lexer.name().eq_ignore_ascii_case(name));
        }
        Editor::detect_external_language(tab.path.as_deref()?, self.theme.as_ref(), lexers)
    }

    fn save_view_preferences(&self) {
        let offsets = self
            .editor_handles()
            .map(|editor| unsafe { SendMessageW(editor, SCI_GETZOOM, 0, 0) } as i64);
        let zoom = crate::editor_settings::ViewZoom::new(offsets[0], offsets[1], self.sync_zoom);
        let previous = self.editor_settings;
        let character_marks = self
            .character_display
            .marks(self.controls(Pane::Primary).editor.hwnd());
        let settings = Settings {
            zoom,
            character_marks,
            ..previous
        };
        if settings != previous {
            let _ = settings.save(previous);
        }
    }

    fn sync_zoom_from(&self, pane: Pane) {
        if self.sync_zoom {
            unsafe {
                let source = self.controls(pane).editor.hwnd();
                let target = self.controls(pane.other()).editor.hwnd();
                let zoom = SendMessageW(source, SCI_GETZOOM, 0, 0);
                if SendMessageW(target, SCI_GETZOOM, 0, 0) != zoom {
                    SendMessageW(target, SCI_SETZOOM, zoom as usize, 0);
                }
            }
        }
    }

    fn configure_editing(&self, index: usize, pane: Pane) {
        let editor = &self.controls(pane).editor;
        let settings = self.editor_settings;
        let (width, spaces, backspace) = self
            .external_lexer_at(index)
            .and_then(ExternalLexer::tab_settings)
            .or_else(|| {
                self.effective_language(index)
                    .filter(|_| self.user_language_at(index).is_none())
                    .and_then(editor_settings::language_tab_settings)
            })
            .unwrap_or((
                settings.tab_width,
                settings.insert_spaces,
                settings.backspace_unindent,
            ));
        unsafe {
            SendMessageW(editor.hwnd(), 2036, usize::from(width), 0); // SCI_SETTABWIDTH
            SendMessageW(editor.hwnd(), 2124, usize::from(!spaces), 0); // SCI_SETUSETABS
            SendMessageW(editor.hwnd(), 2262, usize::from(backspace), 0); // SCI_SETBACKSPACEUNINDENTS
        }
        let _ = completion::configure(editor, settings.completion());
        // Both subclasses were installed during App::new, so this updates their options.
        let language = self.language_type(index);
        if self.effective_language(index) == Some("sql") && self.user_language_at(index).is_none() {
            let setting = if settings.sql_backslash_escapes {
                c"1"
            } else {
                c"0"
            };
            unsafe {
                SendMessageW(
                    editor.hwnd(),
                    4004,
                    c"sql.backslash.escapes".as_ptr() as usize,
                    setting.as_ptr() as isize,
                )
            };
        }
        let (indent, indent_language) = match self
            .external_lexer_at(index)
            .map(ExternalLexer::indent_mode)
        {
            Some(ExternalIndent::Custom) => (IndentMode::None, language),
            Some(ExternalIndent::CLike) => (settings.indent_mode, 3), // Original C++ language ID.
            _ => (settings.indent_mode, language),
        };
        let _ = auto_indent::configure(editor, indent, indent_language);
        let pairs = if self.completion_allowed(index) {
            settings.pairs
        } else {
            Default::default()
        };
        let _ = matching_pairs::configure(editor, pairs, language);
        url_links::configure(editor, self.url_mode_at(index), None);
        change_history::configure(editor, settings.change_history);
    }

    fn completion_allowed(&self, index: usize) -> bool {
        let policy = self.editor_settings.large_files;
        !self.tabs[index].large_file || !policy.enabled || policy.allow_auto_completion
    }

    fn completion_language_name(&self, index: usize) -> Option<String> {
        self.user_language_at(index)
            .map(UserLanguage::name)
            .or_else(|| self.external_lexer_at(index).map(ExternalLexer::name))
            .map(str::to_owned)
    }

    fn url_mode_at(&self, index: usize) -> url_links::Mode {
        let policy = self.editor_settings.large_files;
        if self.tabs[index].large_file && policy.enabled && !policy.allow_clickable_links {
            url_links::Mode::Off
        } else {
            self.editor_settings.url_mode
        }
    }

    fn change_editor_settings(&mut self, command: u16) -> io::Result<()> {
        use crate::editor_settings::*;
        let current = self.editor_settings;
        let mut updated = current;
        match command {
            AUTO_INDENT_OFF => updated.indent_mode = IndentMode::None,
            AUTO_INDENT_BASIC => updated.indent_mode = IndentMode::Basic,
            AUTO_INDENT_ADVANCED => updated.indent_mode = IndentMode::Advanced,
            TAB_WIDTH => {
                let initial = current.tab_width.to_string();
                let Some(crate::prompt::InputValue::Text(value)) = crate::prompt::prompt(
                    self.window,
                    "Tab Width",
                    "Columns per tab (1–32)",
                    crate::prompt::Input::Text {
                        initial: &initial,
                        numeric: true,
                    },
                )?
                else {
                    return Ok(());
                };
                updated.tab_width = value
                    .trim()
                    .parse()
                    .ok()
                    .filter(|value| (1..=32).contains(value))
                    .ok_or_else(|| {
                        io::Error::new(
                            io::ErrorKind::InvalidInput,
                            "Enter a value between 1 and 32",
                        )
                    })?;
            }
            INSERT_SPACES => updated.insert_spaces = !updated.insert_spaces,
            AUTOMATIC_COMPLETION => updated.enable_completion(!current.automatic_completion),
            PAIR_PARENTHESES => updated.pairs.parentheses = !updated.pairs.parentheses,
            PAIR_BRACKETS => updated.pairs.brackets = !updated.pairs.brackets,
            PAIR_BRACES => updated.pairs.braces = !updated.pairs.braces,
            PAIR_SINGLE_QUOTES => updated.pairs.single_quotes = !updated.pairs.single_quotes,
            PAIR_DOUBLE_QUOTES => updated.pairs.double_quotes = !updated.pairs.double_quotes,
            PAIR_TAGS => updated.pairs.tags = !updated.pairs.tags,
            PAIR_CUSTOM_FIRST..=PAIR_CUSTOM_LAST => {
                let index = usize::from(command - PAIR_CUSTOM_FIRST);
                let initial = current.pairs.custom[index]
                    .map_or_else(String::new, |(left, right)| {
                        [left, right].into_iter().collect()
                    });
                let Some(crate::prompt::InputValue::Text(value)) = crate::prompt::prompt(
                    self.window,
                    "Custom Matching Pair",
                    "Enter two characters or leave empty",
                    crate::prompt::Input::Text {
                        initial: &initial,
                        numeric: false,
                    },
                )?
                else {
                    return Ok(());
                };
                let mut characters = value.chars();
                updated.pairs.custom[index] =
                    match (characters.next(), characters.next(), characters.next()) {
                        (None, None, None) => None,
                        (Some(left), Some(right), None)
                            if !left.is_control() && !right.is_control() =>
                        {
                            Some((left, right))
                        }
                        _ => {
                            return Err(io::Error::new(
                                io::ErrorKind::InvalidInput,
                                "Enter exactly two printable characters",
                            ));
                        }
                    };
            }
            URL_MODE_FIRST..=URL_MODE_LAST => {
                updated.url_mode = URL_MODES[usize::from(command - URL_MODE_FIRST)];
            }
            HISTORY_MODE_FIRST..=HISTORY_MODE_LAST => {
                updated.change_history = HISTORY_MODES[usize::from(command - HISTORY_MODE_FIRST)];
            }
            TRAY_MODE_FIRST..=TRAY_MODE_LAST => {
                updated.tray_mode = TRAY_MODES[usize::from(command - TRAY_MODE_FIRST)];
            }
            LINE_NUMBER_DYNAMIC | LINE_NUMBER_CONSTANT => {
                updated.constant_line_number_width = command == LINE_NUMBER_CONSTANT;
            }
            APPEARANCE_FIRST..=APPEARANCE_LAST => {
                updated.appearance = APPEARANCE_MODES[usize::from(command - APPEARANCE_FIRST)];
            }
            CARET_WIDTH_FIRST..=CARET_WIDTH_LAST => {
                updated.view_options.caret_width = (command - CARET_WIDTH_FIRST) as u8;
            }
            CARET_PERIOD => {
                let initial = current.view_options.caret_period.to_string();
                let Some(crate::prompt::InputValue::Text(value)) = crate::prompt::prompt(
                    self.window,
                    "Caret Blink Period",
                    "Milliseconds (50–2500), or 0 for steady",
                    crate::prompt::Input::Text {
                        initial: &initial,
                        numeric: true,
                    },
                )?
                else {
                    return Ok(());
                };
                updated.view_options.caret_period = value
                    .trim()
                    .parse()
                    .ok()
                    .filter(|&period| period == 0 || (50..=2500).contains(&period))
                    .ok_or_else(|| {
                        io::Error::new(
                            io::ErrorKind::InvalidInput,
                            "Enter 0 or a value between 50 and 2500",
                        )
                    })?;
            }
            SCROLL_BEYOND_LAST_LINE => {
                updated.view_options.scroll_beyond_last_line =
                    !updated.view_options.scroll_beyond_last_line;
            }
            VIRTUAL_SPACE => {
                updated.view_options.virtual_space = !updated.view_options.virtual_space
            }
            TAB_CLOSE_BUTTONS => updated.tab_buttons.close = !updated.tab_buttons.close,
            TAB_INACTIVE_BUTTONS => updated.tab_buttons.inactive = !updated.tab_buttons.inactive,
            TAB_PIN_BUTTONS => updated.tab_buttons.pin = !updated.tab_buttons.pin,
            TAB_PINNED_ONLY => updated.tab_buttons.pinned_only = !updated.tab_buttons.pinned_only,
            WRAP_INDENT_FIRST..=WRAP_INDENT_LAST => {
                updated.view_options.wrap_indent =
                    WRAP_INDENT_MODES[usize::from(command - WRAP_INDENT_FIRST)];
            }
            EOL_APPEARANCE_FIRST..=EOL_APPEARANCE_LAST => {
                updated.view_options.eol_appearance = view_settings::EolAppearance::MODES
                    [usize::from(command - EOL_APPEARANCE_FIRST)];
            }
            KEEP_SELECTION_ON_RIGHT_CLICK => {
                updated.view_options.keep_selection_on_right_click =
                    !updated.view_options.keep_selection_on_right_click;
            }
            SHOW_LINE_NUMBER_MARGIN => {
                updated.view_options.show_line_numbers = !updated.view_options.show_line_numbers;
            }
            SHOW_BOOKMARK_MARGIN => {
                updated.view_options.show_bookmark_margin =
                    !updated.view_options.show_bookmark_margin;
            }
            CURRENT_LINE_FIRST..=CURRENT_LINE_LAST => {
                updated.view_options.current_line =
                    view_settings::CurrentLine::MODES[usize::from(command - CURRENT_LINE_FIRST)];
            }
            CURRENT_LINE_WIDTH_FIRST..=CURRENT_LINE_WIDTH_LAST => {
                updated.view_options.current_line_frame_width =
                    (command - CURRENT_LINE_WIDTH_FIRST + 1) as u8;
            }
            FOLD_MARKERS_FIRST..=FOLD_MARKERS_LAST => {
                updated.view_options.fold_markers =
                    view_settings::FoldMarkers::STYLES[usize::from(command - FOLD_MARKERS_FIRST)];
            }
            SMOOTH_EDITOR_FONT => {
                updated.view_options.smooth_font = !updated.view_options.smooth_font
            }
            EDITOR_BORDER_EDGE => {
                updated.view_options.border_edge = !updated.view_options.border_edge
            }
            LINE_COPY_CUT => {
                updated.view_options.line_copy_cut = !updated.view_options.line_copy_cut
            }
            DRAG_SELECTION => {
                updated.view_options.drag_selection = !updated.view_options.drag_selection
            }
            MULTIPLE_SELECTION => {
                updated.view_options.multi_selection = !updated.view_options.multi_selection;
                updated.view_options.column_to_multi &= updated.view_options.multi_selection;
            }
            COLUMN_TO_MULTI => {
                if updated.view_options.multi_selection {
                    updated.view_options.column_to_multi = !updated.view_options.column_to_multi;
                }
            }
            TEXT_PADDING_LEFT..=DISTRACTION_DIVISOR => {
                let padding = &mut updated.view_options.text_padding;
                let (title, label, bounds, value) = match command {
                    TEXT_PADDING_LEFT => (
                        "Left Text Padding",
                        "Pixels (0–30)",
                        0..=30,
                        &mut padding.left,
                    ),
                    TEXT_PADDING_RIGHT => (
                        "Right Text Padding",
                        "Pixels (0–30)",
                        0..=30,
                        &mut padding.right,
                    ),
                    _ => (
                        "Distraction-Free Padding",
                        "Divide the editor width by (3–9)",
                        3..=9,
                        &mut padding.distraction_divisor,
                    ),
                };
                let initial = value.to_string();
                let Some(crate::prompt::InputValue::Text(text)) = crate::prompt::prompt(
                    self.window,
                    title,
                    label,
                    crate::prompt::Input::Text {
                        initial: &initial,
                        numeric: true,
                    },
                )?
                else {
                    return Ok(());
                };
                *value = text
                    .trim()
                    .parse()
                    .ok()
                    .filter(|value| bounds.contains(value))
                    .ok_or_else(|| {
                        io::Error::new(
                            io::ErrorKind::InvalidInput,
                            format!("Enter a value from {} to {}", bounds.start(), bounds.end()),
                        )
                    })?;
            }
            _ => return Ok(()),
        }
        if updated != current {
            updated.save(current)?;
            self.apply_editor_settings(updated);
        }
        Ok(())
    }

    fn apply_editor_settings(&mut self, settings: Settings) {
        let change_tabs = self.editor_settings.hide_tab_bars != settings.hide_tab_bars;
        let change_tab_input = self.editor_settings.drag_tabs != settings.drag_tabs
            || self.editor_settings.double_click_closes_tab != settings.double_click_closes_tab
            || self.editor_settings.tab_buttons != settings.tab_buttons;
        let change_captions = self.editor_settings.new_document.use_first_line_as_name
            != settings.new_document.use_first_line_as_name;
        let change_view_options = self.editor_settings.view_options != settings.view_options;
        let change_padding =
            self.editor_settings.view_options.text_padding != settings.view_options.text_padding;
        let change_selection_drag = self.editor_settings.view_options.drag_selection
            != settings.view_options.drag_selection;
        let change_multi_selection = self.editor_settings.view_options.multi_selection
            != settings.view_options.multi_selection;
        let smooth_font = (self.editor_settings.view_options.smooth_font
            != settings.view_options.smooth_font)
            .then_some(settings.view_options.smooth_font);
        let border_edge = (self.editor_settings.view_options.border_edge
            != settings.view_options.border_edge)
            .then_some(settings.view_options.border_edge);
        let change_label_limit = self.editor_settings.tab_label_limit != settings.tab_label_limit;
        let change_rail_icons = self.editor_settings.rail_icons != settings.rail_icons;
        self.editor_settings = settings;
        if change_view_options {
            self.apply_view_options();
        }
        self.apply_editor_chrome(smooth_font, border_edge);
        if change_selection_drag {
            self.apply_selection_drag();
        }
        if change_multi_selection {
            view_settings::apply_multiple_selection(
                self.editor_handles(),
                settings.view_options.multi_selection,
            );
        }
        if change_padding || border_edge.is_some() {
            self.layout();
        }
        if change_tab_input {
            self.configure_tab_input();
            self.layout();
        }
        if change_rail_icons {
            self.header.set_rail_icons(settings.rail_icons);
            self.layout();
        }
        if change_tabs {
            self.hide_tab_bars = settings.hide_tab_bars;
            self.layout();
        }
        if change_captions {
            for index in 0..self.tabs.len() {
                let tab = &self.tabs[index];
                if tab.path.is_none() && tab.untitled_name.is_none() {
                    self.worker.attach_document(tab.document);
                    if self.update_untitled_caption(index, None) {
                        self.update_tab_label(index, self.tabs[index].modified);
                    }
                }
            }
        }
        if change_label_limit {
            for index in 0..self.tabs.len() {
                self.update_tab_strip_label(index);
            }
            self.redraw_tab_colors();
        }
        self.tray.set_mode(settings.tray_mode);
        let was_dark = self.app_theme.dark();
        if self.app_theme.set_mode(settings.appearance, self.window) {
            if self.app_theme.dark() != was_dark {
                self.apply_appearance_languages();
            }
            self.apply_dark_controls();
            self.plugin_events
                .borrow_mut()
                .push(PluginEvent::window(NPPN_DARKMODECHANGED, 0));
        }
        self.apply_line_number_width();
        for pane in Pane::ALL {
            if let Some(index) = self.selected_index(pane) {
                self.configure_editing(index, pane);
            }
        }
        crate::preferences::extra::native::apply_editors(self.editor_handles());
        self.update_editor_settings_menu();
        self.refresh_toolbar();
        self.schedule_urls();
    }

    fn apply_appearance_languages(&self) {
        let mut seen = None;
        for pane in Pane::ALL {
            let Some(index) = self.selected_index(pane) else {
                continue;
            };
            if self.tabs[index].user_language.is_none()
                && self.tabs[index].language.is_none()
                && seen != Some(index)
            {
                self.apply_language_at(index, pane);
                seen = Some(index);
            } else {
                self.apply_theme_at(index, pane);
            }
        }
        self.document_map.refresh_styles();
        self.apply_edge_guides();
        self.schedule_function_list();
    }

    fn set_toolbar_icons(&mut self, choice: ToolbarIcons) -> io::Result<()> {
        let choice = self.toolbar.available_choice(choice);
        let previous_choice = self.toolbar.choice();
        if previous_choice == choice {
            return Ok(());
        }
        let images = self.toolbar.prepare_choice(choice)?;
        let previous = self.editor_settings;
        let mut settings = previous;
        settings.toolbar_icon_sets[usize::from(self.app_theme.dark())] = Some(choice);
        settings.save(previous)?;
        self.toolbar.install_choice(choice, images);
        self.editor_settings = settings;
        self.update_editor_settings_menu();
        self.layout();
        self.announce_toolbar_icon_choice(previous_choice);
        Ok(())
    }

    fn announce_toolbar_icon_choice(&self, previous: ToolbarIcons) {
        let choice = self.toolbar.choice();
        if previous != choice {
            self.plugin_events.borrow_mut().push(PluginEvent::window(
                NPPN_TOOLBARICONSETCHANGED,
                choice as usize,
            ));
        }
    }

    fn toggle_shell_bar(&mut self, command: u16) -> io::Result<()> {
        let previous = self.editor_settings;
        let mut settings = previous;
        match command {
            TOGGLE_TAB_BARS => settings.hide_tab_bars = !self.hide_tab_bars,
            TOGGLE_STATUS_BAR => settings.bars.hide_status = !self.hide_status_bar,
            TOGGLE_TOOLBAR => settings.bars.hide_toolbar = !self.hide_toolbar,
            TOGGLE_MENU_BAR => settings.bars.hide_menu = !self.window_view.menu_preference_hidden(),
            _ => return Ok(()),
        }
        if settings != previous {
            settings.save(previous)?;
            self.editor_settings = settings;
        }
        match command {
            TOGGLE_TAB_BARS => self.hide_tab_bars = settings.hide_tab_bars,
            TOGGLE_STATUS_BAR => self.hide_status_bar = settings.bars.hide_status,
            TOGGLE_TOOLBAR => self.hide_toolbar = settings.bars.hide_toolbar,
            TOGGLE_MENU_BAR => self.window_view.set_menu_hidden(settings.bars.hide_menu),
            _ => {}
        }
        self.layout();
        Ok(())
    }

    fn configure_tab_input(&self) {
        for pane in Pane::ALL {
            tab_drag::configure(
                self.controls(pane).tabs,
                self.editor_settings.drag_tabs,
                self.editor_settings.double_click_closes_tab,
                self.editor_settings.tab_buttons,
                self.metrics.dpi(),
            );
        }
    }

    fn apply_finder_theme(&self) {
        let panels = [
            self.search.results_dialog(),
            self.find_files.results_dialog(),
        ];
        search::result_theme::install(
            // The theme the editor shows, so the results list has the editor's colours
            // (without a user theme, the workbench theme rather than the bundled one).
            Theme::finder_colors(
                self.editor_colors(),
                self.editor_settings.style_overrides,
                self.app_theme.dark(),
                self.app_theme.high_contrast(),
            ),
            panels,
        );
        let style = search::result_theme::scrollbar_style(workbench::Palette::new(&self.app_theme));
        for panel in panels {
            // A panel is a child window, which the skin's refresh of dialogs passes over.
            crate::dark_mode::style_content_surface(panel);
            crate::native_scrollbars::apply_tree(panel, style);
            crate::tooltips::apply_buttons(panel, workbench::Palette::new(&self.app_theme));
        }
    }

    fn apply_dark_controls(&self) {
        let palette = workbench::Palette::new(&self.app_theme);
        if let Some(panels) = &self.builtin_panels { for tab in panels.tabs() { self.app_theme.apply_control(tab); } }
        if self.compare.session.is_some() {
            compare::appearance(self.editor_handles(), self.app_theme.dark());
        }
        self.markdown_preview.appearance(palette);
        self.schedule_markdown_preview();
        divider::set_appearance(self.window, &self.app_theme);
        self.app_theme.apply_main_window(self.window);
        crate::dark_mode::style_menu(self.window_view.menu(),&self.app_theme);
        crate::dark_mode::style_menu(self.recent_menu,&self.app_theme);
        self.header.appearance(&self.app_theme);
        self.redraw_tab_colors();
        let sidebar_scroll = crate::native_scrollbars::Style::new(palette.sidebar, palette);
        let panel_scroll = crate::native_scrollbars::Style::new(palette.surface, palette);
        for pane in &self.panes {
            pane.scrollbars.appearance(palette);
            self.app_theme.apply_control(pane.tabs);
            tab_drag::tooltip_appearance(pane.tabs, palette);
            crate::native_scrollbars::apply_tree(pane.tabs, sidebar_scroll);
            tab_drag::set_background(
                pane.tabs,
                tab_colors::sidebar_background(&self.app_theme),
                tab_colors::sidebar_text(&self.app_theme),
            );
        }
        self.apply_finder_theme();
        self.app_theme.apply_status_bar(self.status.hwnd());
        let dark = self.app_theme.dark();
        let previous_choice = self.toolbar.choice();
        let size_changed = self
            .toolbar
            .apply_appearance(self.editor_settings.toolbar_choice(dark), dark);
        self.update_toolbar_icon_menu();
        if size_changed {
            self.layout();
        }
        self.app_theme.apply_toolbar(self.toolbar.hwnd());
        self.plugin_host.apply_dock_theme(&self.app_theme);
        self.function_list.appearance(&self.app_theme);
        crate::native_scrollbars::apply_tree(self.function_list.hwnd(), panel_scroll);
        for control in [self.document_list.hwnd(), self.workspace.hwnd()] {
            self.app_theme.apply_control(control);
            self.app_theme.apply_child_controls(control);
            crate::native_scrollbars::apply_tree(control, sidebar_scroll);
        }
        self.workspace.appearance(palette, self.metrics.dpi());
        self.app_theme
            .apply_child_controls(self.character_panel.hwnd());
        for control in [self.character_panel.hwnd(), self.clipboard_history.hwnd(), self.document_map.hwnd()] {
            self.metrics.apply_child_fonts(control);
            crate::dark_mode::style_surface(control);
            crate::native_scrollbars::apply_tree(control, panel_scroll);
            crate::tooltips::apply_buttons(control, palette);
        }
        crate::tooltips::apply_buttons(self.document_map.hwnd(), palette);
        self.incremental_search.tooltip_appearance(palette);
        for project in self
            .projects
            .dialogs()
            .into_iter()
            .filter(|dialog| !dialog.is_null())
        {
            self.metrics.apply_child_fonts(project);
            crate::dark_mode::style_surface(project);
            self.app_theme.apply_child_controls(project);
            crate::native_scrollbars::apply_tree(project, sidebar_scroll);
            crate::tooltips::apply_buttons(project, palette);
        }
        self.announce_toolbar_icon_choice(previous_choice);
    }

    fn change_edge_guides(&mut self, command: u16) -> io::Result<()> {
        let mut updated = self.edge_guides.clone();
        if command == edge_guides::SET_COLUMNS {
            let initial = updated.initial();
            let Some(crate::prompt::InputValue::Text(value)) = crate::prompt::prompt_with_limit(
                self.window,
                "Column Guides",
                "Enter columns separated by spaces",
                crate::prompt::Input::Text {
                    initial: &initial,
                    numeric: false,
                },
                edge_guides::INPUT_UNITS,
            )?
            else {
                return Ok(());
            };
            updated.edit_columns(&value)?;
        } else if updated.can_fill() {
            updated.background = !updated.background;
        }
        if updated != self.edge_guides {
            updated.save(&self.edge_guides)?;
            self.edge_guides = updated;
            self.apply_edge_guides();
        }
        Ok(())
    }

    fn apply_edge_guides(&self) {
        let color = Theme::edge_color(self.editor_colors());
        for editor in self.editor_handles() {
            self.edge_guides.apply(editor, color);
        }
        let can_fill = self.edge_guides.can_fill();
        let enabled = if can_fill { MF_ENABLED } else { MF_GRAYED };
        unsafe {
            EnableMenuItem(
                self.window_view.menu(),
                edge_guides::TOGGLE_BACKGROUND.into(),
                MF_BYCOMMAND | enabled,
            );
        }
        self.check_view_command(
            edge_guides::TOGGLE_BACKGROUND,
            can_fill && self.edge_guides.background,
        );
    }

    fn apply_line_number_width(&self) {
        let mode = self.editor_settings.constant_line_number_width as isize;
        for pane in Pane::ALL {
            self.controls(pane).editor.set_line_number_width_mode(mode);
        }
    }

    fn apply_editor_chrome(&self, smooth_font: Option<bool>, border_edge: Option<bool>) {
        let editors = self.editor_handles();
        if let Some(smooth) = smooth_font {
            let _ = plugin_api::editor_option_message(
                plugin_api::NPPM_SETSMOOTHFONT,
                isize::from(smooth),
                editors,
            );
        }
        if let Some(border) = border_edge {
            let _ = plugin_api::editor_option_message(
                plugin_api::NPPM_SETEDITORBORDEREDGE,
                isize::from(border),
                editors,
            );
        }
    }

    fn apply_selection_drag(&self) {
        for pane in Pane::ALL {
            self.controls(pane)
                .editor
                .set_selection_drag(self.editor_settings.view_options.drag_selection);
        }
    }

    fn apply_eol_appearance(&self, editor: HWND) {
        self.editor_settings
            .view_options
            .eol_appearance
            .apply(editor, Theme::eol_color(self.editor_colors()));
    }

    fn apply_indent_guides(&self, index: Option<usize>, pane: Pane) {
        view_settings::set_indent_guides(
            self.controls(pane).editor.hwnd(),
            self.editor_settings.view_options.show_indent_guides,
            index.map_or(0, |index| self.language_type(index)),
        );
    }

    fn apply_view_options(&self) {
        let options = self.editor_settings.view_options;
        options.apply(self.editor_handles());
        self.check_view_command(view_settings::SHOW_WRAP_MARKERS, options.wrap_markers);
        for pane in Pane::ALL {
            let editor = &self.controls(pane).editor;
            editor.apply_current_line(self.editor_colors(), options);
            editor.apply_fold_markers(options.fold_markers);
            editor.set_line_numbers_visible(options.show_line_numbers);
            navigation::set_bookmark_margin_visible(editor.hwnd(), options.show_bookmark_margin);
            self.apply_indent_guides(self.selected_index(pane), pane);
            self.apply_eol_appearance(editor.hwnd());
        }
        self.check_view_command(
            view_settings::SHOW_INDENT_GUIDES,
            options.show_indent_guides,
        );
    }

    fn toolbar_symbol_menu(&self) -> io::Result<(Menu, POINT)> {
        let point = self
            .toolbar
            .button_anchor(view_settings::SHOW_ALL_CHARACTERS)
            .ok_or_else(|| io::Error::other("Could not locate the toolbar button"))?;
        let menu = Menu::new(crate::dark_mode::create_popup_menu())?;
        let editor = self.active_editor().hwnd();
        for (id, fallback) in [
            (view_settings::SHOW_WHITESPACE, w!("Show Spaces and Tabs")),
            (view_settings::SHOW_END_OF_LINE, w!("Show End of Line")),
            (
                view_settings::SHOW_NONPRINTING,
                w!("Show Non-Printing Characters"),
            ),
            (
                view_settings::SHOW_CONTROL_CHARACTERS,
                w!("Show Control Characters and Unicode EOL"),
            ),
            (0, null()),
            (
                view_settings::SHOW_ALL_CHARACTERS,
                w!("Show All Characters"),
            ),
        ] {
            if id == 0 {
                menu.append(MF_SEPARATOR, 0, null())?;
                continue;
            }
            let mut label = [0_u16; 256];
            let found = unsafe {
                GetMenuStringW(
                    self.window_view.menu(),
                    u32::from(id),
                    label.as_mut_ptr(),
                    label.len() as i32,
                    MF_BYCOMMAND,
                )
            } > 0;
            let checked = if self.character_display.enabled(id, editor) {
                MF_CHECKED
            } else {
                MF_UNCHECKED
            };
            menu.append(
                MF_STRING | checked,
                usize::from(id),
                if found { label.as_ptr() } else { fallback },
            )?;
        }
        Ok((menu, point))
    }

    fn update_toolbar_icon_menu(&self) {
        for (index, choice) in ToolbarIcons::CHOICES.into_iter().enumerate() {
            self.check_view_command(
                TOOLBAR_ICONS_FIRST + index as u16,
                self.toolbar.choice() == choice,
            );
        }
    }

    fn update_editor_settings_menu(&self) {
        use crate::editor_settings::*;
        self.update_toolbar_icon_menu();
        let view = self.editor_settings.view_options;
        for id in CARET_WIDTH_FIRST..=CARET_WIDTH_LAST {
            self.check_view_command(id, id - CARET_WIDTH_FIRST == u16::from(view.caret_width));
        }
        self.check_view_command(SCROLL_BEYOND_LAST_LINE, view.scroll_beyond_last_line);
        self.check_view_command(VIRTUAL_SPACE, view.virtual_space);
        self.check_view_command(SHOW_LINE_NUMBER_MARGIN, view.show_line_numbers);
        self.check_view_command(SHOW_BOOKMARK_MARGIN, view.show_bookmark_margin);
        self.check_view_command(SMOOTH_EDITOR_FONT, view.smooth_font);
        self.check_view_command(EDITOR_BORDER_EDGE, view.border_edge);
        self.check_view_command(LINE_COPY_CUT, view.line_copy_cut);
        self.check_view_command(DRAG_SELECTION, view.drag_selection);
        self.check_view_command(MULTIPLE_SELECTION, view.multi_selection);
        self.check_view_command(COLUMN_TO_MULTI, view.column_to_multi);
        unsafe {
            let flag = if view.multi_selection {
                MF_ENABLED
            } else {
                MF_GRAYED
            };
            EnableMenuItem(
                self.window_view.menu(),
                COLUMN_TO_MULTI.into(),
                MF_BYCOMMAND | flag,
            );
        }
        for (index, style) in view_settings::FoldMarkers::STYLES.into_iter().enumerate() {
            self.check_view_command(
                FOLD_MARKERS_FIRST + index as u16,
                view.fold_markers == style,
            );
        }
        for (index, mode) in view_settings::CurrentLine::MODES.into_iter().enumerate() {
            self.check_view_command(CURRENT_LINE_FIRST + index as u16, view.current_line == mode);
        }
        for id in CURRENT_LINE_WIDTH_FIRST..=CURRENT_LINE_WIDTH_LAST {
            self.check_view_command(
                id,
                id - CURRENT_LINE_WIDTH_FIRST + 1 == u16::from(view.current_line_frame_width),
            );
        }
        self.check_view_command(
            KEEP_SELECTION_ON_RIGHT_CLICK,
            view.keep_selection_on_right_click,
        );
        for (index, mode) in WRAP_INDENT_MODES.into_iter().enumerate() {
            self.check_view_command(WRAP_INDENT_FIRST + index as u16, view.wrap_indent == mode);
        }
        for (index, mode) in view_settings::EolAppearance::MODES.into_iter().enumerate() {
            self.check_view_command(
                EOL_APPEARANCE_FIRST + index as u16,
                view.eol_appearance == mode,
            );
        }
        self.check_view_command(TAB_CLOSE_BUTTONS, self.editor_settings.tab_buttons.close);
        self.check_view_command(TAB_PIN_BUTTONS, self.editor_settings.tab_buttons.pin);
        self.check_view_command(
            TAB_PINNED_ONLY,
            self.editor_settings.tab_buttons.pinned_only,
        );
        self.check_view_command(
            TAB_INACTIVE_BUTTONS,
            self.editor_settings.tab_buttons.inactive,
        );
        for (id, mode) in [
            (AUTO_INDENT_OFF, IndentMode::None),
            (AUTO_INDENT_BASIC, IndentMode::Basic),
            (AUTO_INDENT_ADVANCED, IndentMode::Advanced),
        ] {
            self.check_view_command(id, mode == self.editor_settings.indent_mode);
        }
        self.check_view_command(INSERT_SPACES, self.editor_settings.insert_spaces);
        self.check_view_command(
            AUTOMATIC_COMPLETION,
            self.editor_settings.automatic_completion,
        );
        let pairs = self.editor_settings.pairs;
        for (id, enabled) in [
            (PAIR_PARENTHESES, pairs.parentheses),
            (PAIR_BRACKETS, pairs.brackets),
            (PAIR_BRACES, pairs.braces),
            (PAIR_SINGLE_QUOTES, pairs.single_quotes),
            (PAIR_DOUBLE_QUOTES, pairs.double_quotes),
            (PAIR_TAGS, pairs.tags),
        ] {
            self.check_view_command(id, enabled);
        }
        for (index, pair) in pairs.custom.iter().enumerate() {
            self.check_view_command(PAIR_CUSTOM_FIRST + index as u16, pair.is_some());
        }
        for (index, &mode) in URL_MODES.iter().enumerate() {
            self.check_view_command(
                URL_MODE_FIRST + index as u16,
                mode == self.editor_settings.url_mode,
            );
        }
        for (index, &mode) in HISTORY_MODES.iter().enumerate() {
            self.check_view_command(
                HISTORY_MODE_FIRST + index as u16,
                mode == self.editor_settings.change_history,
            );
        }
        for (index, &mode) in TRAY_MODES.iter().enumerate() {
            self.check_view_command(
                TRAY_MODE_FIRST + index as u16,
                mode == self.editor_settings.tray_mode,
            );
        }
        self.check_view_command(
            LINE_NUMBER_DYNAMIC,
            !self.editor_settings.constant_line_number_width,
        );
        self.check_view_command(
            LINE_NUMBER_CONSTANT,
            self.editor_settings.constant_line_number_width,
        );
        for (index, &mode) in APPEARANCE_MODES.iter().enumerate() {
            self.check_view_command(
                APPEARANCE_FIRST + index as u16,
                mode == self.editor_settings.appearance,
            );
        }
    }

    fn choose_ui_language(&mut self) -> io::Result<()> {
        let available = localization::locales();
        let names: Vec<_> = available
            .iter()
            .map(|locale| {
                locale.name.to_owned()
            })
            .collect();
        let preferred = localization::load().unwrap_or(self.ui_locale);
        let selected = available
            .iter()
            .position(|locale| locale.id == preferred.id)
            .unwrap_or(0);
        let Some(crate::prompt::InputValue::Selection(index)) = crate::prompt::prompt(
            self.window,
            "Menu Language",
            "Choose the interface menu language",
            crate::prompt::Input::Select {
                names: &names,
                selected,
            },
        )?
        else {
            return Ok(());
        };
        let locale = &available[index];
        if locale.id != preferred.id {
            localization::save(locale)?;
            unsafe {
                crate::confirmation::message_box(
                    self.window,
                    w!("Restart NoteX to apply the menu language."),
                    APP_NAME_W,
                    MB_OK | MB_ICONINFORMATION,
                )
            };
        }
        Ok(())
    }

    fn toggle_project_panel(&mut self, index: usize) -> io::Result<()> {
        self.projects.toggle(self.window, index)?;
        self.layout();
        self.apply_dark_controls();
        self.check_view_command(
            projects::FIRST_PANEL + index as u16,
            self.projects.is_visible(index),
        );
        self.session_changed = true;
        Ok(())
    }

    fn editor_handles(&self) -> [HWND; 2] {
        Pane::ALL.map(|pane| self.controls(pane).editor.hwnd())
    }

    fn prepare_unwrap(&self) {
        for pane in self.panes.iter().filter(|pane| pane.selected.is_some()) {
            pane.editor.prepare_unwrap();
        }
    }

    fn remember_word_wrap(&mut self, enabled: bool) -> io::Result<()> {
        let previous = self.editor_settings;
        if previous.word_wrap != enabled {
            let updated = Settings {
                word_wrap: enabled,
                ..previous
            };
            updated.save(previous)?;
            self.editor_settings = updated;
        }
        Ok(())
    }

    fn sync_character_display_menu(&self, editor: HWND) {
        for id in [
            view_settings::SHOW_ALL_CHARACTERS,
            view_settings::SHOW_WHITESPACE,
            view_settings::SHOW_END_OF_LINE,
            view_settings::SHOW_NONPRINTING,
            view_settings::SHOW_CONTROL_CHARACTERS,
            view_settings::SHOW_INDENT_GUIDES,
            view_settings::SHOW_WRAP_MARKERS,
            view_settings::WORD_WRAP,
        ] {
            self.check_view_command(id, self.character_display.enabled(id, editor));
        }
    }

    fn check_view_command(&self, command: u16, enabled: bool) {
        let menu = self.window_view.menu();
        let flags = if enabled { MF_CHECKED } else { MF_UNCHECKED };
        unsafe { CheckMenuItem(menu, command.into(), MF_BYCOMMAND | flags) };
        if matches!(
            command,
            view_settings::WORD_WRAP
                | view_settings::SHOW_INDENT_GUIDES
                | view_settings::SHOW_ALL_CHARACTERS
                | view_settings::SYNC_VERTICAL
                | view_settings::SYNC_HORIZONTAL
                | document_list::DOCUMENT_LIST
                | document_map::DOCUMENT_MAP
                | TOGGLE_FUNCTION_LIST
                | TOGGLE_WORKSPACE
                | TOGGLE_MONITORING
        ) {
            self.toolbar.check(command, enabled);
        }
    }

    fn set_plugin_language(&mut self, index: usize, kind: isize) -> bool {
        if kind >= crate::plugin_lexer::FIRST_ID || kind == UserLanguage::legacy_id() {
            return false;
        }
        let Some(language) = Editor::language_id_from_legacy(kind) else {
            return false;
        };
        self.set_language_selection(index, Some(language.to_owned()), None);
        true
    }
}

fn pane_from_param(value: LPARAM) -> Option<Pane> {
    match value {
        0 => Some(Pane::Primary),
        1 => Some(Pane::Secondary),
        _ => None,
    }
}

impl search_files::ReplaceHost for App {
    fn project_paths(&self, selected: [bool; 3]) -> io::Result<Vec<PathBuf>> {
        self.projects.search_paths(selected)
    }

    fn open_search_paths(&self) -> Vec<(PathBuf, usize)> {
        self.tabs
            .iter()
            .filter(|tab| tab.unavailable_bookmarks.is_none() && tab.locked.is_none())
            .filter_map(|tab| Some((tab.path.clone()?, tab.id)))
            .collect()
    }

    fn open_search_source(
        &mut self,
        buffer: usize,
        max_bytes: usize,
    ) -> io::Result<Option<search_files::OpenFile>> {
        let Some(tab) = self
            .tabs
            .iter()
            .find(|tab| tab.id == buffer && tab.unavailable_bookmarks.is_none() && tab.locked.is_none())
        else {
            return Ok(None);
        };
        self.worker.attach_document(tab.document);
        if self.worker.len() > max_bytes {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Open document exceeds the search size limit",
            ));
        }
        Ok(Some(search_files::OpenFile {
            id: tab.id,
            text: self.worker.text().map_err(io::Error::other)?,
            encoding: tab.encoding,
        }))
    }

    fn replace_source(
        &mut self,
        path: &Path,
        stamp: FileStamp,
    ) -> io::Result<Option<search_files::OpenFile>> {
        self.require_write_access()?;
        let Some(index) = self.index_for_path(path) else {
            return Ok(None);
        };
        let tab = &self.tabs[index];
        if tab.stamp != Some(stamp) {
            return Err(io::Error::other("The open file has changed on disk"));
        }
        self.worker.attach_document(tab.document);
        if self.worker.is_read_only() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "The open document is read-only",
            ));
        }
        Ok(Some(search_files::OpenFile {
            id: tab.id,
            text: self.worker.text().map_err(io::Error::other)?,
            encoding: tab.encoding,
        }))
    }

    fn replace_commit(
        &mut self,
        replacement: search_files::Replacement<'_>,
        before_open_edit: &mut dyn FnMut(HWND),
    ) -> io::Result<()> {
        self.require_write_access()?;
        if replacement.local_only
            && !session_xml::local_metadata(replacement.path)?.is_some_and(|info| info.is_file())
        {
            return Err(io::Error::other(
                "The replacement file is no longer local and available",
            ));
        }
        let index = if replacement.saved_only {
            None
        } else {
            self.index_for_path(replacement.path)
        };
        if index.map(|index| self.tabs[index].id) != replacement.open_id {
            return Err(io::Error::other(
                "File was opened or closed during replacement",
            ));
        }
        if let Some(index) = index {
            let tab = &self.tabs[index];
            self.worker.attach_document(tab.document);
            if self.worker.is_read_only()
                || tab.stamp != Some(replacement.stamp)
                || tab.encoding != replacement.encoding
                || self.worker.text().map_err(io::Error::other)? != replacement.original
            {
                return Err(io::Error::other("Open document changed during replacement"));
            }
        }
        if is_read_only_file(Some(replacement.path)) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "File is read-only",
            ));
        }
        if FileStamp::read(replacement.path)? != Some(replacement.stamp) {
            return Err(io::Error::other("File changed during replacement"));
        }
        let guard = replacement.approval.lock(replacement.path)?;
        file_backup::backup_previous(
            replacement.path,
            self.recovery_settings.backup_mode,
            self.recovery_settings.backup_directory().as_deref(),
        )?;
        drop(guard);
        document::save_approved(
            replacement.path,
            replacement.updated,
            replacement.encoding,
            Some(replacement.approval),
        )?;
        if let Some(index) = index {
            let editor = self.worker.hwnd();
            before_open_edit(editor);
            macros::without_recording(|| unsafe {
                SendMessageW(editor, 2686, 0, replacement.original.len() as isize); // SCI_SETTARGETRANGE
                SendMessageW(
                    editor,
                    2779,
                    replacement.updated.len(),
                    replacement.updated.as_ptr() as isize,
                ); // SCI_REPLACETARGETMINIMAL
            });
            self.worker.mark_saved();
            let tab = &mut self.tabs[index];
            tab.stamp = FileStamp::read(replacement.path).ok().flatten();
            tab.observed_stamp = None;
            tab.pending_save = false;
            tab.encoding_provenance.commit_conversion(tab.encoding);
            let id = tab.id;
            self.update_tab_label(index, false);
            if index == self.active {
                self.refresh(true);
            }
            self.session_changed = true;
            self.plugin_events
                .borrow_mut()
                .push(PluginEvent::window(NPPN_FILESAVED, id));
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum ReopenEncoding {
    Exact(Encoding),
    Remembered(Encoding),
}

/// A file read for a tab: a document already filled, or its text.
enum FileContents {
    Prepared(large_utf8_loader::Loaded),
    Text(String, Encoding, Option<FileStamp>),
}

/// A long file goes into a document as it is read, which holds it once in memory; the
/// whole-file reader holds it as bytes, as text and in the editor before it is done.
fn read_contents(
    path: &Path,
    known: Option<ReopenEncoding>,
    policy: editor_settings::LargeFiles,
    defaults: editor_settings::NewDocument,
    detect_encoding: bool,
    progress: &large_utf8_loader::Progress,
) -> io::Result<FileContents> {
    let expected = known.map(|(ReopenEncoding::Exact(encoding) | ReopenEncoding::Remembered(encoding))| encoding);
    if let Some(loaded) =
        large_utf8_loader::open(path, policy, defaults, detect_encoding, expected, progress)?
    {
        return Ok(FileContents::Prepared(loaded));
    }
    let (text, encoding, stamp) = read_tab_file(path, known, defaults, detect_encoding)?;
    Ok(FileContents::Text(text, encoding, stamp))
}

fn read_tab_file(
    path: &Path,
    encoding: Option<ReopenEncoding>,
    defaults: editor_settings::NewDocument,
    detect_encoding: bool,
) -> io::Result<(String, Encoding, Option<FileStamp>)> {
    let (text, encoding, stamp) = document::read_stable(path, |file| {
        decode_tab(file, path, encoding, defaults, detect_encoding)
    })?;
    Ok((text, encoding, Some(stamp)))
}

fn decode_tab(
    reader: impl io::Read,
    path: &Path,
    encoding: Option<ReopenEncoding>,
    defaults: editor_settings::NewDocument,
    detect_encoding: bool,
) -> io::Result<(String, Encoding)> {
    match encoding {
        Some(ReopenEncoding::Exact(encoding)) => Ok((document::read_as(reader, encoding)?, encoding)),
        Some(ReopenEncoding::Remembered(encoding)) => {
            document::read_with_reopen_encoding(reader, encoding)
        }
        None => document::read_for_editor(
            reader,
            path,
            defaults.open_ascii_as_ansi,
            defaults.encoding,
            detect_encoding,
        ),
    }
}

/// `read_contents` for a protected file and the key that opens it.
fn read_protected_contents(
    path: &Path,
    key: &encrypted_file::Key,
    known: Option<ReopenEncoding>,
    policy: editor_settings::LargeFiles,
    defaults: editor_settings::NewDocument,
    detect_encoding: bool,
    progress: &large_utf8_loader::Progress,
) -> io::Result<FileContents> {
    let expected = known.map(|(ReopenEncoding::Exact(encoding) | ReopenEncoding::Remembered(encoding))| encoding);
    let mut reader = encrypted_file::open_file(path, key)?;
    let stamp = FileStamp::from_metadata(&reader.get_ref().metadata()?);
    if let Some(loaded) = large_utf8_loader::open_protected(
        path, &mut reader, policy, defaults, detect_encoding, expected, progress,
    )? {
        return Ok(FileContents::Prepared(loaded));
    }
    io::Seek::rewind(&mut reader)?;
    let (text, encoding) = decode_tab(&mut reader, path, known, defaults, detect_encoding)?;
    if !document::read_path_matches(path, reader.get_ref(), stamp, false)? {
        return Err(io::Error::other(
            "The file changed while it was being read. Open it again.",
        ));
    }
    Ok(FileContents::Text(text, encoding, Some(stamp)))
}

/// A new name for the encrypted recovery copy of a protected document.
fn new_protected_recovery_name() -> io::Result<String> {
    let mut bytes = [0u8; 16];
    let status = unsafe {
        windows_sys::Win32::Security::Cryptography::BCryptGenRandom(
            null_mut(),
            bytes.as_mut_ptr(),
            16,
            windows_sys::Win32::Security::Cryptography::BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status < 0 {
        return Err(io::Error::other("Could not name a recovery copy"));
    }
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect::<String>() + ".ntx")
}

/// Writes the text of the document attached to `worker` to the encrypted recovery copy
/// `name`, encoded as the document is saved.
fn write_protected_recovery(
    worker: &Editor,
    encoding: Encoding,
    key: &encrypted_file::Key,
    name: &str,
) -> io::Result<()> {
    let path = session::protected_recovery_path(name)
        .ok_or_else(|| io::Error::other("The profile folder is not available"))?;
    std::fs::create_dir_all(path.parent().expect("recovery copies are in a folder"))?;
    let text = worker
        .text()
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    document::save_with_writer(&path, None, |writer| {
        let mut sealed = encrypted_file::Writer::new(writer, key)?;
        document::write_document(&mut sealed, &text, encoding)?;
        sealed.finish().map(drop)
    })
}

/// Deletes the encrypted recovery copies that the session no longer names.
fn remove_unused_protected_recovery(snapshot: &Snapshot) {
    let Some(directory) = session::protected_recovery_directory() else {
        return;
    };
    let named: std::collections::HashSet<&str> = snapshot
        .tabs
        .iter()
        .filter_map(|entry| entry.protected.as_ref()?.recovery.as_deref())
        .collect();
    let Ok(entries) = std::fs::read_dir(&directory) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if let Some(name) = name.to_str()
            && session::protected_recovery_path(name).is_some()
            && !named.contains(name)
        {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn is_read_only_file(path: Option<&Path>) -> bool {
    path.and_then(|path| std::fs::metadata(path).ok())
        .is_some_and(|metadata| metadata.permissions().readonly())
}

unsafe fn plugin_path(pointer: LPARAM) -> Option<PathBuf> {
    let pointer = pointer as *const u16;
    let length = (0..32_768).find(|&index| unsafe { pointer.add(index).read() == 0 })?;
    let units = unsafe { std::slice::from_raw_parts(pointer, length) };
    Some(OsString::from_wide(units).into())
}

fn plugin_pointer_message(message: u32) -> bool {
    plugin_api::is_pointer_message(message)
        || plugin_session::is_pointer_message(message)
        || dark_mode::is_menu_draw_message(message)
        || matches!(
            message,
            NPPM_GETCURRENTSCINTILLA
                | NPPM_GETCURRENTLANGTYPE
                | NPPM_SETSTATUSBAR
                | NPPM_GETENABLETHEMETEXTUREFUNC_DEPRECATED
                | NPPM_SWITCHTOFILE
                | NPPM_RELOADFILE
                | NPPM_SAVEFILE
                | NPPM_SAVECURRENTFILEAS
                | NPPM_GETLANGUAGENAME
                | NPPM_GETLANGUAGEDESC
                | NPPM_GETFULLPATHFROMBUFFERID
                | NPPM_DOOPEN
                | NPPM_GETFULLCURRENTPATH
                | NPPM_GETCURRENTDIRECTORY
                | NPPM_GETFILENAME
                | plugin_api::NPPM_GETNAMEPART
                | plugin_api::NPPM_GETEXTPART
                | NPPM_GETCURRENTWORD
                | NPPM_GETCURRENTLINESTR
                | NPPM_MSGTOPLUGIN
        )
}

struct PluginMessageFilter(HHOOK);

static FILTERED_WINDOW: AtomicPtr<c_void> = AtomicPtr::new(null_mut());

impl PluginMessageFilter {
    fn install(window: HWND) -> io::Result<Self> {
        let hook = unsafe {
            SetWindowsHookExW(
                WH_GETMESSAGE,
                Some(filter_plugin_messages),
                null_mut(),
                GetCurrentThreadId(),
            )
        };
        if hook.is_null() {
            return Err(io::Error::last_os_error());
        }
        FILTERED_WINDOW.store(window, Ordering::Relaxed);
        Ok(Self(hook))
    }
}

impl Drop for PluginMessageFilter {
    fn drop(&mut self) {
        unsafe { UnhookWindowsHookEx(self.0) };
        FILTERED_WINDOW.store(null_mut(), Ordering::Relaxed);
    }
}

unsafe extern "system" fn filter_plugin_messages(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code == HC_ACTION as i32 && lparam != 0 {
        let message = unsafe { &mut *(lparam as *mut MSG) };
        // Pointer requests must be synchronous, even when a native modal loop retrieves messages.
        if plugin_pointer_message(message.message)
            && message.hwnd == FILTERED_WINDOW.load(Ordering::Relaxed)
        {
            message.message = WM_NULL;
            message.wParam = 0;
            message.lParam = 0;
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }
}

fn legacy_command(command: LPARAM) -> Option<u16> {
    Some(match command {
        48501..=48512 => command as u16,
        42038 | 42039 | 42048..=42050 | 42082 => command as u16,
        42020 | 42026 | 42027 | 42073..=42076 | 42084..=42089 => command as u16,
        42090..=42099 => command as u16,
        44086..=44094 => command as u16,
        44095 => NEXT_TAB,
        44096 => PREVIOUS_TAB,
        44110..=44115 => command as u16,
        46165..=46179 | 46211..=46225 => command as u16,
        10005 | 10006 | 44098 | 44099 | 50003 | 50004 => command as u16,
        42051 => character_panel::CHARACTER_PANEL,
        42052 => clipboard_history::TOGGLE,
        46001 => style_configurator::COMMAND,
        47000 | 47006 | 47010 | 47012 => command as u16,
        48011 => preferences::COMMAND,
        48015 => plugin_admin::COMMAND,
        48009 => shortcut_mapper::SHORTCUT_MAPPER,
        41001 => NEW,
        41002 => OPEN,
        41003 => CLOSE_TAB,
        41004 => CLOSE_ALL,
        41005 => CLOSE_OTHERS,
        41006 => SAVE,
        41007 => SAVE_ALL,
        41008 => SAVE_AS,
        41009 => CLOSE_TABS_LEFT,
        41010 => PRINT,
        1001 => PRINT_NOW,
        41011 => EXIT,
        41012 => LOAD_SESSION,
        41013 => SAVE_SESSION,
        41014 => RELOAD,
        41015 => SAVE_COPY_AS,
        41016 => DELETE_FILE,
        41017 => RENAME_FILE,
        41018 => CLOSE_TABS_RIGHT,
        41019 => OPEN_CONTAINING_FOLDER,
        41020 => OPEN_COMMAND_PROMPT,
        41021 => REOPEN_TAB,
        41022 => OPEN_FOLDER_WORKSPACE,
        41023 => OPEN_DEFAULT_VIEWER,
        41024 => CLOSE_UNCHANGED,
        41025 => CONTAINING_FOLDER_WORKSPACE,
        41026 => CLOSE_UNPINNED,
        41027 => OPEN_POWERSHELL,
        42001 => CUT,
        42002 => COPY,
        42003 => UNDO,
        42004 => REDO,
        42005 => PASTE,
        42007 => SELECT_ALL,
        42028 => TOGGLE_READ_ONLY,
        42029 => COPY_TAB_PATH,
        42030 => COPY_TAB_NAME,
        42031 => COPY_TAB_DIRECTORY,
        42033 => TOGGLE_FILE_READ_ONLY,
        42034 => column_editor::COLUMN_EDITOR,
        42102 => ALL_READ_ONLY,
        42103 => ALL_WRITABLE,
        42018 => macros::START_RECORDING,
        42019 => macros::STOP_RECORDING,
        42021 => macros::PLAY,
        42025 => macros::SAVE_NAMED,
        42032 => macros::PLAY_MULTIPLE,
        42040 => RECENT_OPEN_ALL,
        42041 => RECENT_CLEAR,
        43001 => FIND,
        43002 => FIND_NEXT,
        43003 => REPLACE,
        43010 => FIND_PREVIOUS,
        43011 => incremental_search::TOGGLE,
        43013 => FIND_IN_FILES,
        43014 | 43015 | 43048 | 43049 => command as u16,
        43045..=43047 => command as u16,
        43022..=43044 | 43055..=43060 | 43062..=43066 => command as u16,
        43052 => find_char::FIND_CHAR_IN_RANGE,
        43054 => search::MARK,
        43061 => search::COPY_MARKED_TEXT,
        10001 => MOVE_TO_OTHER_VIEW,
        10002 => CLONE_TO_OTHER_VIEW,
        10003 => MOVE_TO_NEW_INSTANCE,
        10004 => OPEN_IN_NEW_INSTANCE,
        44100..=44103 => command as u16,
        44072 => FOCUS_OTHER_VIEW,
        44048 => PIN_TAB,
        44049 => document_info::SUMMARY,
        44070 => document_list::DOCUMENT_LIST,
        11001..=11011 | 11020..=11059 => command as u16,
        44080 => document_map::DOCUMENT_MAP,
        44081..=44083 => command as u16,
        43501..=43504 => command as u16,
        44034 => TOGGLE_ALWAYS_ON_TOP,
        44084 => TOGGLE_FUNCTION_LIST,
        44108 => function_list::FOCUS_COMMAND,
        44085 => TOGGLE_WORKSPACE,
        44097 => TOGGLE_MONITORING,
        45001 => EOL_CRLF,
        45002 => EOL_LF,
        45003 => EOL_CR,
        45004..=45013 | 45020..=45068 => command as u16,
        44009 | 44011 | 44023 | 44024 | 44027 | 44032 | 44033 | 44035 | 44036 => command as u16,
        50000 | 50001 | 50002 | 50006 | 50010 | 50011 => command as u16,
        46250 => MANAGE_USER_LANGUAGES,
        49000 => run_commands::RUN,
        49001 => run_commands::VALIDATE_SHORTCUTS,
        _ => {
            let command = u16::try_from(command).ok()?;
            if let Some(language) = Editor::language_id_from_menu(command)
                && let Some(index) =
                    Editor::supported_languages().position(|(id, _)| id == language)
            {
                return Some(FIRST_LANGUAGE + index as u16);
            }
            return Some(command).filter(|&id| {
                edit_ops::is_command(id)
                    || comments::is_command(id)
                    || navigation::is_command(id)
                    || folding::is_command(id)
                    || view_settings::is_display_command(id)
                    || change_history::is_command(id)
                    || (FIRST_USER_LANGUAGE..FIRST_USER_LANGUAGE + MAX_USER_LANGUAGES as u16)
                        .contains(&id)
            });
        }
    })
}

fn encoding_command(command: u16) -> Option<(Encoding, bool)> {
    let original = match command {
        45004 => (Encoding::system_ansi(), false),
        45005 => (Encoding::Utf8Bom, false),
        45006 => (Encoding::Utf16Be, false),
        45007 => (Encoding::Utf16Le, false),
        45008 => (Encoding::Utf8, false),
        45009 => (Encoding::system_ansi(), true),
        45010 => (Encoding::Utf8, true),
        45011 => (Encoding::Utf8Bom, true),
        45012 => (Encoding::Utf16Be, true),
        45013 => (Encoding::Utf16Le, true),
        _ => {
            for (base, convert) in [(CONVERT_ENCODING, true), (REOPEN_ENCODING, false)] {
                if let Some(index) = command.checked_sub(base)
                    && let Some(&encoding) = ENCODINGS.get(usize::from(index))
                {
                    return Some((encoding, convert));
                }
            }
            for (base, convert) in [(REOPEN_CODE_PAGE, false), (CONVERT_CODE_PAGE, true)] {
                if let Some(offset) = command.checked_sub(base)
                    && let Some(page) = document::CODE_PAGES
                        .iter()
                        .find(|page| page.original_offset == offset)
                {
                    return Encoding::from_code_page(page.id).map(|encoding| (encoding, convert));
                }
            }
            return None;
        }
    };
    Some(original)
}

fn tab_item(
    tab_bar: HWND,
    message: u32,
    index: usize,
    tab: &Tab,
    label_limit: u16,
) -> io::Result<()> {
    let name = tab.display_name();
    let compact = tab_colors::compact_label(&name, label_limit);
    let label = compact.as_deref().unwrap_or(&name);
    tab_drag::write_item(
        tab_bar,
        message,
        index,
        tab.id,
        wide(tab.decorate_label(label)),
        tab_drag::PaintRow {
            label: label.encode_utf16().collect(),
            color: tab.tab_color,
            pinned: tab.pinned,
            modified: tab.modified,
            file: if tab.protection.is_some() || tab.locked.is_some() {
                tab_colors::FileIcon::Protected
            } else {
                tab_colors::FileIcon::for_path(tab.path.as_deref())
            },
        },
    )
}

pub fn run() -> io::Result<()> {
    let started = Instant::now();
    let mut startup = Startup::from_process()?;
    if !startup.help
        && let Some(action) = startup.shell_action
    {
        return crate::shell_registration::apply(action);
    }
    if let Some(profile) = startup.profile.take() {
        crate::identity::set_profile_override(profile)?;
    } else if startup.portable {
        crate::identity::set_profile_override(crate::identity::portable_profile()?)?;
    }
    if startup.export_function_list && !startup.help {
        if let Err(error) = crate::function_list::export_headless(
            &startup.files,
            startup.language.as_deref(),
            startup.user_language.as_deref(),
        ) {
            eprintln!("NoteX: could not export Function List: {error}");
            std::process::exit(1);
        }
        return Ok(());
    }
    if startup.quick_print && !startup.help && startup.files.is_empty() {
        return Ok(());
    }
    let instance = unsafe { GetModuleHandleW(null()) };
    if instance.is_null() {
        return Err(io::Error::last_os_error());
    }
    Editor::register(instance)?;
    let controls = INITCOMMONCONTROLSEX {
        dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_TAB_CLASSES | ICC_TREEVIEW_CLASSES | ICC_LISTVIEW_CLASSES,
    };
    if unsafe { InitCommonControlsEx(&controls) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let class = WNDCLASSW {
        style: CS_DBLCLKS,
        lpfnWndProc: Some(window_proc),
        hInstance: instance,
        hIcon: unsafe { LoadIconW(instance, std::ptr::without_provenance(101)) },
        hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
        hbrBackground: unsafe {
            GetSysColorBrush(windows_sys::Win32::Graphics::Gdi::COLOR_BTNFACE)
        },
        lpszClassName: WINDOW_CLASS,
        ..Default::default()
    };
    if unsafe { RegisterClassW(&class) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let window = unsafe {
        CreateWindowExW(
            0,
            WINDOW_CLASS,
            APP_NAME_W,
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1000,
            700,
            null_mut(),
            null_mut(),
            instance,
            null(),
        )
    };
    if window.is_null() {
        return Err(io::Error::last_os_error());
    }
    crate::svg_icons::set_window_brand(window);
    unsafe {
        // Keep the ordinary placement and resize frame, but draw the title bar in the client area.
        let style = GetWindowLongW(window, GWL_STYLE) as u32;
        SetWindowLongW(window, GWL_STYLE, (style & !WS_CAPTION) as i32);
        SetWindowPos(
            window,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }

    let result = run_window(window, instance, &mut startup, started);
    if unsafe { IsWindow(window) } != 0 {
        unsafe { DestroyWindow(window) };
    }
    if result? {
        restart_for_plugins(&startup)?;
    }
    Ok(())
}

fn restart_for_plugins(startup: &Startup) -> io::Result<()> {
    let mut child = std::process::Command::new(std::env::current_exe()?);
    child.arg("--apply-plugin-changes");
    if let Some(profile) = crate::identity::profile_dir() {
        child.arg("--profile").arg(profile);
    }
    for (enabled, option) in [
        (startup.multi_instance, "--multi-instance"),
        (startup.no_session, "--no-session"),
        (startup.no_plugins, "-noPlugin"),
        (startup.load_installed_plugins, "--load-installed-plugins"),
        (startup.system_tray, "--system-tray"),
        (startup.always_on_top, "-alwaysOnTop"),
        (startup.hide_tab_bars, "-notabbar"),
        (startup.forbid_saving, "-fullReadOnlySavingForbidden"),
        (
            startup.all_read_only && !startup.forbid_saving,
            "-fullReadOnly",
        ),
    ] {
        if enabled {
            child.arg(option);
        }
    }
    if let Some(locale) = &startup.locale {
        child.arg(format!("-L{locale}"));
    }
    if let Some(title) = &startup.title_suffix {
        child.arg(format!("-titleAdd={title}"));
    }
    for path in &startup.plugins {
        if !plugin_admin::removal_pending(path) {
            child.arg("--plugin").arg(path);
        }
    }
    child.spawn().map(|_| ())
}

fn run_window(
    window: HWND,
    instance: HINSTANCE,
    startup: &mut Startup,
    started: Instant,
) -> io::Result<bool> {
    if startup.help {
        return app_info::arguments(window).map(|()| false);
    }
    startup.session_files &= startup.files.len() == 1;
    let mut primary = None;
    let instance_options = startup.multi_instance
        || startup.no_session
        || startup.no_plugins
        || startup.all_read_only
        || startup.always_on_top
        || startup.hide_tab_bars
        || startup.title_suffix.is_some();
    if !instance_options && let Some(profile) = crate::identity::profile_dir() {
        let mut coordinator = Instance::acquire(&profile)?;
        if coordinator.is_primary() {
            primary = Some(coordinator);
        } else if instance::always_new_window(&profile) {
            startup.no_session = true;
        } else if !startup.load_installed_plugins
            && startup.plugins.is_empty()
            && !startup.apply_plugin_changes
        {
            let request = StartupRequest {
                paths: startup.files.clone(),
                open_session: startup.session_files,
                folders_as_workspace: startup.folders_as_workspace,
                read_only: startup.read_only,
                recursive: startup.recursive,
                line: startup.line,
                column: startup.column,
                position: startup.position,
                language: startup.language.clone(),
                user_language: startup.user_language.clone(),
                monitor: startup.monitor,
                plugin_message: startup.plugin_message.clone(),
            };
            match coordinator.handoff(&request)? {
                instance::Delivery::Forwarded => return Ok(false),
                instance::Delivery::Primary => primary = Some(coordinator),
            }
        }
    }
    if primary.is_some()
        && let Err(error) = instance::register_os_restart(startup)
    {
        eprintln!("Could not register Windows application restart: {error}");
    }
    let _plugin_filter = PluginMessageFilter::install(window)?;
    let selection = startup
        .locale
        .as_deref()
        .and_then(localization::find)
        .map(localization::Selection::explicit)
        .unwrap_or_else(|| {
            localization::load_selection().unwrap_or_else(|error| {
                show_error(window, "Could not load the menu language", &error);
                localization::Selection::default()
            })
        });
    let locale = selection.locale;
    crate::ui_text::use_korean(locale.id == "korean");
    let editor_settings = Settings::load().unwrap_or_else(|error| {
        show_error(window, "Could not load editor settings", &error);
        Settings::default()
    });
    let (menu, user_language_menu, recent_menu, run_menu, window_menu) =
        build_menu(locale, editor_settings.language_menu)?;
    if unsafe { SetMenu(window, menu.0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    menu.transfer();
    let recovery_settings = recovery_settings::Settings::load().unwrap_or_else(|error| {
        show_error(window, "Could not load recovery settings", &error);
        recovery_settings::Settings::default()
    });
    let session = if startup.no_session || !recovery_settings.remember_session {
        None
    } else {
        Session::open().unwrap_or_else(|error| {
            show_error(window, "Could not enable session recovery", &error);
            None
        })
    };
    let mut state = App::new(
        window,
        instance,
        session,
        startup.system_tray,
        locale,
        editor_settings,
    )?;
    state.native_language_filename = selection.native_filename;
    state.session_disabled = startup.no_session;
    state.show_function_list = !startup.quick_print
        && editor_settings.show_function_list
        && (!startup.no_session || editor_settings.keep_function_list_no_session);
    if startup.quick_print {
        state.recent = None;
    }
    state.recovery_settings = recovery_settings;
    state.update_recovery_menu();
    state.apply_window_font(&state.metrics);
    state
        .header
        .add_title_menus(state.window_view.menu(), instance, &state.metrics)?;
    state.plugin_host.set_owner(window);
    state.user_language_menu = user_language_menu;
    state.recent_menu = recent_menu;
    state.refresh_recent_menu();
    state.run_menu = run_menu;
    state.window_menu = window_menu;
    state.refresh_run_menu();
    state.update_editor_settings_menu();
    state.sync_character_display_menu(state.active_editor().hwnd());
    state.check_view_command(SYNC_ZOOM, state.sync_zoom);
    state.apply_line_number_width();
    state.apply_dark_controls();
    state.header.set_rail_icons(state.editor_settings.rail_icons);
    state.hide_tab_bars = startup.hide_tab_bars || state.editor_settings.hide_tab_bars;
    state
        .window_view
        .set_menu_hidden(state.editor_settings.bars.hide_menu);
    state.configure_tab_input();
    state.apply_view_options();
    state.apply_selection_drag();
    view_settings::apply_multiple_selection(
        state.editor_handles(),
        state.editor_settings.view_options.multi_selection,
    );
    state.apply_editor_chrome(
        Some(state.editor_settings.view_options.smooth_font),
        Some(state.editor_settings.view_options.border_edge),
    );
    state.apply_edge_guides();
    state.read_only_on_open = startup.all_read_only;
    state.forbid_saving = startup.forbid_saving;
    if let Some(title) = startup.title_suffix.take() {
        state.title_suffix = format!(" — {title}");
    }
    if startup.always_on_top {
        state.set_topmost(true);
    }
    if startup.no_session { state.show_function_list = false; }
    state.initialize_builtin_panels(!startup.no_session && !startup.quick_print)?;
    if startup.no_session && !startup.quick_print {
        let keep = preferences::extra::with_current(|settings| settings.keep_panels_without_session);
        let categories = [(BuiltinPanel::Clipboard,0), (BuiltinPanel::Documents,1),
            (BuiltinPanel::Characters,2), (BuiltinPanel::Workspace,3),
            (BuiltinPanel::Project1,4), (BuiltinPanel::Project2,4), (BuiltinPanel::Project3,4),
            (BuiltinPanel::DocumentMap,5), (BuiltinPanel::Functions,6)];
        let retained: Vec<_> = categories.into_iter().filter_map(|(panel,index)| keep[index].then_some(panel)).collect();
        if let Some(panels) = &state.builtin_panels {
            state.builtin_restore_pending.set(panels.restore_retained_visibility(&retained));
        }
        state.sync_builtin_panels()?;
    }
    crate::preferences::extra::native::apply_editors(state.editor_handles());
    preferences::extra::menu::apply(state.window, state.window_view.menu());
    let app = RefCell::new(state);
    let mut accelerators = vec![
        ctrl(b'N', NEW),
        shortcut(0x79, 0, workbench::MENU),
        ctrl(b'O', OPEN),
        shortcut(b'O'.into(), FCONTROL | FSHIFT, QUICK_SWITCH),
        shortcut(
            b'P'.into(),
            FCONTROL | FSHIFT,
            crate::command_finder::COMMAND,
        ),
        shortcut(b'V'.into(), FCONTROL | FSHIFT, markdown_preview::COMMAND),
        shortcut(b'V'.into(), FCONTROL | FALT, markdown_preview::FULL_COMMAND),
        shortcut(b'E'.into(), FCONTROL | FALT, markdown_preview::EDIT_COMMAND),
        ctrl(b'S', SAVE),
        ctrl(b'P', PRINT),
        shortcut(b'S'.into(), FCONTROL | FSHIFT, SAVE_AS),
        ctrl(b'W', CLOSE_TAB),
        shortcut(b'T'.into(), FCONTROL | FSHIFT, REOPEN_TAB),
        shortcut(9, FCONTROL, SWITCH_NEXT),
        shortcut(9, FCONTROL | FSHIFT, SWITCH_PREVIOUS),
        shortcut(0x22, FCONTROL, NEXT_TAB),
        shortcut(0x21, FCONTROL, PREVIOUS_TAB),
        shortcut(0x22, FCONTROL | FSHIFT, TAB_FORWARD),
        shortcut(0x21, FCONTROL | FSHIFT, TAB_BACKWARD),
        ctrl(b'F', FIND),
        ctrl(b'H', REPLACE),
        ctrl(b'M', search::MARK),
        ctrl(b'G', navigation::GO_TO_LINE),
        ctrl(b'B', navigation::GO_TO_MATCHING_BRACE),
        shortcut(
            b'B'.into(),
            FCONTROL | FSHIFT,
            navigation::SELECT_MATCHING_BRACES,
        ),
        shortcut(0x20, FCONTROL, COMPLETE_API), // Ctrl+Space
        shortcut(0x0d, FCONTROL, COMPLETE_DOCUMENT), // Ctrl+Enter
        shortcut(0x20, FCONTROL | FALT, COMPLETE_PATH),
        shortcut(0x0d, FCONTROL | FALT, 42057),
        shortcut(0x0d, FCONTROL | FALT | FSHIFT, 42058),
        shortcut(0x20, FCONTROL | FSHIFT, SHOW_CALL_TIP),
        shortcut(0x71, FCONTROL, 43005), // Ctrl+F2
        shortcut(0x71, 0, 43006),        // F2
        shortcut(0x71, FSHIFT, 43007),   // Shift+F2
        shortcut(0x72, 0, FIND_NEXT),    // VK_F3
        shortcut(0x72, FSHIFT, FIND_PREVIOUS),
        shortcut(0x72, FCONTROL, search::SELECT_FIND_NEXT),
        shortcut(0x72, FCONTROL | FSHIFT, search::SELECT_FIND_PREVIOUS),
        shortcut(0x72, FCONTROL | FALT, search::VOLATILE_NEXT),
        shortcut(0x72, FCONTROL | FALT | FSHIFT, search::VOLATILE_PREVIOUS),
        shortcut(0x73, 0, crate::results_navigation::NEXT), // VK_F4
        shortcut(0x73, FSHIFT, crate::results_navigation::PREVIOUS),
        shortcut(0x76, 0, crate::results_navigation::FOCUS), // VK_F7
        shortcut(0x74, 0, run_commands::RUN),                // VK_F5
        shortcut(0x75, 0, FOCUS_OTHER_VIEW),                 // VK_F6
        shortcut(0x7a, 0, view_mode::FULL_SCREEN),           // VK_F11
        shortcut(0x7b, 0, view_mode::POST_IT),               // VK_F12
        ctrl(b'Q', 42022),
        shortcut(b'R'.into(), FCONTROL | FALT, crate::text_direction::RTL),
        shortcut(b'L'.into(), FCONTROL | FALT, crate::text_direction::LTR),
        ctrl(b'K', 42035),
        shortcut(b'C'.into(), FALT, column_editor::COLUMN_EDITOR),
        shortcut(b'K'.into(), FCONTROL | FSHIFT, 42036),
        shortcut(b'Q'.into(), FCONTROL | FSHIFT, 42023),
        shortcut(b'F'.into(), FCONTROL | FSHIFT, FIND_IN_FILES),
        shortcut(b'I'.into(), FCONTROL | FALT, incremental_search::TOGGLE),
        shortcut(b'0'.into(), FALT, folding::FOLD_ALL),
        shortcut(b'0'.into(), FALT | FSHIFT, folding::UNFOLD_ALL),
        shortcut(b'F'.into(), FCONTROL | FALT, folding::FOLD_CURRENT),
        shortcut(
            b'F'.into(),
            FCONTROL | FALT | FSHIFT,
            folding::UNFOLD_CURRENT,
        ),
    ];
    for offset in 0..folding::FOLD_LEVEL_COUNT {
        let key = u16::from(b'1') + offset;
        accelerators.push(shortcut(key, FALT, folding::FOLD_FIRST_LEVEL + offset));
        accelerators.push(shortcut(
            key,
            FALT | FSHIFT,
            folding::UNFOLD_FIRST_LEVEL + offset,
        ));
    }
    // The window procedure can borrow this state only while this frame is active.
    if let Some(primary) = &mut primary {
        primary.register(window)?;
        PRIMARY_WINDOW.store(window, Ordering::Relaxed);
        STARTUP_ACCEPTING.store(true, Ordering::Relaxed);
    }
    unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, (&raw const app) as _) };
    {
        let mut app = app.borrow_mut();
        app.active_editor().set_text("");
        app.active_editor()
            .set_eol_mode(app.editor_settings.new_document.newline as usize);
        change_history::reset_document(app.active_editor());
        app.apply_language();
        if app.read_only_on_open {
            app.set_tab_read_only(0, true);
        }
        let editors = Pane::ALL.map(|pane| app.controls(pane).editor.hwnd());
        if let Err(error) = macros::configure(&editors) {
            show_error(window, "Could not load saved macros", &error);
        }
        app.refresh(true);
        app.layout();
    }
    if !startup.quick_print {
        let show = view_mode::restore_placement(window, startup.x.zip(startup.y));
        let tray_hidden = app.borrow_mut().tray.start(show);
        unsafe {
            DragAcceptFiles(window, 1);
            if !tray_hidden {
                ShowWindow(window, show);
            }
            SetTimer(window, FILE_CHANGE_TIMER, 1_000, None);
        };
    }
    app.borrow().update_recovery_timer();
    let initialization_time = started.elapsed();
    {
        let mut app = app.borrow_mut();
        if let Err(error) = app.load_user_language_catalog() {
            show_error(window, "Could not load the user language catalog", &error);
        }
        if let Err(error) = app.load_profile_theme() {
            show_error(window, "Could not load the editor theme", &error);
        }
        if let Some(language) = app.default_user_language() {
            app.tabs[0].language = None;
            app.tabs[0].user_language = Some(language);
            app.apply_language();
        }
    }
    let data = NppData {
        npp: window,
        scintilla_main: app.borrow().controls(Pane::Primary).editor.hwnd(),
        scintilla_second: app.borrow().controls(Pane::Secondary).editor.hwnd(),
    };
    let keymap = crate::scintilla_keymap::Keymap::load().unwrap_or_else(|error| {
        show_error(window, "Could not load editor shortcut XML", &error);
        crate::scintilla_keymap::Keymap::default()
    });
    keymap.apply([data.scintilla_main, data.scintilla_second]);
    macros::reserve_editor_bindings(keymap.macro_reserved_bindings());
    if PLUGINS_SUPPORTED
        && !startup.quick_print
        && (primary.is_some() || startup.apply_plugin_changes)
        && let Err(error) =
            std::env::current_exe().and_then(|exe| plugin_admin::apply_pending(&exe))
    {
        show_error(window, "Could not apply pending plugin changes", &error);
    }
    let plugins_started = Instant::now();
    let mut plugins = Plugins::default();
    for path in startup.plugins.iter().filter(|_| !startup.quick_print) {
        let icons = app.borrow().toolbar.prepare_plugin_icons();
        if let Err(error) = icons.and_then(|()| unsafe { plugins.load(path, data) }) {
            show_error(
                window,
                &format!("Could not load {}", path.display()),
                &error,
            );
        }
    }
    if !startup.quick_print && startup.load_installed_plugins {
        match std::env::current_exe().and_then(|exe| Plugins::discover_installed(&exe)) {
            Ok(paths) => {
                for path in paths {
                    if plugin_admin::removal_pending(&path) || plugin_admin::update_pending(&path) {
                        continue;
                    }
                    let icons = app.borrow().toolbar.prepare_plugin_icons();
                    if let Err(error) =
                        icons.and_then(|()| unsafe { plugins.load_installed(&path, data) })
                    {
                        show_error(
                            window,
                            &format!("Could not load {}", path.display()),
                            &error,
                        );
                    }
                }
            }
            Err(error) => show_error(window, "Could not discover installed plugins", &error),
        }
    }
    let plugin_time = plugins_started.elapsed();
    let core_count = accelerators.len();
    plugins.install_shortcuts(&mut accelerators);
    let fixed = accelerators.split_off(core_count);
    let main_menu = app.borrow().window_view.menu();
    let legacy =
        shortcut_mapper::LegacyShortcuts::load(|command| legacy_command(command as LPARAM))
            .unwrap_or_else(|error| {
                show_error(window, "Could not load shortcut XML", &error);
                shortcut_mapper::LegacyShortcuts::default()
            });
    let mut commands = shortcut_mapper::commands_from_menu(main_menu, |id| {
        legacy.contains(id) || accelerators.iter().any(|accelerator| accelerator.cmd == id)
    });
    // The Help menu follows the Plugins menu, which needs the shortcuts.
    commands.push(shortcut_mapper::Command {
        id: crate::command_finder::COMMAND,
        label: tr("Find Command").into_owned(),
    });
    let native = vec![
        ctrl(b'Z', UNDO),
        ctrl(b'Y', REDO),
        ctrl(b'X', CUT),
        ctrl(b'C', COPY),
        ctrl(b'V', PASTE),
        shortcut(0x2d, FSHIFT, PASTE), // Shift+Insert.
        ctrl(b'A', SELECT_ALL),
    ];
    let accelerators = legacy.apply(accelerators, fixed.iter().chain(&native).copied());
    let mut mapper = match ShortcutMapper::new(accelerators, fixed, commands) {
        Ok(mapper) => mapper,
        Err(error) => {
            plugins.notify(window, NPPN_SHUTDOWN, 0);
            unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, 0) };
            app.borrow_mut().release_documents();
            unsafe { DestroyWindow(window) };
            return Err(error);
        }
    };
    mapper.reserve_native(native);
    if let Err(error) = mapper.configure_plugins(plugins.shortcut_commands()) {
        show_error(window, "Could not load plugin shortcut XML", &error);
    }
    if let Err(error) = mapper.reload() {
        show_error(window, "Could not load shortcut preferences", &error);
    }
    let plugins = Rc::new(plugins);
    {
        let mut state = app.borrow_mut();
        if PLUGINS_SUPPORTED {
            state.plugin_menu =
                install_plugin_menu(window, state.window_view.menu(), &plugins, locale)
                    .unwrap_or_else(|error| {
                        show_error(window, "Could not create the Plugins menu", &error);
                        null_mut()
                    });
        }
        if let Err(error) = install_help_menu(state.window_view.menu(), locale) {
            show_error(window, "Could not create the Help menu", &error);
        }
        if let Err(error) = mapper.update_menu(state.window_view.menu()) {
            show_error(window, "Could not update shortcut labels", &error);
        }
        let source = state.window_view.menu();
        let App {
            header, metrics, ..
        } = &mut *state;
        if let Err(error) = header.add_title_menus(source, instance, metrics) {
            show_error(window, "Could not add the title bar menus", &error);
        }
        state.header.appearance(&state.app_theme);
        state.layout();
        state.plugins = Rc::clone(&plugins);
        state.shortcut_mapper = Some(mapper);
        if let Err(error) = state.refresh_macro_shortcuts() {
            show_error(window, "Could not load saved macro shortcuts", &error);
        }
        state.plugin_events.get_mut().clear();
        let language_menu =
            unsafe { GetSubMenu(state.window_view.menu(), LANGUAGE_MENU_POSITION as i32) };
        if let Err(error) = install_external_language_menu(language_menu, plugins.external_lexers())
        {
            show_error(window, "Could not install external languages", &error);
        }
    }
    plugins.notify(window, NPPN_TBMODIFICATION, 0);
    if let Some(message) = startup.plugin_message.as_deref() {
        plugins.notify_startup_message(window, message);
    }
    let (restore_time, restore_events) = {
        let mut app = app.borrow_mut();
        let restore_started = Instant::now();
        let (recovery_events, restored) = match app.restore_session() {
            Ok(result) => result,
            Err(error) => {
                // A failed restore leaves the prior recovery source as the only
                // copy of potentially unsaved documents. Keep the lock but leave
                // that source untouched until another launch can restore it.
                app.session_restore_failed = true;
                app.update_recovery_timer();
                show_error(
                    window,
                    "Could not restore the session. Automatic recovery is paused for this run",
                    &error,
                );
                (Vec::new(), true)
            }
        };
        if !restored
            && !startup.no_session
            && !startup.session_files
            && let Some(profile) = crate::identity::profile_dir()
        {
            match app.workspace.restore_profile_defaults(&profile) {
                Ok(true) => app.set_workspace_visible(true),
                Ok(false) => {}
                Err(error) => eprintln!("Could not restore Folder as Workspace: {error}"),
            }
        }
        app.plugin_events.get_mut().extend(recovery_events);
        (
            restore_started.elapsed(),
            std::mem::take(app.plugin_events.get_mut()),
        )
    };
    plugins.notify_queued(window, restore_events);
    let opening_started = Instant::now();
    let opened = App::open_startup(&app, startup);
    let opening_time = opening_started.elapsed();
    let startup_events = {
        let mut app = app.borrow_mut();
        app.builtin_restore_pending.set(false);
        app.sync_builtin_panels()?;
        if startup.quick_print {
            let result = if opened && app.tab().path.is_some() {
                let title = app.tab().name();
                let editor = app.active_editor().hwnd();
                let path = app.tab().path.clone();
                app.printing.set_document_path(path.as_deref());
                app.printing.print(window, editor, &title, false)
            } else {
                Ok(())
            };
            unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, 0) };
            app.release_documents();
            return result.map(|()| false);
        }
        if opened {
            app.tray.restore();
        }
        if app.recovery_settings.remember_session
            && app.editor_settings.new_document.add_document_on_startup
        {
            match app.new_tab() {
                Ok(()) => app.startup_document_id = Some(app.tab().id),
                Err(error) => show_error(window, "Could not add a new document at startup", &error),
            }
        }
        if app.show_function_list
            && let Err(error) = app.refresh_function_list()
        {
            show_error(window, "Could not update the Function List", &error);
        }
        if !app.tray.is_hidden() {
            unsafe { SetFocus(app.active_editor().hwnd()) };
        }
        std::mem::take(app.plugin_events.get_mut())
    };
    plugins.notify_queued(window, startup_events);
    plugins.notify(window, NPPN_READY, 0);
    let dock_commands = app.borrow().plugin_host.dock_commands(startup.no_session);
    for (module, index) in dock_commands {
        if let Some(id) = plugins.dock_command(&module, index) {
            plugins.dispatch(id);
        }
    }
    {
        let state = app.borrow();
        state.plugin_host.finish_dock_restore(startup.no_session);
        state.layout();
    }
    app.borrow_mut().finish_startup_relay();
    if startup.show_loading_time
        && let Err(error) = app_info::loading(
            window,
            [
                ("Editor initialization", initialization_time),
                ("Plugin loading", plugin_time),
                ("Session restore", restore_time),
                ("Startup file loading", opening_time),
                ("Total loading time", started.elapsed()),
            ],
        )
    {
        show_error(window, "Could not display the loading time", &error);
    }

    let result = message_loop(window, &app);
    unsafe {
        if IsWindow(window) != 0 {
            SetWindowLongPtrW(window, GWLP_USERDATA, 0);
            app.borrow_mut().release_documents();
            DestroyWindow(window);
        }
    }
    result.map(|()| {
        let state = app.borrow();
        state.closing && state.restart_for_plugins
    })
}

fn ctrl(key: u8, command: u16) -> ACCEL {
    shortcut(key.into(), FCONTROL, command)
}

fn shortcut(key: u16, modifiers: u8, command: u16) -> ACCEL {
    ACCEL {
        fVirt: FVIRTKEY | modifiers,
        key,
        cmd: command,
    }
}

fn message_loop(window: HWND, app: &RefCell<App>) -> io::Result<()> {
    let mut message = MSG::default();
    loop {
        let (focus, preview) = {
            let mut app = app.borrow_mut();
            (app.follow_hidden_source(), app.markdown_preview.hwnd())
        };
        if let Some(focus) = focus {
            markdown_preview::focus(focus, preview);
        }
        match unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } {
            -1 => return Err(io::Error::last_os_error()),
            0 => return Ok(()),
            _ => unsafe {
                if message.hwnd == window && plugin_pointer_message(message.message) {
                    continue;
                }
                if message.message == WM_KEYDOWN {
                    let key = message.wParam as u16;
                    let route_virtual = {
                        let state = app.borrow();
                        GetFocus() == state.workspace.hwnd()
                            && state.workspace.virtual_owns_selection()
                            && (matches!(key, VK_F2 | VK_DELETE | VK_ESCAPE)
                                || (matches!(key, VK_UP | VK_DOWN)
                                    && GetKeyState(VK_CONTROL.into()) < 0))
                    };
                    if route_virtual {
                        TranslateMessage(&message);
                        DispatchMessageW(&message);
                        continue;
                    }
                }
                if message.message == WM_KEYDOWN && message.wParam == usize::from(VK_ESCAPE) {
                    let mut app = app.borrow_mut();
                    if app.side_panel_drag.is_some() || app.splitter_drag.is_some() {
                        let repaint = app.cancel_divider_drag();
                        if GetCapture() == window {
                            ReleaseCapture();
                        }
                        drop(app);
                        if repaint {
                            workbench::paint_resize(window);
                        }
                        continue;
                    }
                    if message.hwnd == app.markdown_preview.hwnd() && app.preview_full() {
                        app.set_preview_full(false);
                        continue;
                    }
                }
                if message.message == WM_KEYDOWN
                    && let Some(command) = {
                        let app = app.borrow();
                        let editing = message.hwnd == app.markdown_preview.hwnd() && app.markdown_preview.live();
                        if editing { markdown_preview::shortcut(&message) } else { None }
                    }
                {
                    if command == 0 {
                        DispatchMessageW(&message);
                    } else {
                        SendMessageW(window, WM_COMMAND, command.into(), 0);
                    }
                    continue;
                }
                let switch = app.borrow_mut().switcher.filter(&message);
                match switch {
                    document_switcher::Filter::Pass => {}
                    document_switcher::Filter::Consumed => continue,
                    document_switcher::Filter::Activate(target) => {
                        SendMessageW(
                            window,
                            WM_SWITCH_DOCUMENT,
                            target.pane,
                            target.buffer_id as isize,
                        );
                        continue;
                    }
                }
                let (dialogs, project_dialogs, hash_dialogs, plugin_dialogs, docked_results) = {
                    let app = app.borrow();
                    (
                        [
                            app.search.dialog(),
                            app.incremental_search.dialog(),
                            app.find_files.dialog(),
                            app.find_char.dialog(),
                            navigation::go_to_dialog_handle(),
                            app.column_editor.dialog(),
                            app.run_commands.dialog(),
                        ],
                        app.projects.dialogs(),
                        app.hash_tools.dialogs(),
                        app.plugin_host.modeless_windows(),
                        [app.search.results_dialog(), app.find_files.results_dialog()],
                    )
                };
                if dialogs
                    .into_iter()
                    .chain(project_dialogs)
                    .chain(hash_dialogs)
                    .any(|dialog| !dialog.is_null() && IsDialogMessageW(dialog, &message) != 0)
                {
                    continue;
                }
                if plugin_dialogs
                    .into_iter()
                    .any(|dialog| IsDialogMessageW(dialog, &message) != 0)
                {
                    continue;
                }
                if message.message == WM_KEYDOWN {
                    let finder_command = app
                        .borrow()
                        .latest_results()
                        .and_then(|(_, results)| results.shortcut(&message));
                    if let Some(command) = finder_command {
                        SendMessageW(window, WM_COMMAND, command.into(), 0);
                        continue;
                    }
                }
                let tables = {
                    let app = app.borrow();
                    [
                        app.shortcut_mapper.as_ref().map(ShortcutMapper::table),
                        app.run_commands.accelerators(),
                        macros::accelerators(),
                    ]
                };
                if !tables
                    .into_iter()
                    .flatten()
                    .any(|table| TranslateAcceleratorW(window, table.handle(), &message) != 0)
                    && !docked_results
                        .into_iter()
                        .any(|dialog| !dialog.is_null() && IsDialogMessageW(dialog, &message) != 0)
                {
                    TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            },
        }
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_WINDOWPOSCHANGING && lparam != 0 {
        let result = unsafe { DefWindowProcW(window, message, wparam, lparam) };
        view_mode::fit_maximized_window(window, unsafe { &mut *(lparam as *mut WINDOWPOS) });
        return result;
    }
    if message == WM_ERASEBKGND && dark_mode::erase_main_background(window, wparam as HDC) {
        return 1;
    }
    if message == WM_NCDESTROY {
        dark_mode::remove_main_background(window);
        divider::clear_appearance(window);
        markdown_preview::cancel_refresh(window);
        compare::clear_tracking(window);
    }
    if message == WM_COPYDATA && PRIMARY_WINDOW.load(Ordering::Relaxed) == window {
        if !STARTUP_ACCEPTING.load(Ordering::Relaxed) {
            return 0;
        }
        let Some(mut request) = (unsafe { instance::decode_copydata(lparam) }) else {
            return 0;
        };
        if request.plugin_message.is_some() && !instance::allows_forwarded_plugin_messages() {
            request.plugin_message = None;
        }
        let Ok(mut queue) = STARTUP_REQUESTS.try_lock() else {
            return 0;
        };
        if queue.len() >= 64 {
            return 0;
        }
        if unsafe { PostMessageW(window, WM_STARTUP_RELAY, 0, 0) } == 0 {
            return 0;
        }
        queue.push(request);
        return 1;
    }
    if message == WM_NOTIFY
        && lparam != 0
        && unsafe { InSendMessageEx(null_mut()) } == ISMEX_NOSEND
        && unsafe { (*(lparam as *const NMHDR)).code } == macros::SCN_MACRORECORD
    {
        unsafe { macros::record(lparam) };
    }
    if message == WM_NOTIFY && lparam != 0 && unsafe { InSendMessageEx(null_mut()) } == ISMEX_NOSEND
    {
        let header = unsafe { &*(lparam as *const NMHDR) };
        if header.code == SCN_MODIFIED {
            let event = unsafe { &*(lparam as *const ScNotification) };
            if event.modification_type & 3 != 0 {
                markdown_preview::note_source_edit();
                markdown_preview::queue_refresh(window);
                compare::text_edited(window);
            }
            if crate::selection_mark::marked(header.hwndFrom) {
                crate::selection_mark::modified(
                    header.hwndFrom,
                    event.modification_type,
                    event.position,
                    event.length,
                );
            }
        }
    }
    if message == WM_COMMAND && wparam as u16 == markdown_preview::COMMAND && lparam != 0 {
        return 0;
    }
    if message == WM_DESTROY {
        crate::selection_mark::clear();
        let _ = PRIMARY_WINDOW.compare_exchange(
            window,
            null_mut(),
            Ordering::Relaxed,
            Ordering::Relaxed,
        );
        unsafe { PostQuitMessage(0) };
        return 0;
    }

    let state = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *const RefCell<App>;
    if !state.is_null() {
        let state = unsafe { &*state };
        if matches!(message, WM_SIZE | WM_SHOWWINDOW)
            && let Ok(app) = state.try_borrow()
        {
            app.layout();
            drop(app);
            if message == WM_SIZE {
                workbench::paint_resize(window);
            }
        }
        if message == WM_PAINT
            && let Ok(app) = state.try_borrow()
        {
            let mut paint = PAINTSTRUCT::default();
            unsafe {
                let dc = BeginPaint(window, &mut paint);
                if !dc.is_null() {
                    app.paint_dividers(dc);
                }
                EndPaint(window, &paint);
            }
            return 0;
        }
        if unsafe { InSendMessageEx(null_mut()) } == ISMEX_NOSEND
            && let Some(answer) = FILE_NOTICE.with(|slot| {
                slot.borrow()
                    .as_ref()
                    .filter(|notice| notice.window == window)
                    .and_then(|notice| notice.query(message, wparam, lparam))
            })
        {
            return answer;
        }
        if message == WM_NOTIFY
            && lparam != 0
            && unsafe { InSendMessageEx(null_mut()) } == ISMEX_NOSEND
        {
            let header = unsafe { &*(lparam as *const NMHDR) };
            use windows_sys::Win32::UI::Controls::{NMTOOLBARW, TBDDRET_DEFAULT, TBN_DROPDOWN};
            if matches!(header.code, TBN_DROPDOWN | NM_RCLICK) {
                let popup = state.try_borrow().ok().and_then(|app| {
                    if header.hwndFrom != app.toolbar.hwnd() {
                        return None;
                    }
                    let command = match header.code {
                        TBN_DROPDOWN => unsafe { (*(lparam as *const NMTOOLBARW)).iItem as usize },
                        NM_RCLICK => unsafe { (*(lparam as *const NMMOUSE)).dwItemSpec },
                        _ => return None,
                    };
                    if command == usize::from(view_settings::SHOW_ALL_CHARACTERS) {
                        app.toolbar_symbol_menu().ok()
                    } else {
                        None
                    }
                });
                if let Some((menu, point)) = popup {
                    translate_menu(menu.0);
                    let command = unsafe {
                        TrackPopupMenuEx(
                            menu.0,
                            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
                            point.x,
                            point.y,
                            window,
                            null(),
                        )
                    };
                    if command > 0 {
                        unsafe { PostMessageW(window, WM_COMMAND, command as usize, 0) };
                    }
                    return if header.code == NM_RCLICK {
                        1
                    } else {
                        TBDDRET_DEFAULT as LRESULT
                    };
                }
            }
        }
        if message == WM_STARTUP_RELAY || (message == WM_TIMER && wparam == STARTUP_RELAY_TIMER) {
            App::apply_forwarded_startup(state, window);
            return 0;
        }
        if message == file_ops::EXPLORER_FAILURE_MESSAGE {
            if wparam != 0 {
                let error = io::Error::from_raw_os_error(wparam as i32);
                show_error(window, "Could not open Windows Explorer", &error);
            }
            return 0;
        }
        if message == WM_DRAWITEM
            && lparam != 0
            && unsafe { InSendMessageEx(null_mut()) } == ISMEX_NOSEND
        {
            let draw = unsafe { &*(lparam as *const DRAWITEMSTRUCT) };
            if workbench::draw_button(draw) || tab_drag::draw_item(draw) {
                return 1;
            }
        }
        if dark_mode::is_menu_draw_message(message) {
            if unsafe { InSendMessageEx(null_mut()) } != ISMEX_NOSEND {
                return 0;
            }
            if let Ok(app) = state.try_borrow()
                && let Some(result) =
                    unsafe { app.app_theme.draw_menu_message(window, message, lparam) }
            {
                return result;
            }
        }
        if message == WM_NOTIFY
            && lparam != 0
            && unsafe { InSendMessageEx(null_mut()) } == ISMEX_NOSEND
        {
            let header = unsafe { &*(lparam as *const NMHDR) };
            if header.code == NM_CUSTOMDRAW {
                if let Some(result) =
                    tab_drag::draw_empty_background(unsafe { &*(lparam as *const _) })
                {
                    return result;
                }
                if let Ok(app) = state.try_borrow() {
                    if header.hwndFrom == app.document_list.hwnd() {
                        return app.draw_document_list_colors(unsafe {
                            &mut *(lparam as *mut NMLVCUSTOMDRAW)
                        });
                    }
                    if header.hwndFrom == app.toolbar.hwnd()
                        && let Some(result) = app
                            .app_theme
                            .draw_toolbar(unsafe { &mut *(lparam as *mut NMTBCUSTOMDRAW) })
                    {
                        return result;
                    }
                }
            }
        }
        if message == WM_COMMAND
            && (run_commands::is_execution_command(wparam as u16)
                || macros::is_accelerator_command(wparam as u16))
            && unsafe { InSendMessageEx(null_mut()) != ISMEX_NOSEND }
        {
            return 0;
        }
        if (message == WM_ENDSESSION && wparam != 0)
            || (message == WM_TIMER && wparam == END_SESSION_TIMER)
        {
            return end_session(window, state);
        }
        if message == WM_CLOSE || (message == WM_COMMAND && wparam as u16 == EXIT) {
            if message == WM_CLOSE
                && let Ok(mut app) = state.try_borrow_mut()
                && !app.closing
                && !app.shutdown_pending
                && app.tray.close_requested()
            {
                return 0;
            }
            return close_window(window, state);
        }
        if message == NPPM_MENUCOMMAND {
            if let Some(command) = legacy_command(lparam) {
                unsafe { SendMessageW(window, WM_COMMAND, command.into(), 0) };
                return 1;
            }
            return 0;
        }
        if let Ok(app) = state.try_borrow() {
            let plugins = Rc::clone(&app.plugins);
            let closing = app.closing;
            let dynamic_command =
                message == WM_COMMAND && app.plugin_host.is_dynamic_command(wparam as u16);
            drop(app);
            if !closing && message == WM_COMMAND && plugins.dispatch(wparam as u16) {
                return 0;
            }
            if !closing && dynamic_command {
                plugins.relay_command(wparam, lparam);
                return 0;
            }
            if message == NPPM_MSGTOPLUGIN && unsafe { InSendMessageEx(null_mut()) == ISMEX_NOSEND }
            {
                return unsafe { plugins.relay_to(wparam, lparam) } as isize;
            }
        }
        // Synchronous Scintilla notifications and modal dialogs can reenter this procedure.
        // A command updates the title and status after it has finished changing the editor.
        if message == WM_QUERYENDSESSION
            && lparam as u32 & ENDSESSION_CRITICAL == 0
            && unsafe { IsWindowEnabled(window) } == 0
        {
            return 0;
        }
        if let Ok(mut app) = state.try_borrow_mut() {
            if app.tray.shell_message(message) {
                return 0;
            }
            let mut scintilla_notice = None;
            let mut paint_resize = false;
            match message {
                WM_SETTINGCHANGE | WM_THEMECHANGED | WM_SYSCOLORCHANGE => {
                    let previous = app.app_theme.dark();
                    if app.app_theme.handle_system_message(window, message) {
                        app.apply_dark_controls();
                    }
                    if app.app_theme.dark() != previous {
                        app.apply_appearance_languages();
                        app.plugin_events
                            .borrow_mut()
                            .push(PluginEvent::window(NPPN_DARKMODECHANGED, 0));
                    }
                }
                WM_NCHITTEST => {
                    let native = unsafe { DefWindowProcW(window, message, wparam, lparam) };
                    if native == HTCLIENT as isize && app.header.caption_at(mouse_point(lparam)) {
                        return HTCAPTION as isize;
                    }
                    return native;
                }
                WM_NCLBUTTONDBLCLK if wparam == HTCAPTION as usize => {
                    let command = if unsafe { IsZoomed(window) } != 0 {
                        SC_RESTORE
                    } else {
                        SC_MAXIMIZE
                    };
                    unsafe {
                        PostMessageW(window, WM_SYSCOMMAND, command as usize, 0);
                    }
                    return 0;
                }
                WM_SYSCOMMAND => {
                    if !app.tray.system_command(wparam) {
                        let command = wparam as u32 & 0xfff0;
                        if command == SC_KEYMENU && lparam != VK_SPACE as LPARAM {
                            unsafe {
                                PostMessageW(window, WM_COMMAND, usize::from(workbench::MENU), 0);
                            }
                            return 0;
                        }
                        drop(app);
                        return unsafe { DefWindowProcW(window, message, wparam, lparam) };
                    }
                }
                tray::CALLBACK_MESSAGE => app.tray_callback(wparam, lparam),
                search::results_dock::MESSAGE if !app.closing => {
                    let editor = app.active_editor().hwnd();
                    let files = app.find_files;
                    use search::result_groups_ui::{
                        DOCUMENT_COMPLETED, FILES_COMPLETED, SELECT_DOCUMENT, SELECT_FILES,
                    };
                    let result = match wparam {
                        action
                            if u16::try_from(action)
                                .is_ok_and(search::result_listbox::is_action) =>
                        {
                            app.finder_action(action as u16, Some(lparam as HWND))
                                .map(|()| false)
                        }
                        SELECT_DOCUMENT => app
                            .search
                            .select_result_group(lparam as usize)
                            .map(|()| false),
                        SELECT_FILES => files.select_result_group(lparam as usize).map(|()| false),
                        DOCUMENT_COMPLETED | FILES_COMPLETED => {
                            let (document, file) = app.result_orders();
                            if !search::result_groups_ui::purge_enabled() {
                                Ok(false)
                            } else if wparam == DOCUMENT_COMPLETED
                                && document != 0
                                && document >= file
                            {
                                files.clear_result_groups(false).map(|()| true)
                            } else if wparam == FILES_COMPLETED && file != 0 && file >= document {
                                app.search.clear_result_groups(false).map(|()| true)
                            } else {
                                Ok(false)
                            }
                        }
                        _ => app.search.results_dock_message(
                            wparam,
                            lparam,
                            window,
                            editor,
                            files.results_panel(),
                        ),
                    };
                    match result {
                        Ok(true) => {
                            app.layout();
                            paint_resize = matches!(
                                wparam,
                                search::results_dock::RESIZE
                                    | search::results_dock::PREVIEW_SIZE
                                    | search::results_dock::CANCEL_SIZE
                            );
                        }
                        Ok(false) => {}
                        Err(error) => {
                            show_error(window, "Could not update the Search Results panel", &error)
                        }
                    }
                }
                crate::builtin_panels::CHANGED if !app.closing => {
                    if let Err(error) = app.sync_builtin_panels() { show_error(window,"Could not update built-in panels",&error); }
                    app.layout();
                }
                crate::plugin_dock::MOVE_REQUEST if !app.closing => {
                    if app.plugin_host.apply_dock_move() {
                        app.plugin_host.apply_dock_theme(&app.app_theme);
                        app.layout();
                    }
                    if let Err(error) = app.plugin_host.save_dock_snapshot(app.session_disabled) {
                        show_error(window, "Could not save the plugin panel layout", &error);
                    }
                }
                document_list::CLOSE_ROW_MESSAGE
                    if !app.closing
                        && lparam as HWND == app.document_list.hwnd()
                        && unsafe { InSendMessageEx(null_mut()) } == ISMEX_NOSEND =>
                {
                    if let Some(key) = app.document_list.key_at(wparam)
                        && let Some(index) = app
                            .tabs
                            .iter()
                            .position(|tab| tab.id == key.id && tab.visible_in(key.pane))
                    {
                        app.activate_in(index, key.pane);
                        if let Err(error) = app.close_tab() {
                            show_error(window, "Could not close the document", &error);
                        }
                    }
                }
                WM_DPICHANGED => {
                    let bounds =
                        if lparam != 0 && unsafe { InSendMessageEx(null_mut()) == ISMEX_NOSEND } {
                            Some(unsafe { *(lparam as *const RECT) })
                        } else {
                            None
                        };
                    app.change_dpi(wparam as u16 as u32, bounds);
                    crate::svg_icons::set_window_brand(window);
                }
                WM_SETFOCUS => {
                    app.refresh_toolbar();
                    unsafe { SetFocus(app.active_editor().hwnd()) };
                }
                WM_SETCURSOR if wparam as HWND == window => {
                    let mut point = POINT::default();
                    if unsafe {
                        GetCursorPos(&mut point) != 0 && ScreenToClient(window, &mut point) != 0
                    } && (app.side_panel_at(point).is_some() || app.hits_splitter(point))
                    {
                        let cursor = if app.side_panel_at(point).is_none()
                            && app.split_direction.horizontal()
                        {
                            IDC_SIZENS
                        } else {
                            IDC_SIZEWE
                        };
                        unsafe { SetCursor(LoadCursorW(null_mut(), cursor)) };
                        return 1;
                    }
                    return unsafe { DefWindowProcW(window, message, wparam, lparam) };
                }
                WM_RBUTTONUP if app.hits_splitter(mouse_point(lparam)) => {
                    if let Err(error) = app.show_splitter_menu(mouse_point(lparam)) {
                        show_error(window, "Could not open the split view menu", &error);
                    }
                }
                WM_CONTEXTMENU if wparam as HWND == app.workspace.hwnd() && !app.closing => {
                    let point = (lparam != -1).then(|| mouse_point(lparam));
                    if let Err(error) = app.show_workspace_context(point) {
                        show_error(window, "Workspace operation failed", &error);
                    }
                }
                WM_LBUTTONDOWN
                    if let Some(layout) = app
                        .split_layout
                        .get()
                        .filter(|layout| layout.hits(mouse_point(lparam))) =>
                {
                    let point = mouse_point(lparam);
                    let horizontal = app.split_direction.horizontal();
                    let line = divider::line(layout.gap, horizontal);
                    let (axis, center) = if horizontal {
                        (point.y, line.top)
                    } else {
                        (point.x, line.left)
                    };
                    unsafe { SetCapture(window) };
                    if unsafe { GetCapture() } == window {
                        app.splitter_drag = Some(SplitDrag {
                            offset: axis - center,
                            origin: axis,
                            ratio: app.split_ratio,
                        });
                    }
                }
                WM_LBUTTONDOWN if let Some(edge) = app.side_panel_at(mouse_point(lparam)) => {
                    if let Some(gap) = app.side_panel_splitters.get()[edge.index()] {
                        app.drag_side_panel(edge, gap, mouse_point(lparam).x);
                    }
                }
                workbench::PREVIEW_GRIP if !app.closing => {
                    app.drag_preview_button(wparam as i32);
                    app.track_preview_divider(None);
                    paint_resize = app.resize_divider(mouse_point(lparam));
                }
                WM_MOUSEMOVE
                    if wparam & 1 != 0
                        && (app.side_panel_drag.is_some() || app.splitter_drag.is_some()) =>
                {
                    paint_resize = app.resize_divider(mouse_point(lparam));
                }
                WM_MOUSEMOVE => app.track_preview_divider(Some(mouse_point(lparam))),
                windows_sys::Win32::UI::Controls::WM_MOUSELEAVE => app.track_preview_divider(None),
                WM_LBUTTONUP if app.side_panel_drag.is_some() || app.splitter_drag.is_some() => {
                    if let Err(error) = app.finish_divider_drag(mouse_point(lparam)) {
                        show_error(window, "Could not save panel width", &error);
                    }
                    app.track_preview_divider(Some(mouse_point(lparam)));
                    paint_resize = true;
                }
                WM_CAPTURECHANGED => {
                    paint_resize = app.cancel_divider_drag();
                    app.track_preview_divider(None);
                }
                WM_CANCELMODE if app.side_panel_drag.is_some() || app.splitter_drag.is_some() => {
                    paint_resize = app.cancel_divider_drag();
                    if unsafe { GetCapture() } == window {
                        unsafe { ReleaseCapture() };
                    }
                }
                WM_INITMENUPOPUP if wparam as HMENU == app.window_menu && !app.closing => {
                    app.refresh_window_menu();
                }
                WM_COMMAND if !app.closing => {
                    if matches!(
                        wparam as u16,
                        QUICK_SWITCH
                            | workbench::MENU
                            | workbench::MENU_OVERFLOW
                            | workbench::PREFERENCES
                            | workbench::RAIL_COMPARE
                            | workbench::RAIL_MACROS
                            | workbench::RAIL_OVERFLOW
                            | workbench::RAIL_PROTECTION
                            | workbench::FILE_PROTECTION
                            | workbench::FIRST_TITLE_MENU
                            ..=workbench::LAST_TITLE_MENU
                    ) && lparam != 0
                    {
                        unsafe { PostMessageW(window, WM_COMMAND, usize::from(wparam as u16), 0) };
                        return 0;
                    }
                    use crate::function_list::Action;
                    if let Some(action) = app.function_list.action(wparam, lparam) {
                        let result = match action {
                            Action::Render => app.function_list.render(),
                            Action::Options => app.change_function_list_default_order(),
                            Action::Reload => {
                                app.function_list.clear_cached_rule();
                                app.refresh_function_list()
                            }
                        };
                        if let Err(error) = result {
                            show_error(window, "Could not update the Function List", &error);
                        }
                    } else {
                        app.command(wparam as u16);
                    }
                }
                WM_UNLOCK_ACTIVE if !app.closing => app.unlock_shown_tab(),
                WM_UPDATE_FOUND if !app.closing => app.update_found(),
                WM_TIMER if wparam == UPDATE_TIMER => {
                    unsafe { KillTimer(window, UPDATE_TIMER) };
                    if !app.closing {
                        app.update_found();
                    }
                }
                WM_SWITCH_DOCUMENT if !app.closing => {
                    app.activate_switcher_target(document_switcher::Target {
                        pane: wparam,
                        buffer_id: lparam as usize,
                    });
                }
                WM_DROPFILES => {
                    if let Err(error) = app.open_shell_drop(wparam as HDROP) {
                        show_error(window, "Could not open dropped items", &error);
                    }
                }
                WM_TIMER if wparam == SESSION_TIMER => {
                    if app.snapshot_enabled() && app.session_changed {
                        let failed = app.write_session(true).is_err();
                        if app.session_error != failed {
                            app.session_error = failed;
                            app.refresh(false);
                        }
                    }
                }
                WM_TIMER if wparam == FUNCTION_LIST_TIMER => {
                    unsafe { KillTimer(window, FUNCTION_LIST_TIMER) };
                    if app.show_function_list {
                        let _ = app.refresh_function_list();
                    }
                }
                markdown_preview::FORMAT_CHANGED => app.header.show_format(app.markdown_preview.format()),
                WM_TIMER if wparam == markdown_preview::REFRESH_TIMER => {
                    markdown_preview::cancel_refresh(window);
                    app.markdown_preview.mark_dirty();
                    app.update_markdown_preview();
                }
                WM_TIMER if wparam == markdown_preview::IMAGE_TIMER => {
                    unsafe { KillTimer(window, markdown_preview::IMAGE_TIMER) };
                    app.update_markdown_preview();
                }
                compare::SCROLL_MESSAGE => {
                    let editors = app.editor_handles();
                    if wparam != 0 && editors.contains(&(wparam as HWND)) {
                        app.compare.scroll_to(lparam.max(0) as usize, editors);
                    }
                    app.layout();
                }
                WM_TIMER if wparam == compare::TIMER => app.poll_comparison(),
                WM_TIMER if wparam == URL_TIMER => {
                    unsafe { KillTimer(window, URL_TIMER) };
                    app.refresh_urls();
                }
                WM_TIMER if wparam == FILE_CHANGE_TIMER => {
                    if !app.closing && unsafe { IsWindowVisible(app.workspace.hwnd()) } != 0 {
                        app.workspace.refresh_changed();
                    }
                    app.check_disk_change();
                }
                search_files::PUMP_MESSAGE if !app.closing => app.find_files.pump(&mut *app),
                WM_QUERYENDSESSION => {
                    let critical = lparam as u32 & ENDSESSION_CRITICAL != 0;
                    let recoverable = app.snapshot_enabled() && !app.session_error;
                    if !critical
                        && (app.projects.has_unsaved_workspaces()
                            || (!recoverable
                                && app.tabs.iter().any(|tab| tab.modified || tab.pending_save)))
                    {
                        unsafe { PostMessageW(window, WM_COMMAND, EXIT.into(), 0) };
                        return 0;
                    }
                    return 1;
                }
                WM_NOTIFY
                    if lparam != 0 && unsafe { InSendMessageEx(null_mut()) } == ISMEX_NOSEND =>
                {
                    let notification = unsafe { &*(lparam as *const NMHDR) };
                    // Capture plugin-visible text before handling the event or
                    // invoking any nested callback that can edit the document.
                    if !app.plugins.is_empty()
                        && app.editor_handles().contains(&notification.hwndFrom)
                    {
                        scintilla_notice = unsafe { ScintillaNotice::capture(lparam) };
                    }
                    if !app.control_notification(notification, lparam) {
                        scintilla_notice = None;
                    }
                }
                _ => {
                    if let Some(result) = app.plugin_message(message, wparam, lparam) {
                        let plugins = Rc::clone(&app.plugins);
                        let events = std::mem::take(app.plugin_events.get_mut());
                        drop(app);
                        plugins.notify_queued(window, events);
                        return result;
                    }
                    drop(app);
                    return unsafe { DefWindowProcW(window, message, wparam, lparam) };
                }
            };
            let events = std::mem::take(app.plugin_events.get_mut());
            let plugins = Rc::clone(&app.plugins);
            drop(app);
            if paint_resize {
                workbench::paint_resize(window);
            }
            plugins.notify_queued(window, events);
            if let Some(notice) = scintilla_notice {
                plugins.notify_scintilla(notice);
            }
            return 0;
        }
        if message == WM_DROPFILES {
            unsafe { DragFinish(wparam as HDROP) };
            return 0;
        }
        if message == WM_UPDATE_FOUND {
            // A dialog is open: offer the update after it.
            unsafe { SetTimer(window, UPDATE_TIMER, 1000, None) };
            return 0;
        }
        if matches!(message, WM_CLOSE | WM_COMMAND | WM_NOTIFY | WM_TIMER) {
            return 0;
        }
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

enum Selected {
    None,
    Characters(u64),
    /// A selection too long to count its characters on every caret move.
    Bytes(u64),
}

/// How much text the selections of `editor` hold, rectangular and multiple ones included.
fn selected_text(editor: HWND) -> Selected {
    const SCI_GETSELECTIONS: u32 = 2570;
    const SCI_GETSELECTIONNSTART: u32 = 2585;
    const SCI_GETSELECTIONNEND: u32 = 2587;
    const SCI_COUNTCHARACTERS: u32 = 2633;
    /// Counting characters reads every byte; above this many, the bytes are shown.
    const COUNTED: u64 = 1 << 20;
    let send = |message, wparam: usize, lparam: isize| unsafe { SendMessageW(editor, message, wparam, lparam) };
    let ranges: Vec<(isize, isize)> = (0..send(SCI_GETSELECTIONS, 0, 0).clamp(0, 10_000) as usize)
        .map(|index| (send(SCI_GETSELECTIONNSTART, index, 0), send(SCI_GETSELECTIONNEND, index, 0)))
        .filter(|(start, end)| end > start)
        .collect();
    let bytes: u64 = ranges.iter().map(|(start, end)| (end - start) as u64).sum();
    if bytes == 0 {
        Selected::None
    } else if bytes > COUNTED {
        Selected::Bytes(bytes)
    } else {
        Selected::Characters(
            ranges
                .iter()
                .map(|&(start, end)| send(SCI_COUNTCHARACTERS, start as usize, end).max(0) as u64)
                .sum(),
        )
    }
}

fn mouse_point(lparam: LPARAM) -> POINT {
    POINT {
        x: i32::from(lparam as i16),
        y: i32::from((lparam >> 16) as i16),
    }
}

fn side_panel_line(gap: RECT, left_sidebar: bool) -> RECT {
    if left_sidebar {
        // Align with the list's edge so the separator and the transition
        // between the sidebar and editor backgrounds are in the same place.
        RECT {
            right: (gap.left + 1).min(gap.right),
            ..gap
        }
    } else {
        divider::line(gap, false)
    }
}

fn close_window(window: HWND, state: &RefCell<App>) -> LRESULT {
    let plugins = {
        let Ok(mut app) = state.try_borrow_mut() else {
            return 0;
        };
        if app.closing || app.shutdown_pending {
            return 0;
        }
        STARTUP_ACCEPTING.store(false, Ordering::Relaxed);
        // Process already acknowledged requests before starting shutdown.
        // A close posted by a plugin during that processing can be retried.
        let has_requests = STARTUP_REQUESTS.lock().is_ok_and(|queue| !queue.is_empty());
        if has_requests || !app.startup_relay_ready {
            app.close_after_startup_relay = true;
            if app.startup_relay_ready {
                unsafe { PostMessageW(window, WM_STARTUP_RELAY, 0, 0) };
            }
            return 0;
        }
        if let Some(release) = app.pending_update.take() {
            app.offer_update(release, false);
        }
        app.shutdown_pending = true;
        Rc::clone(&app.plugins)
    };
    plugins.notify(window, NPPN_BEFORESHUTDOWN, 0);
    if unsafe { IsWindow(window) } == 0 {
        return 0;
    }
    let (shutdown, events) = {
        let mut app = state.borrow_mut();
        let shutdown = app.close();
        (shutdown, std::mem::take(app.plugin_events.get_mut()))
    };
    plugins.notify_queued(window, events);
    if !shutdown {
        plugins.notify(window, NPPN_CANCELSHUTDOWN, 0);
        let mut app = state.borrow_mut();
        app.shutdown_pending = false;
        app.restart_for_plugins = false;
        if PRIMARY_WINDOW.load(Ordering::Relaxed) == window {
            STARTUP_ACCEPTING.store(true, Ordering::Relaxed);
        }
        if std::mem::take(&mut app.update_waiting) {
            unsafe {
                crate::confirmation::message_box(
                    window,
                    w!("NoteX stayed open, so the update is not installed."),
                    w!("Update NoteX"),
                    MB_OK | MB_ICONINFORMATION,
                )
            };
        }
    } else if unsafe { IsWindow(window) } != 0 {
        finish_shutdown(window, state, &plugins);
    }
    0
}

fn end_session(window: HWND, state: &RefCell<App>) -> LRESULT {
    let plugins = {
        let Ok(mut app) = state.try_borrow_mut() else {
            unsafe { SetTimer(window, END_SESSION_TIMER, 100, None) };
            return 0;
        };
        unsafe { KillTimer(window, END_SESSION_TIMER) };
        if app.closing || app.shutdown_pending {
            return 0;
        }
        app.shutdown_pending = true;
        app.restart_for_plugins = false;
        STARTUP_ACCEPTING.store(false, Ordering::Relaxed);
        Rc::clone(&app.plugins)
    };
    plugins.notify(window, NPPN_BEFORESHUTDOWN, 0);
    if unsafe { IsWindow(window) } != 0 {
        let mut app = state.borrow_mut();
        let snapshot = app.snapshot_enabled();
        let _ = app.write_session(snapshot);
        let _ = app.window_view.save_placement(app.tray.startup_maximized());
        app.save_view_preferences();
        let _ = app.plugin_host.save_dock_snapshot(app.session_disabled);
        app.closing = true;
        drop(app);
        finish_shutdown(window, state, &plugins);
    }
    0
}

fn finish_shutdown(window: HWND, state: &RefCell<App>, plugins: &Plugins) {
    let (result, events) = {
        let mut app = state.borrow_mut();
        let indices = (0..app.tabs.len()).collect();
        let result = if plugins.is_empty() {
            Ok(())
        } else {
            app.close_confirmed_views(indices, None)
        };
        (result, std::mem::take(app.plugin_events.get_mut()))
    };
    plugins.notify_queued(window, events);
    if let Err(error) = result {
        eprintln!("Could not close all plugin buffers: {error}");
    }
    plugins.notify(window, NPPN_SHUTDOWN, 0);
    unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, 0) };
    let mut app = state.borrow_mut();
    app.tray.remove();
    app.release_documents();
    drop(app);
    unsafe { DestroyWindow(window) };
}

fn menu_containing_item(menu: HMENU, command: u16) -> HMENU {
    for index in 0..unsafe { GetMenuItemCount(menu) }.max(0) {
        if unsafe { GetMenuItemID(menu, index) } == u32::from(command) {
            return menu;
        }
        let submenu = unsafe { GetSubMenu(menu, index) };
        if !submenu.is_null() {
            let containing = menu_containing_item(submenu, command);
            if !containing.is_null() {
                return containing;
            }
        }
    }
    null_mut()
}

struct Menu(HMENU);

impl Menu {
    fn new(handle: HMENU) -> io::Result<Self> {
        if handle.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(handle))
        }
    }

    fn append(&self, flags: u32, id: usize, text: *const u16) -> io::Result<()> {
        if unsafe { AppendMenuW(self.0, flags, id, text) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    fn commands(&self, items: &[(u16, *const u16)]) -> io::Result<()> {
        items
            .iter()
            .try_for_each(|&(id, text)| self.append(MF_STRING, id.into(), text))
    }

    fn separator(&self) -> io::Result<()> {
        self.append(MF_SEPARATOR, 0, null())
    }

    fn submenu(&self, menu: Self, text: *const u16) -> io::Result<()> {
        self.append(MF_POPUP, menu.0 as usize, text)?;
        menu.transfer();
        Ok(())
    }

    fn transfer(mut self) {
        self.0 = null_mut();
    }
}

impl Drop for Menu {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { DestroyMenu(self.0) };
        }
    }
}

fn tab_color_menu(locale: &Locale, selected: Option<Option<u8>>) -> io::Result<Menu> {
    let menu = Menu::new(crate::dark_mode::create_popup_menu())?;
    for command in (tab_colors::FIRST..=tab_colors::LAST).chain([tab_colors::CLEAR]) {
        let color = command
            .checked_sub(tab_colors::FIRST)
            .map(|value| value as u8);
        let fallback = color.map_or_else(
            || "Remove Color".to_owned(),
            |id| format!("Apply Color {}", id + 1),
        );
        let label = wide(locale.command_label(command).unwrap_or(&fallback));
        let flags = if selected == Some(color) {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING
        };
        menu.append(flags, command.into(), label.as_ptr())?;
    }
    Ok(menu)
}

fn install_external_language_menu(language: HMENU, lexers: &[ExternalLexer]) -> io::Result<()> {
    let mut visible = lexers.iter().filter(|lexer| !lexer.excluded()).peekable();
    if visible.peek().is_none() {
        return Ok(());
    }
    let popup = Menu::new(crate::dark_mode::create_popup_menu())?;
    for lexer in visible {
        let label = wide(lexer.description().replace('&', "&&"));
        popup.append(MF_STRING, lexer.command().into(), label.as_ptr())?;
    }
    if unsafe {
        AppendMenuW(
            language,
            MF_POPUP,
            popup.0 as usize,
            w!("External Languages"),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    popup.transfer();
    Ok(())
}

fn build_language_menu(
    locale: &Locale,
    language_settings: crate::legacy_settings::LanguageMenu,
) -> io::Result<(Menu, HMENU)> {
    let subtitle = |key, fallback| wide(locale.submenu_label(key).unwrap_or(fallback));
    let language = Menu::new(crate::dark_mode::create_popup_menu())?;
    language.append(MF_STRING, AUTO_LANGUAGE.into(), w!("&Automatic"))?;
    let mut choices = Editor::supported_languages().enumerate();
    if let Some((index, (id, label))) = choices.next()
        && language_settings.includes(id)
    {
        language.append(
            MF_STRING,
            usize::from(FIRST_LANGUAGE) + index,
            wide(label).as_ptr(),
        )?;
    }
    let user_language = Menu::new(crate::dark_mode::create_popup_menu())?;
    user_language.append(
        MF_STRING,
        MANAGE_USER_LANGUAGES.into(),
        w!("&Manage User Defined Languages..."),
    )?;
    user_language.append(
        MF_STRING,
        IMPORT_USER_LANGUAGE.into(),
        w!("&Import Language XML..."),
    )?;
    user_language.append(MF_SEPARATOR, 0, null())?;
    let user_language_menu = user_language.0;
    language.append(
        MF_POPUP,
        user_language_menu as usize,
        subtitle("language-userDefinedLanguage", "&User Defined Language").as_ptr(),
    )?;
    user_language.transfer();
    language.append(MF_SEPARATOR, 0, null())?;
    let mut choices: Vec<_> = choices
        .filter(|(_, (id, _))| language_settings.includes(id))
        .collect();
    choices.sort_by_cached_key(|(_, (_, name))| name.to_ascii_lowercase());
    let letter = |name: &str| name.chars().next().unwrap_or('?').to_ascii_uppercase();
    if language_settings.compact {
        for chunk in choices.chunk_by(|a, b| letter(a.1.1) == letter(b.1.1)) {
            let group = Menu::new(crate::dark_mode::create_popup_menu())?;
            for &(index, (_, name)) in chunk {
                group.append(
                    MF_STRING,
                    usize::from(FIRST_LANGUAGE) + index,
                    wide(name).as_ptr(),
                )?;
            }
            language.append(
                MF_POPUP,
                group.0 as usize,
                wide(letter(chunk[0].1.1).to_string()).as_ptr(),
            )?;
            group.transfer();
        }
    } else {
        for (index, (_, name)) in choices {
            language.append(
                MF_STRING,
                usize::from(FIRST_LANGUAGE) + index,
                wide(name).as_ptr(),
            )?;
        }
    }
    Ok((language, user_language_menu))
}

/// Settings that Preferences covers. They are off the Settings menu, but Find Command and
/// the Shortcut Mapper still list them, and their check marks follow the settings. The
/// menu bar holds them as a disabled item, which no title bar menu shows.
fn append_more_settings(bar: &Menu) -> io::Result<()> {
    let more = Menu::new(crate::dark_mode::create_popup_menu())?;
    let editor_display = Menu::new(crate::dark_mode::create_popup_menu())?;
    let caret_width = Menu::new(crate::dark_mode::create_popup_menu())?;
    for (index, label) in editor_settings::CARET_LABELS.into_iter().enumerate() {
        caret_width.append(
            MF_STRING,
            usize::from(editor_settings::CARET_WIDTH_FIRST) + index,
            wide(label).as_ptr(),
        )?;
    }
    editor_display.append(MF_POPUP, caret_width.0 as usize, w!("Caret Width"))?;
    caret_width.transfer();
    let wrap_indent = Menu::new(crate::dark_mode::create_popup_menu())?;
    for (index, label) in [w!("Fixed"), w!("Aligned"), w!("Indented")]
        .into_iter()
        .enumerate()
    {
        wrap_indent.append(
            MF_STRING,
            usize::from(editor_settings::WRAP_INDENT_FIRST) + index,
            label,
        )?;
    }
    editor_display.append(MF_POPUP, wrap_indent.0 as usize, w!("Wrapped Line Indent"))?;
    wrap_indent.transfer();
    let eol_appearance = Menu::new(crate::dark_mode::create_popup_menu())?;
    for (index, label) in [
        w!("Plain"),
        w!("Rounded"),
        w!("Plain (Theme Color)"),
        w!("Rounded (Theme Color)"),
    ]
    .into_iter()
    .enumerate()
    {
        eol_appearance.append(
            MF_STRING,
            usize::from(editor_settings::EOL_APPEARANCE_FIRST) + index,
            label,
        )?;
    }
    editor_display.append(
        MF_POPUP,
        eol_appearance.0 as usize,
        w!("End of Line Appearance"),
    )?;
    eol_appearance.transfer();
    let current_line = Menu::new(crate::dark_mode::create_popup_menu())?;
    for (index, label) in [w!("Off"), w!("Highlight"), w!("Frame")]
        .into_iter()
        .enumerate()
    {
        current_line.append(
            MF_STRING,
            usize::from(editor_settings::CURRENT_LINE_FIRST) + index,
            label,
        )?;
    }
    let frame_width = Menu::new(crate::dark_mode::create_popup_menu())?;
    for (index, label) in [
        w!("1 Pixel"),
        w!("2 Pixels"),
        w!("3 Pixels"),
        w!("4 Pixels"),
        w!("5 Pixels"),
        w!("6 Pixels"),
    ]
    .into_iter()
    .enumerate()
    {
        frame_width.append(
            MF_STRING,
            usize::from(editor_settings::CURRENT_LINE_WIDTH_FIRST) + index,
            label,
        )?;
    }
    current_line.append(MF_POPUP, frame_width.0 as usize, w!("Frame Width"))?;
    frame_width.transfer();
    editor_display.append(
        MF_POPUP,
        current_line.0 as usize,
        w!("Current Line Indicator"),
    )?;
    current_line.transfer();
    let folder_markers = Menu::new(crate::dark_mode::create_popup_menu())?;
    for (index, label) in [
        w!("Simple"),
        w!("Arrows"),
        w!("Circles"),
        w!("Boxes"),
        w!("Hidden"),
    ]
    .into_iter()
    .enumerate()
    {
        folder_markers.append(
            MF_STRING,
            usize::from(editor_settings::FOLD_MARKERS_FIRST) + index,
            label,
        )?;
    }
    editor_display.append(MF_POPUP, folder_markers.0 as usize, w!("Fold Markers"))?;
    folder_markers.transfer();
    for (id, label) in [
        (editor_settings::CARET_PERIOD, w!("Caret Blink Period…")),
        (
            editor_settings::SCROLL_BEYOND_LAST_LINE,
            w!("Scroll Beyond Last Line"),
        ),
        (editor_settings::VIRTUAL_SPACE, w!("Virtual Space")),
        (
            editor_settings::SHOW_LINE_NUMBER_MARGIN,
            w!("Line Number Margin"),
        ),
        (editor_settings::SHOW_BOOKMARK_MARGIN, w!("Bookmark Margin")),
        (
            editor_settings::SMOOTH_EDITOR_FONT,
            w!("Smooth Editor Font"),
        ),
        (editor_settings::EDITOR_BORDER_EDGE, w!("Editor Border")),
        (
            editor_settings::LINE_COPY_CUT,
            w!("Copy/Cut Whole Line Without Selection"),
        ),
        (editor_settings::DRAG_SELECTION, w!("Drag Selected Text")),
        (
            editor_settings::MULTIPLE_SELECTION,
            w!("Multiple Selections"),
        ),
        (
            editor_settings::COLUMN_TO_MULTI,
            w!("Convert Column Selection to Multi-Edit"),
        ),
        (edge_guides::SET_COLUMNS, w!("Column Guides…")),
        (
            edge_guides::TOGGLE_BACKGROUND,
            w!("Shade Beyond Column Guide"),
        ),
        (editor_settings::TEXT_PADDING_LEFT, w!("Left Text Padding…")),
        (
            editor_settings::TEXT_PADDING_RIGHT,
            w!("Right Text Padding…"),
        ),
        (
            editor_settings::DISTRACTION_DIVISOR,
            w!("Distraction-Free Padding…"),
        ),
        (
            editor_settings::KEEP_SELECTION_ON_RIGHT_CLICK,
            w!("Right Click Keeps Selection"),
        ),
    ] {
        editor_display.append(MF_STRING, id.into(), label)?;
    }
    more.append(MF_POPUP, editor_display.0 as usize, w!("Editor Display"))?;
    editor_display.transfer();
    let tab_buttons = Menu::new(crate::dark_mode::create_popup_menu())?;
    tab_buttons.append(
        MF_STRING,
        editor_settings::TAB_CLOSE_BUTTONS.into(),
        w!("Close Buttons"),
    )?;
    tab_buttons.append(
        MF_STRING,
        editor_settings::TAB_INACTIVE_BUTTONS.into(),
        w!("Show on Inactive Tabs"),
    )?;
    tab_buttons.append(
        MF_STRING,
        editor_settings::TAB_PIN_BUTTONS.into(),
        w!("Pin Buttons"),
    )?;
    tab_buttons.append(
        MF_STRING,
        editor_settings::TAB_PINNED_ONLY.into(),
        w!("Pin Buttons on Pinned Tabs Only"),
    )?;
    more.append(MF_POPUP, tab_buttons.0 as usize, w!("Tab Buttons"))?;
    tab_buttons.transfer();
    more.commands(&[
        (
            crate::file_dialog_settings::COMMAND,
            w!("Default Open/Save Directory…"),
        ),
        (crate::date_time::SETTINGS, w!("Date and Time Format…")),
        (
            crate::language_menu_editor::COMMAND,
            w!("Visible Programming Languages…"),
        ),
    ])?;
    let tray_menu = Menu::new(crate::dark_mode::create_popup_menu())?;
    for (offset, label) in [
        w!("Off"),
        w!("Minimize to Tray"),
        w!("Close to Tray"),
        w!("Minimize and Close to Tray"),
    ]
    .into_iter()
    .enumerate()
    {
        tray_menu.append(
            MF_STRING,
            usize::from(editor_settings::TRAY_MODE_FIRST) + offset,
            label,
        )?;
    }
    more.append(MF_POPUP, tray_menu.0 as usize, w!("Notification Area"))?;
    tray_menu.transfer();
    let line_numbers = Menu::new(crate::dark_mode::create_popup_menu())?;
    line_numbers.append(
        MF_STRING,
        editor_settings::LINE_NUMBER_DYNAMIC.into(),
        w!("Dynamic"),
    )?;
    line_numbers.append(
        MF_STRING,
        editor_settings::LINE_NUMBER_CONSTANT.into(),
        w!("Constant"),
    )?;
    more.append(MF_POPUP, line_numbers.0 as usize, w!("Line Number Width"))?;
    line_numbers.transfer();
    let pairs = Menu::new(crate::dark_mode::create_popup_menu())?;
    for (id, label) in [
        (editor_settings::PAIR_PARENTHESES, w!("Parentheses")),
        (editor_settings::PAIR_BRACKETS, w!("Square Brackets")),
        (editor_settings::PAIR_BRACES, w!("Braces")),
        (editor_settings::PAIR_SINGLE_QUOTES, w!("Single Quotes")),
        (editor_settings::PAIR_DOUBLE_QUOTES, w!("Double Quotes")),
        (editor_settings::PAIR_TAGS, w!("HTML and XML Tags")),
        (editor_settings::PAIR_CUSTOM_FIRST, w!("Custom Pair 1...")),
        (
            editor_settings::PAIR_CUSTOM_FIRST + 1,
            w!("Custom Pair 2..."),
        ),
        (editor_settings::PAIR_CUSTOM_LAST, w!("Custom Pair 3...")),
    ] {
        pairs.append(MF_STRING, id.into(), label)?;
    }
    more.append(MF_POPUP, pairs.0 as usize, w!("&Matching Pairs"))?;
    pairs.transfer();
    let links = Menu::new(crate::dark_mode::create_popup_menu())?;
    for (index, label) in [
        w!("Off"),
        w!("Underline on Hover"),
        w!("Underline"),
        w!("Box on Hover"),
        w!("Underline and Box on Hover"),
    ]
    .into_iter()
    .enumerate()
    {
        links.append(
            MF_STRING,
            usize::from(editor_settings::URL_MODE_FIRST) + index,
            label,
        )?;
    }
    links.append(
        MF_STRING,
        crate::url_scheme_settings::COMMAND.into(),
        w!("Additional Link Schemes…"),
    )?;
    more.append(MF_POPUP, links.0 as usize, w!("Clickable &Links"))?;
    links.transfer();
    let changes = Menu::new(crate::dark_mode::create_popup_menu())?;
    for (index, label) in [
        w!("Off"),
        w!("Margin"),
        w!("Indicators"),
        w!("Margin and Indicators"),
    ]
    .into_iter()
    .enumerate()
    {
        changes.append(
            MF_STRING,
            usize::from(editor_settings::HISTORY_MODE_FIRST) + index,
            label,
        )?;
    }
    more.append(MF_POPUP, changes.0 as usize, w!("Change &History"))?;
    changes.transfer();
    let recovery = Menu::new(crate::dark_mode::create_popup_menu())?;
    for (id, label) in [
        (RECOVERY_REMEMBER, w!("Remember Session")),
        (RECOVERY_SNAPSHOT, w!("Restore Unsaved Edits on Restart")),
        (RECOVERY_INTERVAL, w!("Snapshot Interval...")),
        (BACKUP_NONE, w!("No Backup Before Save")),
        (BACKUP_SIMPLE, w!("Simple Backup Before Save")),
        (BACKUP_VERBOSE, w!("Timestamped Backup Before Save")),
        (BACKUP_DIRECTORY, w!("Choose Backup Folder...")),
        (BACKUP_ADJACENT, w!("Use the Document's Folder")),
    ] {
        recovery.append(MF_STRING, id.into(), label)?;
    }
    more.append(MF_POPUP, recovery.0 as usize, w!("&Recovery and Backups"))?;
    recovery.transfer();
    bar.append(MF_POPUP | MF_GRAYED, more.0 as usize, w!("More Settings"))?;
    more.transfer();
    Ok(())
}

fn build_menu(
    locale: &Locale,
    language_settings: crate::legacy_settings::LanguageMenu,
) -> io::Result<(Menu, HMENU, HMENU, HMENU, HMENU)> {
    let title = |key, fallback| wide(locale.main_label(key).unwrap_or(fallback));
    let subtitle = |key, fallback| wide(locale.submenu_label(key).unwrap_or(fallback));
    let bar = Menu::new(unsafe { CreateMenu() })?;
    let file = Menu::new(crate::dark_mode::create_popup_menu())?;
    file.commands(&[
        (NEW, w!("&New\tCtrl+N")),
        (OPEN, w!("&Open...\tCtrl+O")),
    ])?;
    let recent = Menu::new(crate::dark_mode::create_popup_menu())?;
    recent.separator()?;
    recent.commands(&[
        (REOPEN_TAB, w!("Reopen Closed Tab\tCtrl+Shift+T")),
        (RECENT_OPEN_ALL, w!("Open All Recent Files")),
        (RECENT_CLEAR, w!("Clear Recent Files")),
    ])?;
    let limits = Menu::new(crate::dark_mode::create_popup_menu())?;
    for (index, limit) in RECENT_LIMITS.into_iter().enumerate() {
        let label = if limit == 0 {
            "Disabled".to_owned()
        } else {
            limit.to_string()
        };
        limits.append(
            MF_STRING,
            usize::from(RECENT_LIMIT_START) + index,
            wide(label).as_ptr(),
        )?;
    }
    limits.append(MF_STRING, RECENT_LIMIT_CUSTOM.into(), w!("&Custom…"))?;
    recent.append(MF_POPUP, limits.0 as usize, w!("History Limit"))?;
    limits.transfer();
    let recent_menu = recent.0;
    file.submenu(recent, subtitle("file-recentFiles", "Recent &Files").as_ptr())?;
    file.commands(&[(OPEN_FOLDER_WORKSPACE, w!("Open Folder as &Workspace..."))])?;
    file.separator()?;
    file.commands(&[
        (SAVE, w!("&Save\tCtrl+S")),
        (SAVE_AS, w!("Save &As...\tCtrl+Shift+S")),
        (SAVE_ALL, w!("Sa&ve All")),
    ])?;
    let password = Menu::new(crate::dark_mode::create_popup_menu())?;
    password.commands(&[
        (SET_PASSWORD, w!("&Set or Change Password...")),
        (REMOVE_PASSWORD, w!("&Remove Password")),
        (UNLOCK_DOCUMENT, w!("&Enter Password...")),
    ])?;
    file.submenu(password, w!("Pass&word Protection"))?;
    file.separator()?;
    let manage = Menu::new(crate::dark_mode::create_popup_menu())?;
    manage.commands(&[
        (RENAME_FILE, w!("&Rename...")),
        (RELOAD, w!("Re&load from Disk")),
        (SAVE_COPY_AS, w!("Save a Cop&y As...")),
        (DELETE_FILE, w!("Move to Recycle &Bin")),
    ])?;
    manage.separator()?;
    let containing = Menu::new(crate::dark_mode::create_popup_menu())?;
    containing.commands(&[
        (OPEN_CONTAINING_FOLDER, w!("Explorer")),
        (OPEN_COMMAND_PROMPT, w!("cmd")),
        (OPEN_POWERSHELL, w!("PowerShell")),
    ])?;
    containing.separator()?;
    containing.commands(&[(CONTAINING_FOLDER_WORKSPACE, w!("Folder as Workspace"))])?;
    manage.submenu(
        containing,
        subtitle("file-openFolder", "Open Containing &Folder").as_ptr(),
    )?;
    manage.commands(&[(OPEN_DEFAULT_VIEWER, w!("Open in &Default Viewer"))])?;
    file.submenu(manage, w!("File Mana&gement"))?;
    let session = Menu::new(crate::dark_mode::create_popup_menu())?;
    session.commands(&[
        (LOAD_SESSION, w!("Load Sess&ion...")),
        (SAVE_SESSION, w!("Save Sess&ion...")),
    ])?;
    file.submenu(session, w!("Sess&ion"))?;
    let print = Menu::new(crate::dark_mode::create_popup_menu())?;
    print.commands(&[
        (PRINT, w!("&Print...\tCtrl+P")),
        (PRINT_NOW, w!("Print No&w")),
        (PRINT_SELECTION, w!("Print Selection...")),
        (PAGE_SETUP, w!("Page Setup...")),
    ])?;
    file.submenu(print, w!("&Print"))?;
    file.separator()?;
    file.commands(&[(CLOSE_TAB, w!("&Close\tCtrl+W"))])?;
    let close_multiple = Menu::new(crate::dark_mode::create_popup_menu())?;
    close_multiple.commands(&[
        (CLOSE_ALL, w!("Clos&e All")),
        (CLOSE_OTHERS, w!("Close All but Active Document")),
        (CLOSE_UNPINNED, w!("Close All but Pinned Documents")),
        (CLOSE_TABS_LEFT, w!("Close All Above")),
        (CLOSE_TABS_RIGHT, w!("Close All Below")),
        (CLOSE_UNCHANGED, w!("Close All Unchanged")),
    ])?;
    file.submenu(
        close_multiple,
        subtitle("file-closeMore", "Close &Multiple Documents").as_ptr(),
    )?;
    file.commands(&[(EXIT, w!("E&xit"))])?;
    bar.submenu(file, title("file", "&File").as_ptr())?;

    let edit = Menu::new(crate::dark_mode::create_popup_menu())?;
    edit.commands(&[(UNDO, w!("&Undo\tCtrl+Z")), (REDO, w!("&Redo\tCtrl+Y"))])?;
    edit.separator()?;
    edit.commands(&[
        (CUT, w!("Cu&t\tCtrl+X")),
        (COPY, w!("&Copy\tCtrl+C")),
        (PASTE, w!("&Paste\tCtrl+V")),
        (42006, w!("&Delete")),
        (SELECT_ALL, w!("Select &All\tCtrl+A")),
    ])?;
    edit.separator()?;
    let clipboard = Menu::new(crate::dark_mode::create_popup_menu())?;
    clipboard.commands(&[
        (clipboard_history::TOGGLE, w!("Clipboard &History")),
        (url_links::COPY_LINK, w!("Copy Link at Caret")),
    ])?;
    clipboard.separator()?;
    clipboard.commands(&[
        (COPY_TAB_PATH, w!("Copy Current Full File Path")),
        (COPY_TAB_NAME, w!("Copy Current File Name")),
        (COPY_TAB_DIRECTORY, w!("Copy Current Directory Path")),
        (COPY_OPEN_NAMES, w!("Copy All File Names")),
        (COPY_OPEN_PATHS, w!("Copy All File Paths")),
    ])?;
    clipboard.separator()?;
    clipboard.commands(&[
        (clipboard_formats::PASTE_HTML, w!("Paste HTML Content")),
        (clipboard_formats::PASTE_RTF, w!("Paste RTF Content")),
        (clipboard_formats::COPY_BINARY, w!("Copy Binary Content")),
        (clipboard_formats::CUT_BINARY, w!("Cut Binary Content")),
        (clipboard_formats::PASTE_BINARY, w!("Paste Binary Content")),
    ])?;
    edit.submenu(clipboard, w!("Clip&board"))?;
    let selecting = Menu::new(crate::dark_mode::create_popup_menu())?;
    selecting.commands(&[
        (crate::selection_mark::STREAM, w!("Begin/End &Select")),
        (
            crate::selection_mark::COLUMN,
            w!("Begin/End Select in Column Mode"),
        ),
    ])?;
    selecting.separator()?;
    for (offset, key, fallback) in [
        (0, "edit-multiSelectALL", "Multi-select All"),
        (4, "edit-multiSelectNext", "Multi-select Next"),
    ] {
        let selection = Menu::new(crate::dark_mode::create_popup_menu())?;
        for (index, label) in [
            w!("Ignore Case and Whole Word"),
            w!("Match Case"),
            w!("Match Whole Word"),
            w!("Match Case and Whole Word"),
        ]
        .into_iter()
        .enumerate()
        {
            selection.append(
                MF_STRING,
                usize::from(search::MULTI_SELECT_FIRST) + offset + index,
                label,
            )?;
        }
        selecting.append(
            MF_POPUP,
            selection.0 as usize,
            subtitle(key, fallback).as_ptr(),
        )?;
        selection.transfer();
    }
    selecting.commands(&[
        (search::MULTI_SELECT_UNDO, w!("Undo Last Selection")),
        (search::MULTI_SELECT_SKIP, w!("Skip Last Selection")),
    ])?;
    edit.submenu(selecting, w!("S&election"))?;
    let selected = Menu::new(crate::dark_mode::create_popup_menu())?;
    selected.commands(&[
        (OPEN_SELECTED_FILE, w!("Open Selected File")),
        (REVEAL_SELECTED_PATH, w!("Show Selected Path in Explorer")),
        (crate::internet_search::SEARCH, w!("Search on Internet")),
        (
            crate::internet_search::CONFIGURE,
            w!("Change Search Engine…"),
        ),
    ])?;
    selected.separator()?;
    selected.commands(&[(edit_ops::REDACT_SELECTION, w!("Redact Selection"))])?;
    edit.submenu(selected, w!("With Selected Te&xt"))?;
    let insert = Menu::new(crate::dark_mode::create_popup_menu())?;
    insert.commands(&[
        (crate::date_time::SHORT, w!("Date Time (short)")),
        (crate::date_time::LONG, w!("Date Time (long)")),
        (crate::date_time::CUSTOM, w!("Date Time (customized)")),
    ])?;
    insert.separator()?;
    insert.commands(&[
        (character_panel::CHARACTER_PANEL, w!("Character &Panel")),
        (column_editor::COLUMN_EDITOR, w!("Column Editor...\tAlt+C")),
    ])?;
    edit.submenu(insert, subtitle("edit-insert", "Insert").as_ptr())?;
    edit.separator()?;
    for (label, items) in [
        (w!("&Line Operations"), edit_ops::LINE_COMMANDS),
        (w!("&Sort Lines"), edit_ops::SORT_COMMANDS),
        (w!("Convert &Case"), edit_ops::CASE_COMMANDS),
        (w!("&Whitespace Operations"), edit_ops::WHITESPACE_COMMANDS),
    ] {
        let group = Menu::new(crate::dark_mode::create_popup_menu())?;
        for &(id, text) in items {
            group.append(MF_STRING, id.into(), wide(text).as_ptr())?;
        }
        edit.append(MF_POPUP, group.0 as usize, label)?;
        group.transfer();
    }
    let comment_menu = Menu::new(crate::dark_mode::create_popup_menu())?;
    for &(id, label) in comments::COMMANDS {
        let shortcut = match id {
            42022 => "\tCtrl+Q",
            42035 => "\tCtrl+K",
            42036 => "\tCtrl+Shift+K",
            42023 => "\tCtrl+Shift+Q",
            _ => "",
        };
        comment_menu.append(
            MF_STRING,
            id.into(),
            wide(format!("{label}{shortcut}")).as_ptr(),
        )?;
    }
    edit.append(
        MF_POPUP,
        comment_menu.0 as usize,
        subtitle("edit-comment", "Comment/&Uncomment").as_ptr(),
    )?;
    comment_menu.transfer();
    let completion = Menu::new(crate::dark_mode::create_popup_menu())?;
    for (id, text) in [
        (COMPLETE_API, w!("Language Completion\tCtrl+Space")),
        (COMPLETE_DOCUMENT, w!("Document Words\tCtrl+Enter")),
        (COMPLETE_PATH, w!("Path Completion\tCtrl+Alt+Space")),
        (SHOW_CALL_TIP, w!("Function Parameters\tCtrl+Shift+Space")),
        (PREVIOUS_CALL_TIP, w!("Previous Signature")),
        (NEXT_CALL_TIP, w!("Next Signature")),
    ] {
        completion.append(MF_STRING, id.into(), text)?;
    }
    edit.append(
        MF_POPUP,
        completion.0 as usize,
        subtitle("edit-autoCompletion", "&Auto-Completion").as_ptr(),
    )?;
    completion.transfer();
    edit.separator()?;
    let read_only = Menu::new(crate::dark_mode::create_popup_menu())?;
    read_only.commands(&[
        (TOGGLE_READ_ONLY, w!("Toggle Document Read Only")),
        (TOGGLE_FILE_READ_ONLY, w!("Toggle File Read-Only Attribute")),
        (ALL_READ_ONLY, w!("Set All Documents Read Only")),
        (ALL_WRITABLE, w!("Clear Read Only from All Documents")),
    ])?;
    edit.submenu(read_only, w!("Read &Only"))?;
    bar.submenu(edit, title("edit", "&Edit").as_ptr())?;

    let search = Menu::new(crate::dark_mode::create_popup_menu())?;
    search.commands(&[
        (FIND, w!("&Find...\tCtrl+F")),
        (REPLACE, w!("&Replace...\tCtrl+H")),
        (FIND_IN_FILES, w!("Find in Fi&les...\tCtrl+Shift+F")),
        (FIND_NEXT, w!("Find &Next\tF3")),
        (FIND_PREVIOUS, w!("Find &Previous\tShift+F3")),
        (
            incremental_search::TOGGLE,
            w!("&Incremental Search\tCtrl+Alt+I"),
        ),
        (navigation::GO_TO_LINE, w!("&Go To...\tCtrl+G")),
    ])?;
    search.separator()?;
    let results = Menu::new(crate::dark_mode::create_popup_menu())?;
    results.commands(&[
        (
            crate::results_navigation::FOCUS,
            w!("Focus on Found Results\tF7"),
        ),
        (
            crate::results_navigation::NEXT,
            w!("Go to Next Found Result\tF4"),
        ),
        (
            crate::results_navigation::PREVIOUS,
            w!("Go to Previous Found Result\tShift+F4"),
        ),
    ])?;
    search.submenu(results, w!("Found Res&ults"))?;
    let marks = Menu::new(crate::dark_mode::create_popup_menu())?;
    marks.commands(&[(search::MARK, w!("&Mark...\tCtrl+M"))])?;
    marks.separator()?;
    for (key, title, first, stride, prefix, trailing) in [
        (
            "search-markAll",
            "Style &All Occurrences of Token",
            43022,
            2,
            "Using ",
            &[][..],
        ),
        (
            "search-markOne",
            "Style &One Token",
            43062,
            1,
            "Using ",
            &[][..],
        ),
        (
            "search-unmarkAll",
            "Clear Style",
            43023,
            2,
            "Clear ",
            &[(43032, "Clear All Styles")][..],
        ),
        (
            "search-jumpUp",
            "&Jump Up",
            43033,
            1,
            "",
            &[(43038, "Find Mark Style")][..],
        ),
        (
            "search-jumpDown",
            "Jump &Down",
            43039,
            1,
            "",
            &[(43044, "Find Mark Style")][..],
        ),
        (
            "search-copyStyledText",
            "&Copy Styled Text",
            43055,
            1,
            "",
            &[
                (43060, "All Styles"),
                (search::COPY_MARKED_TEXT, "Find Mark Style"),
            ][..],
        ),
    ] {
        let styles = Menu::new(crate::dark_mode::create_popup_menu())?;
        for (index, label) in [
            "1st Style",
            "2nd Style",
            "3rd Style",
            "4th Style",
            "5th Style",
        ]
        .into_iter()
        .enumerate()
        {
            let text = wide(format!("{prefix}{label}"));
            styles.append(MF_STRING, first + stride * index, text.as_ptr())?;
        }
        for &(id, label) in trailing {
            let text = wide(label);
            styles.append(MF_STRING, id.into(), text.as_ptr())?;
        }
        marks.append(MF_POPUP, styles.0 as usize, subtitle(key, title).as_ptr())?;
        styles.transfer();
    }
    search.submenu(marks, w!("Mark with &Styles"))?;
    let bookmarks = Menu::new(crate::dark_mode::create_popup_menu())?;
    for &(id, name) in navigation::BOOKMARK_COMMANDS {
        bookmarks.append(MF_STRING, id.into(), wide(name).as_ptr())?;
    }
    search.append(
        MF_POPUP,
        bookmarks.0 as usize,
        subtitle("search-bookmark", "&Bookmarks").as_ptr(),
    )?;
    bookmarks.transfer();
    let changes = Menu::new(crate::dark_mode::create_popup_menu())?;
    for (id, label) in [
        (change_history::NEXT, w!("Next Change")),
        (change_history::PREVIOUS, w!("Previous Change")),
        (change_history::CLEAR, w!("Clear Change History")),
    ] {
        changes.append(MF_STRING, id.into(), label)?;
    }
    search.append(
        MF_POPUP,
        changes.0 as usize,
        subtitle("search-changeHistory", "Change &History").as_ptr(),
    )?;
    changes.transfer();
    let braces = Menu::new(crate::dark_mode::create_popup_menu())?;
    braces.commands(&[
        (
            navigation::GO_TO_MATCHING_BRACE,
            w!("Go to &Matching Brace\tCtrl+B"),
        ),
        (
            navigation::SELECT_MATCHING_BRACES,
            w!("Select All In-betw&een {} [] or ()\tCtrl+Shift+B"),
        ),
    ])?;
    search.submenu(braces, w!("Br&ackets"))?;
    let more = Menu::new(crate::dark_mode::create_popup_menu())?;
    more.commands(&[
        (
            search::SELECT_FIND_NEXT,
            w!("Select and Find Next\tCtrl+F3"),
        ),
        (
            search::SELECT_FIND_PREVIOUS,
            w!("Select and Find Previous\tCtrl+Shift+F3"),
        ),
        (
            search::VOLATILE_NEXT,
            w!("Find (Volatile) Next\tCtrl+Alt+F3"),
        ),
        (
            search::VOLATILE_PREVIOUS,
            w!("Find (Volatile) Previous\tCtrl+Alt+Shift+F3"),
        ),
    ])?;
    more.separator()?;
    more.commands(&[
        (search_files::FIND_IN_PROJECTS, w!("Find in &Projects...")),
        (
            find_char::FIND_CHAR_IN_RANGE,
            w!("Find Characters in Range..."),
        ),
    ])?;
    search.submenu(more, w!("M&ore Find Commands"))?;
    bar.submenu(search, title("search", "&Search").as_ptr())?;

    let view = Menu::new(crate::dark_mode::create_popup_menu())?;
    view.commands(&[
        (view_settings::WORD_WRAP, w!("Word &Wrap")),
        (
            markdown_preview::COMMAND,
            w!("Markdown Preview\tCtrl+Shift+V"),
        ),
        (
            markdown_preview::FULL_COMMAND,
            w!("Show Only the Preview\tCtrl+Alt+V"),
        ),
        (
            markdown_preview::EDIT_COMMAND,
            w!("Edit in the Preview\tCtrl+Alt+E"),
        ),
        (TOGGLE_FUNCTION_LIST, w!("Function &List")),
    ])?;
    view.separator()?;
    let tabs = Menu::new(crate::dark_mode::create_popup_menu())?;
    tabs.commands(&[
        (NEXT_TAB, w!("&Next Tab\tCtrl+Page Down")),
        (PREVIOUS_TAB, w!("&Previous Tab\tCtrl+Page Up")),
        (SWITCH_NEXT, w!("Switch to Next Document\tCtrl+Tab")),
        (
            SWITCH_PREVIOUS,
            w!("Switch to Previous Document\tCtrl+Shift+Tab"),
        ),
        (QUICK_SWITCH, w!("Go to Open File…\tCtrl+Shift+O")),
    ])?;
    tabs.separator()?;
    tabs.commands(&[
        (TAB_TO_START, w!("Move Tab to Start")),
        (TAB_TO_END, w!("Move Tab to End")),
        (TAB_FORWARD, w!("Move Tab Forward\tCtrl+Shift+Page Down")),
        (TAB_BACKWARD, w!("Move Tab Backward\tCtrl+Shift+Page Up")),
    ])?;
    tabs.separator()?;
    tabs.commands(&[(PIN_TAB, w!("Pin or Unpin Current Tab"))])?;
    tabs.submenu(tab_color_menu(locale, Some(None))?, w!("Tab Color"))?;
    view.submenu(tabs, w!("&Tabs"))?;
    let split = Menu::new(crate::dark_mode::create_popup_menu())?;
    split.commands(&[
        (MOVE_TO_OTHER_VIEW, w!("Move Tab to Other &View")),
        (CLONE_TO_OTHER_VIEW, w!("&Clone Tab to Other View")),
        (FOCUS_OTHER_VIEW, w!("Focus Other View\tF6")),
        (
            view_settings::SYNC_VERTICAL,
            w!("Synchronize Vertical Scrolling"),
        ),
        (
            view_settings::SYNC_HORIZONTAL,
            w!("Synchronize Horizontal Scrolling"),
        ),
    ])?;
    split.separator()?;
    split.commands(&[
        (MOVE_TO_NEW_INSTANCE, w!("Move to New Instance")),
        (OPEN_IN_NEW_INSTANCE, w!("Open in New Instance")),
    ])?;
    view.submenu(split, w!("Split and New Wi&ndow"))?;
    let panels = Menu::new(crate::dark_mode::create_popup_menu())?;
    panels.commands(&[
        (document_list::DOCUMENT_LIST, w!("&Document List")),
        (document_map::DOCUMENT_MAP, w!("Document &Map")),
    ])?;
    let projects_menu = Menu::new(crate::dark_mode::create_popup_menu())?;
    for index in 0..projects::PANEL_COUNT {
        projects_menu.append(
            MF_STRING,
            usize::from(projects::FIRST_PANEL) + index,
            wide(tr(&format!("Project Panel {}", index + 1)).as_ref()).as_ptr(),
        )?;
    }
    panels.append(
        MF_POPUP,
        projects_menu.0 as usize,
        subtitle("view-project", "&Project Panels").as_ptr(),
    )?;
    projects_menu.transfer();
    panels.separator()?;
    panels.commands(&[
        (FOCUS_OPEN_EDITORS, w!("Focus Open Editors")),
        (function_list::FOCUS_COMMAND, w!("Focus Function List")),
    ])?;
    view.submenu(panels, w!("&Panels"))?;
    let workspace = Menu::new(crate::dark_mode::create_popup_menu())?;
    workspace.commands(&[
        (TOGGLE_WORKSPACE, w!("Folder as &Workspace")),
        (REFRESH_WORKSPACE, w!("Refresh Workspace")),
        (REMOVE_WORKSPACE_ROOT, w!("Remove Selected Workspace Root")),
        (
            REVEAL_WORKSPACE_FILE,
            w!("Reveal Current File in Workspace"),
        ),
    ])?;
    view.submenu(workspace, w!("Wor&kspace"))?;
    let folds = Menu::new(crate::dark_mode::create_popup_menu())?;
    folds.commands(&[
        (folding::FOLD_ALL, w!("Fold All\tAlt+0")),
        (folding::UNFOLD_ALL, w!("Unfold All\tAlt+Shift+0")),
        (folding::FOLD_CURRENT, w!("Fold Current Level\tCtrl+Alt+F")),
        (
            folding::UNFOLD_CURRENT,
            w!("Unfold Current Level\tCtrl+Alt+Shift+F"),
        ),
    ])?;
    for (base, label, shortcut) in [
        (folding::FOLD_FIRST_LEVEL, w!("Fold Level"), "Alt"),
        (folding::UNFOLD_FIRST_LEVEL, w!("Unfold Level"), "Alt+Shift"),
    ] {
        let levels = Menu::new(crate::dark_mode::create_popup_menu())?;
        for offset in 0..folding::FOLD_LEVEL_COUNT {
            let level = offset + 1;
            levels.append(
                MF_STRING,
                (base + offset).into(),
                wide(format!("Level {level}\t{shortcut}+{level}")).as_ptr(),
            )?;
        }
        folds.append(MF_POPUP, levels.0 as usize, label)?;
        levels.transfer();
    }
    view.submenu(folds, w!("Code &Folding"))?;
    view.separator()?;
    let symbols = Menu::new(crate::dark_mode::create_popup_menu())?;
    symbols.commands(&[
        (
            view_settings::SHOW_ALL_CHARACTERS,
            w!("Show All Characters"),
        ),
        (view_settings::SHOW_WHITESPACE, w!("Show Spaces and Tabs")),
        (view_settings::SHOW_END_OF_LINE, w!("Show End of Line")),
        (
            view_settings::SHOW_NONPRINTING,
            w!("Show Non-Printing Characters"),
        ),
        (
            view_settings::SHOW_CONTROL_CHARACTERS,
            w!("Show Control Characters and Unicode EOL"),
        ),
        (
            view_settings::SHOW_INDENT_GUIDES,
            w!("Show Indentation Guides"),
        ),
        (view_settings::SHOW_WRAP_MARKERS, w!("Show Wrap Markers")),
    ])?;
    view.submenu(symbols, subtitle("view-showSymbol", "Show S&ymbol").as_ptr())?;
    let zoom = Menu::new(crate::dark_mode::create_popup_menu())?;
    zoom.commands(&[
        (ZOOM_IN, w!("Zoom In")),
        (ZOOM_OUT, w!("Zoom Out")),
        (RESTORE_ZOOM, w!("Restore Default Zoom")),
        (SYNC_ZOOM, w!("Synchronize Zoom between Views")),
    ])?;
    view.submenu(zoom, subtitle("view-zoom", "&Zoom").as_ptr())?;
    let themes = Menu::new(crate::dark_mode::create_popup_menu())?;
    for (index, (name, _)) in Theme::bundled().enumerate() {
        themes.append(
            MF_STRING,
            usize::from(FIRST_THEME) + index,
            wide(name).as_ptr(),
        )?;
    }
    themes.append(MF_SEPARATOR, 0, null())?;
    themes.append(MF_STRING, LOAD_THEME.into(), w!("&Load Theme XML..."))?;
    view.submenu(themes, w!("&Editor Theme"))?;
    view.separator()?;
    let screen = Menu::new(crate::dark_mode::create_popup_menu())?;
    screen.commands(&[
        (view_mode::FULL_SCREEN, w!("Full Screen\tF11")),
        (view_mode::POST_IT, w!("Post-It\tF12")),
        (view_mode::DISTRACTION_FREE, w!("Distraction Free Mode")),
        (TOGGLE_ALWAYS_ON_TOP, w!("Always on Top")),
    ])?;
    view.submenu(screen, w!("Sc&reen Mode"))?;
    let elements = Menu::new(crate::dark_mode::create_popup_menu())?;
    elements.commands(&[
        (TOGGLE_TAB_BARS, w!("Show or Hide Tab Bars")),
        (TOGGLE_STATUS_BAR, w!("Show or Hide Status Bar")),
        (TOGGLE_TOOLBAR, w!("Show or Hide Activity Bar")),
        (TOGGLE_MENU_BAR, w!("Show or Hide Menu Button")),
    ])?;
    let toolbar_icons = Menu::new(crate::dark_mode::create_popup_menu())?;
    for (index, label) in [
        w!("Small Outlined Icons"),
        w!("Large Outlined Icons"),
        w!("Small Bold Icons"),
        w!("Large Bold Icons"),
        w!("Standard Icons"),
    ]
    .into_iter()
    .enumerate()
    {
        toolbar_icons.append(MF_STRING, usize::from(TOOLBAR_ICONS_FIRST) + index, label)?;
    }
    elements.append(MF_POPUP, toolbar_icons.0 as usize, w!("Toolbar Icons"))?;
    toolbar_icons.transfer();
    view.submenu(elements, w!("&Bars and Buttons"))?;
    let document = Menu::new(crate::dark_mode::create_popup_menu())?;
    document.commands(&[
        (document_info::SUMMARY, w!("Document Summary...")),
        (TOGGLE_MONITORING, w!("Monitor Current File")),
    ])?;
    let browsers = Menu::new(crate::dark_mode::create_popup_menu())?;
    browsers.append(MF_STRING, file_ops::DEFAULT_BROWSER.into(), w!("Default Browser"))?;
    for &(id, name, _) in file_ops::BROWSERS {
        browsers.append(MF_STRING, id.into(), wide(name).as_ptr())?;
    }
    document.submenu(browsers, w!("View Current File in Browser"))?;
    document.separator()?;
    document.commands(&[
        (
            crate::text_direction::RTL,
            w!("Right-to-Left Text Direction"),
        ),
        (
            crate::text_direction::LTR,
            w!("Left-to-Right Text Direction"),
        ),
    ])?;
    view.submenu(document, w!("D&ocument Tools"))?;
    bar.submenu(view, title("view", "&View").as_ptr())?;

    let encoding = Menu::new(crate::dark_mode::create_popup_menu())?;
    for (base, label) in [
        (CONVERT_ENCODING, w!("&Convert to")),
        (REOPEN_ENCODING, w!("&Reopen as")),
    ] {
        let submenu = Menu::new(crate::dark_mode::create_popup_menu())?;
        for (index, format) in ENCODINGS.iter().enumerate() {
            if format.code_page().is_some() {
                continue;
            }
            submenu.append(
                MF_STRING,
                usize::from(base) + index,
                wide(format.label()).as_ptr(),
            )?;
        }
        let (ansi, code_page) = if base == CONVERT_ENCODING {
            (45009, CONVERT_CODE_PAGE)
        } else {
            (45004, REOPEN_CODE_PAGE)
        };
        submenu.append(MF_STRING, ansi, w!("ANSI (Windows system code page)"))?;
        let character_sets = Menu::new(crate::dark_mode::create_popup_menu())?;
        for pages in document::CODE_PAGES.chunk_by(|a, b| a.group == b.group) {
            let group = Menu::new(crate::dark_mode::create_popup_menu())?;
            for page in pages {
                group.append(
                    MF_STRING,
                    usize::from(code_page + page.original_offset),
                    wide(
                        locale
                            .command_label(REOPEN_CODE_PAGE + page.original_offset)
                            .unwrap_or(page.label),
                    )
                    .as_ptr(),
                )?;
            }
            character_sets.append(MF_POPUP, group.0 as usize, wide(pages[0].group).as_ptr())?;
            group.transfer();
        }
        submenu.append(
            MF_POPUP,
            character_sets.0 as usize,
            subtitle("encoding-characterSets", "Character Sets").as_ptr(),
        )?;
        character_sets.transfer();
        encoding.append(MF_POPUP, submenu.0 as usize, label)?;
        submenu.transfer();
    }
    let endings = Menu::new(crate::dark_mode::create_popup_menu())?;
    for (id, label) in [
        (EOL_CRLF, w!("Windows (CRLF)")),
        (EOL_LF, w!("Unix (LF)")),
        (EOL_CR, w!("Classic Mac (CR)")),
    ] {
        endings.append(MF_STRING, id.into(), label)?;
    }
    encoding.append(MF_POPUP, endings.0 as usize, w!("Line &Endings"))?;
    endings.transfer();
    bar.append(
        MF_POPUP,
        encoding.0 as usize,
        title("encoding", "E&ncoding").as_ptr(),
    )?;
    encoding.transfer();

    let (language, user_language_menu) = build_language_menu(locale, language_settings)?;
    bar.append(
        MF_POPUP,
        language.0 as usize,
        title("language", "&Language").as_ptr(),
    )?;
    language.transfer();
    let tools = Menu::new(crate::dark_mode::create_popup_menu())?;
    let comparison = Menu::new(crate::dark_mode::create_popup_menu())?;
    comparison.append(
        MF_STRING,
        compare::FIRST.into(),
        w!("Set as &First to Compare"),
    )?;
    comparison.append(MF_SEPARATOR, 0, null())?;
    for (command, _, _, name) in compare::ALGORITHMS {
        comparison.append(MF_STRING, command.into(), name)?;
    }
    comparison.append(MF_SEPARATOR, 0, null())?;
    for (command, label) in [
        (compare::PREVIOUS, w!("P&revious Difference")),
        (compare::NEXT, w!("&Next Difference")),
        (compare::CLEAR, w!("&Clear Comparison")),
    ] {
        comparison.append(MF_STRING, command.into(), label)?;
    }
    tools.append(MF_POPUP, comparison.0 as usize, w!("&Compare"))?;
    comparison.transfer();
    for (base, name, key) in hash_tools::MENUS {
        let algorithm = Menu::new(crate::dark_mode::create_popup_menu())?;
        for (offset, label) in [
            w!("Generate from Text..."),
            w!("Generate from Files..."),
            w!("Hash Selection to Clipboard"),
        ]
        .into_iter()
        .enumerate()
        {
            algorithm.append(MF_STRING, usize::from(base) + offset, label)?;
        }
        tools.append(MF_POPUP, algorithm.0 as usize, subtitle(key, name).as_ptr())?;
        algorithm.transfer();
    }
    bar.append(
        MF_POPUP,
        tools.0 as usize,
        title("tools", "&Tools").as_ptr(),
    )?;
    tools.transfer();
    let macro_menu = Menu::new(crate::dark_mode::create_popup_menu())?;
    for (id, name) in [
        (macros::START_RECORDING, w!("&Start Recording")),
        (macros::STOP_RECORDING, w!("S&top Recording")),
        (macros::PLAY, w!("&Play Recorded Macro")),
        (macros::PLAY_MULTIPLE, w!("Run Macro &Multiple Times...")),
        (macros::SAVE_NAMED, w!("&Save Recorded Macro...")),
        (macros::PLAY_NAMED, w!("Play &Saved Macro...")),
        (macros::EDIT_SHORTCUT, w!("Saved Macro Shortcuts...")),
    ] {
        macro_menu.append(MF_STRING, id.into(), name)?;
    }
    bar.append(
        MF_POPUP,
        macro_menu.0 as usize,
        title("macro", "&Macro").as_ptr(),
    )?;
    macro_menu.transfer();
    let settings = Menu::new(crate::dark_mode::create_popup_menu())?;
    settings.commands(&[
        (preferences::COMMAND, w!("&Preferences...")),
        (shortcut_mapper::SHORTCUT_MAPPER, w!("Shortcut &Mapper...")),
        (style_configurator::COMMAND, w!("Style &Configurator...")),
        (UI_LANGUAGE, w!("Menu &Language...")),
    ])?;
    settings.separator()?;
    let appearance = Menu::new(crate::dark_mode::create_popup_menu())?;
    for (offset, label) in [w!("Light"), w!("Dark"), w!("Follow Windows")]
        .into_iter()
        .enumerate()
    {
        appearance.append(
            MF_STRING,
            usize::from(editor_settings::APPEARANCE_FIRST) + offset,
            label,
        )?;
    }
    settings.append(MF_POPUP, appearance.0 as usize, w!("Appearance"))?;
    appearance.transfer();
    let typing = Menu::new(crate::dark_mode::create_popup_menu())?;
    typing.commands(&[
        (editor_settings::TAB_WIDTH, w!("Tab &Width...")),
        (
            editor_settings::INSERT_SPACES,
            w!("Insert Spaces Instead of Tabs"),
        ),
    ])?;
    let indent = Menu::new(crate::dark_mode::create_popup_menu())?;
    indent.commands(&[
        (editor_settings::AUTO_INDENT_OFF, w!("Off")),
        (editor_settings::AUTO_INDENT_BASIC, w!("Basic")),
        (editor_settings::AUTO_INDENT_ADVANCED, w!("Advanced")),
    ])?;
    typing.submenu(indent, w!("Automatic &Indentation"))?;
    typing.separator()?;
    typing.commands(&[(
        editor_settings::AUTOMATIC_COMPLETION,
        w!("Automatic Completion"),
    )])?;
    settings.submenu(typing, w!("&Indentation and Completion"))?;
    settings.separator()?;
    settings.commands(&[(EXPORT_SHORTCUTS, w!("Export Shortcuts XML…"))])?;
    bar.submenu(settings, title("settings", "Settin&gs").as_ptr())?;
    let run = Menu::new(crate::dark_mode::create_popup_menu())?;
    run.append(MF_STRING, run_commands::RUN.into(), w!("&Run...\tF5"))?;
    run.append(
        MF_STRING,
        run_commands::VALIDATE_SHORTCUTS.into(),
        w!("&Validate shortcuts.xml"),
    )?;
    run.append(MF_SEPARATOR, 0, null())?;
    let run_menu = run.0;
    bar.append(MF_POPUP, run_menu as usize, title("run", "&Run").as_ptr())?;
    run.transfer();
    let windows = Menu::new(crate::dark_mode::create_popup_menu())?;
    let sort = Menu::new(crate::dark_mode::create_popup_menu())?;
    for (offset, label) in window_manager::SORT_LABELS.into_iter().enumerate() {
        sort.append(
            MF_STRING,
            usize::from(window_manager::SORT_FIRST) + offset,
            wide(label).as_ptr(),
        )?;
    }
    windows.append(
        MF_POPUP,
        sort.0 as usize,
        subtitle("window-sortby", "Sort By").as_ptr(),
    )?;
    sort.transfer();
    windows.append(MF_STRING, window_manager::COMMAND.into(), w!("&Windows..."))?;
    windows.append(MF_SEPARATOR, 0, null())?;
    let window_menu = windows.0;
    bar.append(
        MF_POPUP,
        window_menu as usize,
        title("Window", "&Window").as_ptr(),
    )?;
    windows.transfer();
    append_more_settings(&bar)?;
    crate::command_finder::remember(bar.0);
    if locale.id != "english" {
        localization::apply_commands(bar.0, locale, |id| legacy_command(id as LPARAM))?;
        localization::set_direction(bar.0, locale.rtl)?;
    }
    translate_menu(bar.0);
    Ok((bar, user_language_menu, recent_menu, run_menu, window_menu))
}

fn install_plugin_menu(
    window: HWND,
    menu: HMENU,
    plugins: &Plugins,
    locale: &Locale,
) -> io::Result<HMENU> {
    let group = Menu::new(crate::dark_mode::create_popup_menu())?;
    for (name, items) in plugins.menus() {
        let submenu = Menu::new(crate::dark_mode::create_popup_menu())?;
        for item in items {
            match item {
                MenuItem::Separator => submenu.append(MF_SEPARATOR, 0, null())?,
                MenuItem::Command { id, label, checked } => submenu.append(
                    MF_STRING | if *checked { MF_CHECKED } else { 0 },
                    (*id).into(),
                    label.as_ptr(),
                )?,
            }
        }
        group.append(MF_POPUP, submenu.0 as usize, name.as_ptr())?;
        submenu.transfer();
    }
    if unsafe { GetMenuItemCount(group.0) } > 0 {
        group.append(MF_SEPARATOR, 0, null())?;
    }
    let admin = wide(
        locale
            .command_label(plugin_admin::COMMAND)
            .unwrap_or("Plugins Admin…"),
    );
    group.append(MF_STRING, plugin_admin::COMMAND.into(), admin.as_ptr())?;
    let handle = group.0;
    let title = wide(locale.main_label("Plugins").unwrap_or("&Plugins"));
    if unsafe { AppendMenuW(menu, MF_POPUP, handle as usize, title.as_ptr()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    group.transfer();
    if locale.rtl {
        localization::set_direction(menu, true)?;
    }
    unsafe { DrawMenuBar(window) };
    Ok(handle)
}

fn install_help_menu(menu: HMENU, locale: &Locale) -> io::Result<()> {
    let help = Menu::new(crate::dark_mode::create_popup_menu())?;
    help.commands(&[(
        crate::command_finder::COMMAND,
        w!("&Find Command...\tCtrl+Shift+P"),
    )])?;
    help.separator()?;
    for (command, fallback) in [
        (app_info::ARGUMENTS, "Command Line Arguments…"),
        (app_info::DEBUG, "Debug Info…"),
        (updater::COMMAND, "Update NoteX"),
        (app_info::ABOUT, "About NoteX"),
    ] {
        let label = wide(locale.command_label(command).unwrap_or(fallback));
        help.append(MF_STRING, command.into(), label.as_ptr())?;
    }
    let name = wide(
        locale
            .main_label("help")
            .unwrap_or("&Help"),
    );
    if unsafe { AppendMenuW(menu, MF_POPUP, help.0 as usize, name.as_ptr()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    crate::command_finder::remember(help.0);
    translate_menu(menu);
    help.transfer();
    if locale.rtl {
        localization::set_direction(menu, true)?;
    }
    Ok(())
}

fn file_dialog(owner: HWND, save: bool, initial: Option<&Path>) -> io::Result<Vec<PathBuf>> {
    file_dialog_with_title(owner, save, initial, null())
}

pub(crate) fn file_dialog_with_title(
    owner: HWND,
    save: bool,
    initial: Option<&Path>,
    title: *const u16,
) -> io::Result<Vec<PathBuf>> {
    let mut filename = vec![0; 32_768];
    if let Some(name) = initial.and_then(Path::file_name) {
        for (slot, unit) in filename.iter_mut().take(32_767).zip(name.encode_wide()) {
            *slot = unit;
        }
    }
    let initial_dir = initial
        .and_then(Path::parent)
        .filter(|path| !path.as_os_str().is_empty())
        .map(|path| wide(path.as_os_str()));
    let filter = crate::ui_text::file_filter("All files (*.*)\0*.*\0");
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: filter.as_ptr(),
        nFilterIndex: 1,
        lpstrFile: filename.as_mut_ptr(),
        nMaxFile: filename.len() as u32,
        lpstrInitialDir: initial_dir.as_ref().map_or(null(), |path| path.as_ptr()),
        lpstrTitle: tr_w(title),
        Flags: OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | if save {
                OFN_OVERWRITEPROMPT
            } else {
                OFN_FILEMUSTEXIST | OFN_ALLOWMULTISELECT
            },
        ..Default::default()
    };
    let chosen = unsafe {
        if save {
            GetSaveFileNameW(&mut dialog)
        } else {
            GetOpenFileNameW(&mut dialog)
        }
    };
    if chosen == 0 {
        let code = unsafe { CommDlgExtendedError() };
        return if code == 0 {
            Ok(Vec::new())
        } else {
            Err(io::Error::other(format!("File dialog error (0x{code:X})")))
        };
    }
    let mut components = filename
        .split(|&unit| unit == 0)
        .take_while(|part| !part.is_empty());
    let Some(first) = components.next() else {
        return Ok(Vec::new());
    };
    let first = PathBuf::from(OsString::from_wide(first));
    if save {
        return Ok(vec![first]);
    }
    let paths: Vec<_> = components
        .map(|component| first.join(OsString::from_wide(component)))
        .collect();
    Ok(if paths.is_empty() { vec![first] } else { paths })
}

fn drop_paths(drop: HDROP) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let count = unsafe { DragQueryFileW(drop, u32::MAX, null_mut(), 0) };
    for index in 0..count {
        let size = unsafe { DragQueryFileW(drop, index, null_mut(), 0) };
        let mut name = vec![0; size as usize + 1];
        let used = unsafe { DragQueryFileW(drop, index, name.as_mut_ptr(), size + 1) };
        if used != 0 {
            paths.push(PathBuf::from(OsString::from_wide(&name[..used as usize])));
        }
    }
    unsafe { DragFinish(drop) };
    paths
}

unsafe fn show_child(window: HWND, show: bool) {
    unsafe {
        if (GetWindowLongW(window, GWL_STYLE) as u32 & WS_VISIBLE != 0) != show {
            ShowWindow(window, if show { SW_SHOWNA } else { SW_HIDE });
        }
    }
}

fn wide(value: impl AsRef<OsStr>) -> Vec<u16> {
    value.as_ref().encode_wide().chain([0]).collect()
}

pub fn show_error(owner: HWND, context: &str, error: &io::Error) {
    let error = error.to_string();
    let text = wide(format!("{}.\n\n{}", tr(context), tr(&error)));
    unsafe { crate::confirmation::message_box(owner, text.as_ptr(), APP_NAME_W, MB_OK | MB_ICONERROR) };
}

#[cfg(test)]
mod menu_language_tests {
    use super::*;

    fn labels(menu: HMENU, path: &str, found: &mut Vec<String>) {
        for position in 0..unsafe { GetMenuItemCount(menu) } {
            let mut text = [0u16; 512];
            let length = unsafe { GetMenuStringW(menu, position as u32, text.as_mut_ptr(), 512, MF_BYPOSITION) };
            let text = String::from_utf16_lossy(&text[..length.max(0) as usize]);
            let submenu = unsafe { GetSubMenu(menu, position) };
            if !text.is_empty() {
                found.push(format!("{path}{text}"));
            }
            if !submenu.is_null() {
                labels(submenu, &format!("{path}{text} > "), found);
            }
        }
    }

    #[test]
    fn the_title_menus_stay_short_and_leave_out_the_settings_of_preferences() {
        let locale = localization::find("english").unwrap();
        let (bar, ..) = build_menu(locale, Settings::default().language_menu).unwrap();
        install_help_menu(bar.0, locale).unwrap();
        let mut hidden = Vec::new();
        for position in 0..unsafe { GetMenuItemCount(bar.0) } {
            let menu = unsafe { GetSubMenu(bar.0, position) };
            if !workbench::is_shown_menu(bar.0, position) {
                hidden.push(menu);
                continue;
            }
            let commands = (0..unsafe { GetMenuItemCount(menu) })
                // A separator has no ID.
                .filter(|&at| unsafe { GetMenuItemID(menu, at) } != 0)
                .count();
            // One line for each letter of the language names.
            assert!(commands <= 18 || position == LANGUAGE_MENU_POSITION as i32, "menu {position}: {commands}");
        }
        assert_eq!(hidden.len(), 1);
        for command in [editor_settings::VIRTUAL_SPACE, BACKUP_ADJACENT, editor_settings::PAIR_TAGS] {
            assert!(!menu_containing_item(hidden[0], command).is_null());
        }
    }

    #[test]
    fn the_korean_menu_is_in_korean() {
        crate::ui_text::use_korean(true);
        let locale = localization::find("korean").unwrap();
        let settings = Settings::default().language_menu;
        let (bar, ..) = build_menu(locale, settings).unwrap();
        install_help_menu(bar.0, locale).unwrap();
        crate::ui_text::use_korean(false);
        let mut found = Vec::new();
        labels(bar.0, "", &mut found);
        // Names of encodings, languages, themes, hashes and browsers are the same in Korean.
        // "CMD" is a program name as well.
        let named = [" > CMD", "인코딩(&N) > ", "언어(&L) > ", "편집기 테마(&E) > ", "브라우저로 현재 파일 보기 > "];
        let english: Vec<_> = found
            .iter()
            .filter(|label| !label.rsplit(" > ").next().unwrap().contains(|ch| ('가'..='힣').contains(&ch)))
            .filter(|label| !named.iter().any(|menu| label.contains(menu)))
            .filter(|label| !label.ends_with(|ch: char| ch.is_ascii_digit()))
            .collect();
        assert!(english.is_empty(), "{english:#?}");
    }
}
