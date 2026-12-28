use std::{
    cell::RefCell,
    io,
    os::windows::ffi::OsStrExt,
    ptr::null,
};

use windows_sys::{
    Win32::{
        Foundation::HWND,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::{
                BST_CHECKED, BST_UNCHECKED, EM_SETLIMITTEXT, NMHDR, TASKDIALOG_BUTTON, TASKDIALOGCONFIG,
                TCIF_TEXT, TCITEMW, TCM_GETCURSEL, TCM_INSERTITEMW, TCN_SELCHANGE,
                TDF_ALLOW_DIALOG_CANCELLATION, TDF_POSITION_RELATIVE_TO_WINDOW,
            },
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

use crate::{
    auto_indent::Mode as IndentMode,
    document::{CODE_PAGES, Encoding},
    editor::Editor,
    editor_settings::{HISTORY_MODES, LargeFiles, Newline, Settings as EditorSettings, URL_MODES},
    external_reload::{Policy, Scope},
    recovery_settings::{BackupMode, Settings as RecoverySettings},
    workspace::Workspace,
};

pub const COMMAND: u16 = 48011;

#[path = "large_file_dialog.rs"]
mod large_file_dialog;
#[path = "editor_display_dialog.rs"]
mod editor_display_dialog;
#[path = "preferences_extra.rs"]
pub mod extra;
#[path = "preferences_catalog.rs"]
mod catalog;
#[path = "preferences_files.rs"]
pub(crate) mod files;
#[path = "preferences_pages.rs"]
mod pages;

const PAGES: i32 = 1199;
const INDENT: i32 = 1200;
const TAB_WIDTH: i32 = 1201;
const INSERT_SPACES: i32 = 1202;
const COMPLETION: i32 = 1203;
const URLS: i32 = 1204;
const HISTORY: i32 = 1205;
const PAIR_PARENTHESES: i32 = 1206;
const PAIR_BRACKETS: i32 = 1207;
const PAIR_BRACES: i32 = 1208;
const PAIR_SINGLE_QUOTES: i32 = 1209;
const PAIR_DOUBLE_QUOTES: i32 = 1210;
const PAIR_TAGS: i32 = 1211;
const CUSTOM: [i32; 3] = [1212, 1213, 1214];
const REMEMBER_SESSION: i32 = 1215;
const SNAPSHOT: i32 = 1216;
const INTERVAL: i32 = 1217;
const BACKUP_MODE: i32 = 1218;
const BACKUP_FOLDER: i32 = 1219;
const PICK_BACKUP_FOLDER: i32 = 1220;
const RESET_BACKUP_FOLDER: i32 = 1221;
const NEW_EOL: i32 = 1222;
const NEW_ENCODING: i32 = 1223;
const NEW_LANGUAGE: i32 = 1224;
const HIDE_TAB_BARS: i32 = 1225;
const EXTERNAL_SCOPE: i32 = 1226;
const EXTERNAL_AUTO: i32 = 1227;
const EXTERNAL_END: i32 = 1228;
const KEEP_UNAVAILABLE: i32 = 1229;
const FIRST_LINE_TAB_NAME: i32 = 1230;
const ADD_DOCUMENT_ON_STARTUP: i32 = 1231;
const OPEN_ASCII_AS_UTF8: i32 = 1232;
const DRAG_TABS: i32 = 1233;
const DOUBLE_CLICK_CLOSES_TAB: i32 = 1234;
const QUIT_ON_EMPTY: i32 = 1235;
const TAB_LABEL_LIMIT: i32 = 1236;
const LARGE_FILES: i32 = 1237;
const SAVE_ALL_CONFIRM: i32 = 1238;
const DETECT_ENCODING: i32 = 1239;
const BACKSPACE_UNINDENT: i32 = 1240;
const COMPLETION_MODE: i32 = 1241;
const COMPLETION_TRIGGER: i32 = 1242;
const COMPLETION_NUMBERS: i32 = 1243;
const COMPLETION_ENTER: i32 = 1244;
const COMPLETION_TAB: i32 = 1245;
const COMPLETION_BRIEF: i32 = 1246;
const COMPLETION_TIPS: i32 = 1247;
const SQL_BACKSLASH_ESCAPES: i32 = 1248;
const DROP_FOLDER_OPEN_FILES: i32 = 1249;
const EDITOR_DISPLAY: i32 = 1250;
const ALL_CATEGORIES: i32 = 1251;
/// In the order of the rail, see `workbench::RailIcons::flags`.
const RAIL_ICONS: [i32; 9] = [1252, 1253, 1254, 1255, 1256, 1257, 1258, 1259, 1260];

const INDENT_MODES: [IndentMode; 3] = [IndentMode::None, IndentMode::Basic, IndentMode::Advanced];
const BACKUP_MODES: [BackupMode; 3] = [BackupMode::None, BackupMode::Simple, BackupMode::Verbose];
const NEWLINES: [Newline; 3] = [Newline::CrLf, Newline::Lf, Newline::Cr];
const EXTERNAL_SCOPES: [Scope; 3] = [Scope::Disabled, Scope::Current, Scope::All];
// SetTimer accepts intervals up to USER_TIMER_MAXIMUM milliseconds.
const MAX_INTERVAL_SECONDS: u32 = 0x7fff_ffff / 1000;

pub struct Changes {
    pub editor: EditorSettings,
    pub recovery: RecoverySettings,
    pub default_udl: Option<String>,
    pub supplemental: Option<files::Files>,
    pub open_style_configurator:bool,
}

impl Changes {
    /// Call after preparing the new recovery session, before changing live views.
    pub fn commit(&self, previous: EditorSettings, recovery: &RecoverySettings, old_udl: Option<&str>) -> io::Result<()> {
        let new_udl=self.default_udl.as_deref();
        let editor_changed=self.editor!=previous||old_udl!=new_udl;
        let recovery_changed=self.recovery!=*recovery;
        if editor_changed {self.editor.save_preferences(previous,Some((old_udl,new_udl)))?;}
        let result=(||{if recovery_changed {self.recovery.save(recovery)?;}
if let Some(files)=&self.supplemental {files.save()?;}Ok(())})();
        if let Err(error)=result {
            let mut failures=Vec::new();
            if recovery_changed && RecoverySettings::load().ok().as_ref()==Some(&self.recovery)
                && let Err(restore)=recovery.save(&self.recovery){failures.push(restore.to_string());}
            if editor_changed&& let Err(restore)=previous.save_preferences(self.editor,Some((new_udl,old_udl))){failures.push(restore.to_string());}
            return if failures.is_empty(){Err(error)}else{Err(io::Error::other(format!("{error}. Could not restore Preferences: {}",failures.join("; "))))};
        }
        Ok(())
    }
    pub fn locale(&self)->Option<&'static crate::localization::Locale>{self.supplemental.as_ref()?.locale()}
}

pub fn confirm_save_all(owner: HWND) -> io::Result<i32> {
    let buttons = [
        TASKDIALOG_BUTTON {
            nButtonID: IDYES,
            pszButtonText: w!("&Yes"),
        },
        TASKDIALOG_BUTTON {
            nButtonID: IDNO,
            pszButtonText: w!("&No"),
        },
        TASKDIALOG_BUTTON {
            nButtonID: IDRETRY,
            pszButtonText: w!("&Always Yes"),
        },
    ];
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        hwndParent: owner,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_POSITION_RELATIVE_TO_WINDOW,
        pszWindowTitle: w!("Save All"),
        pszMainInstruction: w!("Save all modified documents?"),
        pszContent: w!(
            "Choose Always Yes to turn off this confirmation. You can turn it back on in Preferences."
        ),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        nDefaultButton: IDNO,
        ..Default::default()
    };
    show_confirmation(&config)
}

pub fn confirm_close_documents(owner: HWND, prompt: &str) -> io::Result<i32> {
    let prompt = wide(prompt);
    let buttons = [
        TASKDIALOG_BUTTON {
            nButtonID: IDYES,
            pszButtonText: w!("&Yes"),
        },
        TASKDIALOG_BUTTON {
            nButtonID: IDNO,
            pszButtonText: w!("&No"),
        },
        TASKDIALOG_BUTTON {
            nButtonID: IDRETRY,
            pszButtonText: w!("Yes to &All"),
        },
        TASKDIALOG_BUTTON {
            nButtonID: IDIGNORE,
            pszButtonText: w!("No to A&ll"),
        },
        TASKDIALOG_BUTTON {
            nButtonID: IDCANCEL,
            pszButtonText: w!("&Cancel"),
        },
    ];
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        hwndParent: owner,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_POSITION_RELATIVE_TO_WINDOW,
        pszWindowTitle: w!("Save Changes"),
        pszMainInstruction: prompt.as_ptr(),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        nDefaultButton: IDYES,
        ..Default::default()
    };
    show_confirmation(&config)
}

fn show_confirmation(config: &TASKDIALOGCONFIG) -> io::Result<i32> {
    crate::confirmation::show(config)
}

struct Dialog<'a> {
    editor: EditorSettings,
    original_editor: EditorSettings,
    languages: Vec<(i16, &'a str)>,
    default_udl: Option<String>,
    original_default_udl: Option<&'a str>,
    locale: &'static crate::localization::Locale,
    pending_large_files: Option<LargeFiles>,
    pending_view_options: Option<crate::view_settings::Options>,
    recovery: RecoverySettings,
    original_recovery: &'a RecoverySettings,
    result: Option<Changes>,
    supplemental: Option<pages::Draft>,
}

pub fn show(
    owner: HWND,
    editor: EditorSettings,
    recovery: &RecoverySettings,
    languages: &[crate::editor::UserLanguage],
    default_udl: Option<&str>,
    locale: &'static crate::localization::Locale,
) -> io::Result<Option<Changes>> {
    let dialog = RefCell::new(Dialog {
        editor,
        original_editor: editor,
        languages: language_choices(languages),
        default_udl: default_udl.map(str::to_owned),
        original_default_udl: default_udl,
        locale,
        pending_large_files: None,
        pending_view_options: None,
        recovery: recovery.clone(),
        original_recovery: recovery,
        result: None,
        supplemental: None,
    });
    let template = dialog_template(locale);
    let result = unsafe {
        DialogBoxIndirectParamW(
            GetModuleHandleW(null()),
            template.as_ptr().cast(),
            owner,
            Some(dialog_proc),
            (&raw const dialog) as isize,
        )
    };
    if result == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(dialog.into_inner().result)
}

impl Dialog<'_> {
    fn initialize(&self, window: HWND) {
        for id in [INDENT, URLS, HISTORY, BACKUP_MODE, NEW_EOL, NEW_ENCODING, NEW_LANGUAGE, COMPLETION_MODE] {
            send(window, id, CB_RESETCONTENT, 0, 0);
        }
        let translate = |id, fallback| self.locale.preference_label(id, fallback);
        let indent = [
            translate(7162, "Off"),
            translate(7163, "Basic"),
            translate(7164, "Advanced"),
        ];
        let eol = [
            translate(6402, "Windows (CR LF)"),
            translate(6403, "Unix (LF)"),
            translate(6404, "Macintosh (CR)"),
        ];
        for (id, names, index) in [
            (
                INDENT,
                &indent[..],
                selected(&INDENT_MODES, self.editor.indent_mode),
            ),
            (
                URLS,
                &[
                    "Off",
                    "Plain",
                    "Underlined",
                    "Boxed",
                    "Underlined and boxed",
                ],
                selected(&URL_MODES, self.editor.url_mode),
            ),
            (
                HISTORY,
                &["Off", "Margin", "Indicators", "Margin and indicators"],
                selected(&HISTORY_MODES, self.editor.change_history),
            ),
            (
                BACKUP_MODE,
                &["None", "Simple", "Timestamped"],
                selected(&BACKUP_MODES, self.recovery.backup_mode),
            ),
            (
                NEW_EOL,
                &eol,
                selected(&NEWLINES, self.editor.new_document.newline),
            ),
            (
                EXTERNAL_SCOPE,
                &["Off", "Current files", "All open files"],
                selected(&EXTERNAL_SCOPES, self.editor.external_reload.scope),
            ),
        ] {
            for name in names {
                let value = wide(&crate::ui_text::tr(name));
                send(window, id, CB_ADDSTRING, 0, value.as_ptr() as isize);
            }
            send(window, id, CB_SETCURSEL, index, 0);
        }
        let default = self.editor.new_document;
        let encodings = encoding_choices();
        add_choices(
            window,
            NEW_ENCODING,
            encodings.iter().map(|encoding| encoding.label()),
        );
        let encoding = encodings
            .iter()
            .position(|&encoding| encoding == default.encoding)
            .unwrap_or_default();
        send(window, NEW_ENCODING, CB_SETCURSEL, encoding, 0);
        add_choices(
            window,
            NEW_LANGUAGE,
            self.languages.iter().map(|&(_, label)| label),
        );
        let language = self
            .languages
            .iter()
            .position(|&(id, label)| {
                id == default.language_id && (id != UDL_ID || self.default_udl.as_deref() == Some(label))
            })
            .unwrap_or_default();
        send(window, NEW_LANGUAGE, CB_SETCURSEL, language, 0);
        let completion = self.editor.completion;
        add_choices(
            window,
            COMPLETION_MODE,
            [
                translate(6809, "Language"),
                translate(6810, "Document words"),
                translate(6816, "Both"),
            ]
            .into_iter(),
        );
        send(
            window,
            COMPLETION_MODE,
            CB_SETCURSEL,
            selected(
                &COMPLETION_MODES,
                completion
                    .mode
                    .unwrap_or(crate::completion::CompletionMode::Combined),
            ),
            0,
        );
        let pairs = self.editor.pairs;
        for (id, checked) in [
            (INSERT_SPACES, self.editor.insert_spaces),
            (BACKSPACE_UNINDENT, self.editor.backspace_unindent),
            (SQL_BACKSLASH_ESCAPES, self.editor.sql_backslash_escapes),
            (COMPLETION, self.editor.automatic_completion),
            (COMPLETION_NUMBERS, completion.ignore_numbers),
            (COMPLETION_ENTER, completion.accept_enter),
            (COMPLETION_TAB, completion.accept_tab),
            (COMPLETION_BRIEF, completion.brief),
            (COMPLETION_TIPS, completion.call_tips),
            (SAVE_ALL_CONFIRM, self.editor.save_all_confirm),
            (HIDE_TAB_BARS, self.editor.hide_tab_bars),
            (DRAG_TABS, self.editor.drag_tabs),
            (DOUBLE_CLICK_CLOSES_TAB, self.editor.double_click_closes_tab),
            (QUIT_ON_EMPTY, self.editor.quit_on_empty),
            (DROP_FOLDER_OPEN_FILES, self.editor.drop_folder_open_files),
            (FIRST_LINE_TAB_NAME, default.use_first_line_as_name),
            (ADD_DOCUMENT_ON_STARTUP, default.add_document_on_startup),
            (OPEN_ASCII_AS_UTF8, !default.open_ascii_as_ansi),
            (DETECT_ENCODING, self.editor.detect_encoding),
            (PAIR_PARENTHESES, pairs.parentheses),
            (PAIR_BRACKETS, pairs.brackets),
            (PAIR_BRACES, pairs.braces),
            (PAIR_SINGLE_QUOTES, pairs.single_quotes),
            (PAIR_DOUBLE_QUOTES, pairs.double_quotes),
            (PAIR_TAGS, pairs.tags),
            (REMEMBER_SESSION, self.recovery.remember_session),
            (KEEP_UNAVAILABLE, self.recovery.keep_unavailable),
            (SNAPSHOT, self.recovery.snapshot),
            (EXTERNAL_AUTO, self.editor.external_reload.automatic),
            (EXTERNAL_END, self.editor.external_reload.go_to_end),
        ]
        .into_iter()
        .chain(RAIL_ICONS.into_iter().zip(self.editor.rail_icons.flags()))
        {
            send(
                window,
                id,
                BM_SETCHECK,
                if checked { BST_CHECKED } else { BST_UNCHECKED } as usize,
                0,
            );
        }
        for (id, length, text) in [
            (TAB_WIDTH, 2, self.editor.tab_width.to_string()),
            (COMPLETION_TRIGGER, 1, completion.trigger_chars.to_string()),
            (TAB_LABEL_LIMIT, 3, self.editor.tab_label_limit.to_string()),
            (INTERVAL, 7, self.recovery.interval_seconds.to_string()),
        ] {
            send(window, id, EM_SETLIMITTEXT, length, 0);
            set_text(window, id, &wide(&text));
        }
        for (id, pair) in CUSTOM.into_iter().zip(pairs.custom) {
            let mut buffer = [0; 5];
            if let Some((open, close)) = pair {
                let start = open.encode_utf16(&mut buffer).len();
                close.encode_utf16(&mut buffer[start..]);
            }
            send(window, id, EM_SETLIMITTEXT, 4, 0);
            set_text(window, id, &buffer);
        }
        self.display_backup_folder(window);
    }

    fn display_backup_folder(&self, window: HWND) {
        let directory = self.recovery.backup_directory().map_or_else(
            || wide(&crate::ui_text::tr("Use the document's folder")),
            |path| path.as_os_str().encode_wide().chain([0]).collect(),
        );
        set_text(window, BACKUP_FOLDER, &directory);
    }

    fn accept(&mut self, window: HWND) -> io::Result<()> {
        let read = |id| checked(window, id);
        let mut editor = self.editor;
        if let Some(options) = self.pending_view_options {
            editor.view_options = options;
        }
        if let Some(policy) = self.pending_large_files {
            editor.large_files = policy;
        }
        editor.indent_mode = choice(window, INDENT, &INDENT_MODES)?;
        editor.tab_width = number(window, TAB_WIDTH, 32, "Tab width")? as u8;
        editor.insert_spaces = read(INSERT_SPACES);
        editor.backspace_unindent = read(BACKSPACE_UNINDENT);
        editor.sql_backslash_escapes = read(SQL_BACKSLASH_ESCAPES);
        editor.enable_completion(read(COMPLETION));
        let mode = choice(window, COMPLETION_MODE, &COMPLETION_MODES)?;
        editor.completion = crate::completion::Settings {
            mode: if !editor.automatic_completion
                && mode == crate::completion::CompletionMode::Combined
            {
                self.editor.completion.mode
            } else {
                Some(mode)
            },
            trigger_chars: number(window, COMPLETION_TRIGGER, 9, "Completion trigger length")?
                as u8,
            ignore_numbers: read(COMPLETION_NUMBERS),
            accept_enter: read(COMPLETION_ENTER),
            accept_tab: read(COMPLETION_TAB),
            brief: read(COMPLETION_BRIEF),
            call_tips: read(COMPLETION_TIPS),
        };
        editor.save_all_confirm = read(SAVE_ALL_CONFIRM);
        editor.hide_tab_bars = read(HIDE_TAB_BARS);
        editor.rail_icons = crate::workbench::RailIcons::from_flags(RAIL_ICONS.map(read));
        editor.drag_tabs = read(DRAG_TABS);
        editor.double_click_closes_tab = read(DOUBLE_CLICK_CLOSES_TAB);
        editor.quit_on_empty = read(QUIT_ON_EMPTY);
        editor.drop_folder_open_files = read(DROP_FOLDER_OPEN_FILES);
        let mut limit = [0; 4];
        editor.tab_label_limit =
            String::from_utf16_lossy(field_text(window, TAB_LABEL_LIMIT, &mut limit))
                .parse()
                .ok()
                .filter(|&limit| limit <= crate::tab_colors::MAX_LABEL_UNITS)
                .ok_or_else(|| invalid("Tab label limit must be between 0 and 257."))?;
        editor.url_mode = choice(window, URLS, &URL_MODES)?;
        editor.change_history = choice(window, HISTORY, &HISTORY_MODES)?;
        editor.new_document.newline = choice(window, NEW_EOL, &NEWLINES)?;
        editor.new_document.encoding = choice(window, NEW_ENCODING, &encoding_choices())?;
        let (language_id, language_name) = choice(window, NEW_LANGUAGE, &self.languages)?;
        editor.new_document.language_id = language_id;
        editor.new_document.use_first_line_as_name = read(FIRST_LINE_TAB_NAME);
        editor.new_document.add_document_on_startup = read(ADD_DOCUMENT_ON_STARTUP);
        editor.new_document.open_ascii_as_ansi = !read(OPEN_ASCII_AS_UTF8);
        editor.detect_encoding = read(DETECT_ENCODING);
        editor.external_reload = Policy {
            scope: choice(window, EXTERNAL_SCOPE, &EXTERNAL_SCOPES)?,
            automatic: read(EXTERNAL_AUTO),
            go_to_end: read(EXTERNAL_END),
        };
        editor.pairs.parentheses = read(PAIR_PARENTHESES);
        editor.pairs.brackets = read(PAIR_BRACKETS);
        editor.pairs.braces = read(PAIR_BRACES);
        editor.pairs.single_quotes = read(PAIR_SINGLE_QUOTES);
        editor.pairs.double_quotes = read(PAIR_DOUBLE_QUOTES);
        editor.pairs.tags = read(PAIR_TAGS);
        for (id, value) in CUSTOM.into_iter().zip(&mut editor.pairs.custom) {
            *value = custom_pair(window, id)?;
        }

        let mut recovery = self.recovery.clone();
        recovery.remember_session = read(REMEMBER_SESSION);
        recovery.keep_unavailable = read(KEEP_UNAVAILABLE);
        recovery.snapshot = read(SNAPSHOT);
        recovery.interval_seconds =
            number(window, INTERVAL, MAX_INTERVAL_SECONDS, "Snapshot interval")?;
        recovery.backup_mode = choice(window, BACKUP_MODE, &BACKUP_MODES)?;
        let default_udl = (language_id == UDL_ID).then_some(language_name);
        let open_style_configurator=self.supplemental.as_ref().is_some_and(|d|d.open_style_configurator);
        let supplemental=self.supplemental.as_ref().map(|draft|draft.files.clone()).filter(files::Files::changed);
        if editor != self.original_editor
            || recovery != *self.original_recovery
            || default_udl != self.original_default_udl
            || supplemental.is_some()
            || open_style_configurator
        {
            self.result = Some(Changes {
                editor,
                recovery,
                default_udl: default_udl.map(str::to_owned),
                supplemental,
                open_style_configurator,
            });
        }
        Ok(())
    }
}

unsafe extern "system" fn dialog_proc(
    window: HWND,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    let id = i32::from(wparam as u16);
    if message == WM_CLOSE || (message == WM_COMMAND && id == IDCANCEL) {
        unsafe { EndDialog(window, IDCANCEL as isize) };
        return 1;
    }
    if message == WM_NOTIFY {
        let header = unsafe { &*(lparam as *const NMHDR) };
        if header.idFrom == PAGES as usize && header.code == TCN_SELCHANGE {
            show_page(window, send(window, PAGES, TCM_GETCURSEL, 0, 0).max(0) as usize);
        }
        return 0;
    }
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, lparam as _) };
    } else if message != WM_COMMAND {
        return 0;
    }

    let pointer = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) };
    let Some(dialog) = (unsafe { (pointer as *const RefCell<Dialog<'_>>).as_ref() }) else {
        return 0;
    };
    let Ok(mut dialog) = dialog.try_borrow_mut() else {
        return 0;
    };
    if message == WM_INITDIALOG {
        insert_pages(window);
        show_page(window, 0);
        dialog.initialize(window);
        crate::dark_mode::style_dialog(window);
        return 1;
    }
    let result = match id {
        IDOK => dialog.accept(window).map(|()| {
            unsafe { EndDialog(window, IDOK as isize) };
        }),
        PICK_BACKUP_FOLDER => (|| {
            if let Some(path) = Workspace::pick_folder_with_title(window, "Select a backup folder")?
            {
                dialog.recovery.set_backup_directory(Some(&path))?;
                dialog.display_backup_folder(window);
            }
            Ok(())
        })(),
        RESET_BACKUP_FOLDER => dialog.recovery.set_backup_directory(None).map(|()| {
            dialog.display_backup_folder(window);
        }),
        LARGE_FILES => {
            let initial = dialog
                .pending_large_files
                .unwrap_or(dialog.editor.large_files);
            large_file_dialog::show(window, initial).map(|policy| {
                if let Some(policy) = policy {
                    dialog.pending_large_files = Some(policy);
                }
            })
        }
        EDITOR_DISPLAY => {
            let initial = dialog.pending_view_options.unwrap_or(dialog.editor.view_options);
            editor_display_dialog::show(window, initial, dialog.locale.rtl).map(|options| {
                if let Some(options) = options { dialog.pending_view_options = Some(options); }
            })
        }
        ALL_CATEGORIES => (|| {
            // Capture the visible parent fields without committing or leaving a
            // result behind: cancelling either dialog must remain side-effect free.
            dialog.accept(window)?;
            let captured=dialog.result.take();
            let editor=captured.as_ref().map_or(dialog.editor,|c|c.editor);
            let recovery=captured.as_ref().map_or_else(||dialog.recovery.clone(),|c|c.recovery.clone());
            let udl=captured.as_ref().map_or_else(||dialog.default_udl.clone(),|c|c.default_udl.clone());
            let initial=if let Some(mut draft)=dialog.supplemental.clone(){draft.editor=editor;draft.recovery=recovery;draft.default_udl=udl;draft}else{pages::Draft::load(editor,recovery,udl,dialog.locale)?};
            if let Some(draft)=pages::show(window,initial,&dialog.languages,dialog.locale)?{
                dialog.editor=draft.editor;dialog.recovery=draft.recovery.clone();dialog.default_udl=draft.default_udl.clone();dialog.pending_large_files=None;dialog.pending_view_options=None;let open_style=draft.open_style_configurator;dialog.supplemental=Some(draft);dialog.initialize(window);if open_style{dialog.accept(window)?;unsafe{EndDialog(window,IDOK as isize);}}
            }
            Ok(())
        })(),
        _ => return 0,
    };
    if let Err(error) = result {
        let message = wide(&error.to_string());
        unsafe {
            crate::confirmation::message_box(
                window,
                message.as_ptr(),
                w!("Preferences"),
                MB_OK | MB_ICONERROR,
            )
        };
    }
    1
}

fn checked(window: HWND, id: i32) -> bool {
    send(window, id, BM_GETCHECK, 0, 0) == BST_CHECKED as isize
}

fn add_choices<'a>(window: HWND, id: i32, labels: impl Iterator<Item = &'a str>) {
    for label in labels {
        let label = wide(&crate::ui_text::tr(label));
        send(window, id, CB_ADDSTRING, 0, label.as_ptr() as isize);
    }
}

fn encoding_choices() -> Vec<Encoding> {
    [
        Encoding::Utf8,
        Encoding::Utf8Bom,
        Encoding::Utf16Le,
        Encoding::Utf16Be,
        Encoding::Utf16LeNoBom,
        Encoding::Utf16BeNoBom,
        Encoding::system_ansi(),
    ]
    .into_iter()
    .chain(
        CODE_PAGES
            .iter()
            .filter_map(|page| Encoding::from_code_page(page.id)),
    )
    .collect()
}

const UDL_ID: i16 = crate::editor::UserLanguage::legacy_id() as i16;
const COMPLETION_MODES: [crate::completion::CompletionMode; 3] = [
    crate::completion::CompletionMode::Language,
    crate::completion::CompletionMode::Document,
    crate::completion::CompletionMode::Combined,
];

fn language_choices(languages: &[crate::editor::UserLanguage]) -> Vec<(i16, &str)> {
    std::iter::once((0, "Normal Text"))
        .chain(Editor::supported_languages().filter_map(|(id, label)| {
            let number = Editor::legacy_language_id(None, Some(id));
            (number > 0 && Editor::language_id_from_legacy(number) == Some(id))
                .then_some((number as i16, label))
        }))
        .chain(languages.iter().map(|language| (UDL_ID, language.name())))
        .collect()
}

fn selected<T: PartialEq>(values: &[T], current: T) -> usize {
    values
        .iter()
        .position(|value| *value == current)
        .expect("settings choice exists")
}

fn choice<T: Copy>(window: HWND, id: i32, values: &[T]) -> io::Result<T> {
    let index = send(window, id, CB_GETCURSEL, 0, 0);
    values
        .get(index as usize)
        .copied()
        .ok_or_else(|| invalid("Select a value."))
}

fn number(window: HWND, id: i32, maximum: u32, label: &str) -> io::Result<u32> {
    let mut units = [0; 12];
    let text = field_text(window, id, &mut units);
    String::from_utf16(text)
        .ok()
        .and_then(|value| value.parse().ok())
        .filter(|value| (1..=maximum).contains(value))
        .ok_or_else(|| invalid(format!("{label} must be between 1 and {maximum}.")))
}

fn custom_pair(window: HWND, id: i32) -> io::Result<Option<(char, char)>> {
    let mut units = [0; 6];
    let text = field_text(window, id, &mut units);
    let pair = || invalid("Enter two printable characters for each custom pair or leave it empty.");
    let text = String::from_utf16(text).map_err(|_| pair())?;
    let mut characters = text.chars();
    match (characters.next(), characters.next(), characters.next()) {
        (None, None, None) => Ok(None),
        (Some(open), Some(close), None) if !open.is_control() && !close.is_control() => {
            Ok(Some((open, close)))
        }
        _ => Err(pair()),
    }
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}

fn field_text(window: HWND, id: i32, units: &mut [u16]) -> &[u16] {
    let count = unsafe { GetDlgItemTextW(window, id, units.as_mut_ptr(), units.len() as i32) };
    &units[..count as usize]
}

fn set_text(window: HWND, id: i32, text: &[u16]) {
    unsafe { SetDlgItemTextW(window, id, text.as_ptr()) };
}

fn send(window: HWND, id: i32, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { SendMessageW(GetDlgItem(window, id), message, wparam, lparam) }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Controls of each page, positioned relative to the page's top-left corner.
/// `show_page` relies on the template listing them in this order.
fn page_controls() -> [Vec<DialogControl>; 4] {
    use crate::dialog_layout::{
        BUTTON, CHECK, COMBO_BOX as COMBO, DROP_LIST as DROPDOWN, EDIT, NUMBER_FIELD as NUMBER, PUSH, STATIC,
        TEXT_FIELD as ENTRY, VISIBLE,
    };
    const GROUP: u32 = VISIBLE | BS_GROUPBOX as u32;
    let editing = vec![
        (-1, [0, 0, 181, 84], GROUP, BUTTON, "Editing"),
        (-1, [8, 14, 58, 10], VISIBLE, STATIC, "Auto-&indent"),
        (INDENT, [68, 12, 105, 85], DROPDOWN, COMBO, ""),
        (-1, [8, 32, 58, 10], VISIBLE, STATIC, "Ta&b width"),
        (TAB_WIDTH, [68, 30, 30, 14], NUMBER, EDIT, ""),
        (INSERT_SPACES, [106, 31, 68, 12], CHECK, BUTTON, "Insert s&paces"),
        (COMPLETION, [8, 50, 165, 12], CHECK, BUTTON, "Automatic &completion"),
        (SAVE_ALL_CONFIRM, [8, 64, 165, 12], CHECK, BUTTON, "Confirm Save &All"),
        (-1, [189, 0, 186, 94], GROUP, BUTTON, "Matching pairs"),
        (PAIR_PARENTHESES, [197, 14, 84, 12], CHECK, BUTTON, "&Parentheses"),
        (PAIR_BRACKETS, [283, 14, 84, 12], CHECK, BUTTON, "S&quare brackets"),
        (PAIR_BRACES, [197, 28, 84, 12], CHECK, BUTTON, "Bra&ces"),
        (PAIR_TAGS, [283, 28, 84, 12], CHECK, BUTTON, "HTML/XML &tags"),
        (PAIR_SINGLE_QUOTES, [197, 42, 84, 12], CHECK, BUTTON, "Si&ngle quotes"),
        (PAIR_DOUBLE_QUOTES, [283, 42, 84, 12], CHECK, BUTTON, "&Double quotes"),
        (-1, [197, 60, 170, 10], VISIBLE, STATIC, "Custom pairs (two characters each)"),
        (CUSTOM[0], [197, 72, 42, 14], ENTRY, EDIT, ""),
        (CUSTOM[1], [245, 72, 42, 14], ENTRY, EDIT, ""),
        (CUSTOM[2], [293, 72, 42, 14], ENTRY, EDIT, ""),
        (-1, [0, 102, 375, 78], GROUP, BUTTON, "Completion and indentation"),
        (COMPLETION_MODE, [8, 114, 100, 80], DROPDOWN, COMBO, ""),
        (-1, [116, 116, 56, 10], VISIBLE, STATIC, "Trigger length"),
        (COMPLETION_TRIGGER, [174, 114, 24, 14], NUMBER, EDIT, ""),
        // The right column holds the labels that the original language files translate at length.
        (COMPLETION_NUMBERS, [204, 115, 163, 12], CHECK, BUTTON, "Ignore numbers"),
        (COMPLETION_ENTER, [8, 132, 92, 12], CHECK, BUTTON, "Accept with Enter"),
        (COMPLETION_TAB, [104, 132, 96, 12], CHECK, BUTTON, "Accept with Tab"),
        (COMPLETION_TIPS, [204, 132, 163, 12], CHECK, BUTTON, "Call tips"),
        (BACKSPACE_UNINDENT, [8, 146, 190, 12], CHECK, BUTTON, "Backspace unindents"),
        (COMPLETION_BRIEF, [204, 146, 163, 12], CHECK, BUTTON, "Brief entries"),
        (SQL_BACKSLASH_ESCAPES, [8, 160, 359, 12], CHECK, BUTTON, "Use backslash escapes in SQL strings"),
    ];
    let documents = vec![
        (-1, [0, 0, 375, 92], GROUP, BUTTON, "New document"),
        (-1, [8, 12, 106, 10], VISIBLE, STATIC, "Line &ending"),
        (NEW_EOL, [8, 24, 106, 90], DROPDOWN, COMBO, ""),
        (-1, [125, 12, 112, 10], VISIBLE, STATIC, "Encodin&g"),
        (NEW_ENCODING, [125, 24, 112, 130], DROPDOWN, COMBO, ""),
        (-1, [248, 12, 119, 10], VISIBLE, STATIC, "&Language"),
        (NEW_LANGUAGE, [248, 24, 119, 130], DROPDOWN, COMBO, ""),
        (ADD_DOCUMENT_ON_STARTUP, [8, 44, 359, 12], CHECK, BUTTON, "Open an additional new &document at startup"),
        (FIRST_LINE_TAB_NAME, [8, 58, 359, 12], CHECK, BUTTON, "Use the &first line as the untitled tab name"),
        (OPEN_ASCII_AS_UTF8, [8, 72, 180, 12], CHECK, BUTTON, "Open &ASCII files as UTF-8"),
        (DETECT_ENCODING, [192, 72, 175, 12], CHECK, BUTTON, "Auto-detect character encoding"),
        (-1, [0, 100, 375, 34], GROUP, BUTTON, "External file changes"),
        (EXTERNAL_SCOPE, [8, 112, 104, 80], DROPDOWN, COMBO, ""),
        (EXTERNAL_AUTO, [120, 113, 138, 12], CHECK, BUTTON, "&Reload clean files automatically"),
        (EXTERNAL_END, [262, 113, 105, 12], CHECK, BUTTON, "Go to &end after reload"),
        (-1, [0, 142, 375, 34], GROUP, BUTTON, "Links and change history"),
        (-1, [8, 156, 58, 10], VISIBLE, STATIC, "&URL links"),
        (URLS, [68, 154, 112, 95], DROPDOWN, COMBO, ""),
        (-1, [192, 156, 60, 10], VISIBLE, STATIC, "Change &history"),
        (HISTORY, [254, 154, 113, 90], DROPDOWN, COMBO, ""),
        (DROP_FOLDER_OPEN_FILES, [8, 184, 250, 12], CHECK, BUTTON, "Open all files when a folder is dropped"),
        (LARGE_FILES, [295, 183, 80, 14], PUSH, BUTTON, "Large Files..."),
    ];
    let session = vec![
        (-1, [0, 0, 186, 80], GROUP, BUTTON, "Session recovery"),
        (REMEMBER_SESSION, [8, 12, 170, 12], CHECK, BUTTON, "&Remember the current session"),
        (SNAPSHOT, [8, 26, 170, 12], CHECK, BUTTON, "&Snapshot unsaved files in the session"),
        (KEEP_UNAVAILABLE, [8, 40, 170, 12], CHECK, BUTTON, "Keep &unavailable session files"),
        (-1, [8, 60, 104, 10], VISIBLE, STATIC, "Snapshot inter&val (seconds)"),
        (INTERVAL, [114, 58, 64, 14], NUMBER, EDIT, ""),
        (-1, [194, 0, 181, 80], GROUP, BUTTON, "Backup before saving"),
        (-1, [202, 14, 56, 10], VISIBLE, STATIC, "&Backup mode"),
        (BACKUP_MODE, [260, 12, 107, 75], DROPDOWN, COMBO, ""),
        (BACKUP_FOLDER, [202, 32, 165, 14], ENTRY | ES_READONLY as u32, EDIT, ""),
        (PICK_BACKUP_FOLDER, [202, 50, 50, 14], PUSH, BUTTON, "F&older…"),
        (RESET_BACKUP_FOLDER, [256, 50, 50, 14], PUSH, BUTTON, "Rese&t"),
        (-1, [0, 88, 375, 50], GROUP, BUTTON, "Tab bar"),
        (HIDE_TAB_BARS, [8, 100, 110, 12], CHECK, BUTTON, "Hide tab bar"),
        (DRAG_TABS, [122, 100, 115, 12], CHECK, BUTTON, "Drag tabs to reorder"),
        (DOUBLE_CLICK_CLOSES_TAB, [241, 100, 126, 12], CHECK, BUTTON, "Double-click to close a tab"),
        (QUIT_ON_EMPTY, [8, 117, 180, 12], CHECK, BUTTON, "Exit when closing the last tab"),
        (-1, [192, 118, 130, 10], VISIBLE, STATIC, "Tab label limit (0 = full name)"),
        (TAB_LABEL_LIMIT, [326, 116, 41, 14], NUMBER, EDIT, ""),
    ];
    let icons = vec![
        (-1, [0, 0, 375, 106], GROUP, BUTTON, "Icons in the left bar"),
        (RAIL_ICONS[0], [8, 14, 175, 12], CHECK, BUTTON, "Open Editors"),
        (RAIL_ICONS[1], [8, 28, 175, 12], CHECK, BUTTON, "Find"),
        (RAIL_ICONS[2], [8, 42, 175, 12], CHECK, BUTTON, "Folder as Workspace"),
        (RAIL_ICONS[3], [8, 56, 175, 12], CHECK, BUTTON, "Function List"),
        (RAIL_ICONS[4], [8, 70, 175, 12], CHECK, BUTTON, "Compare Files"),
        (RAIL_ICONS[5], [192, 14, 175, 12], CHECK, BUTTON, "Show document in both editors"),
        (RAIL_ICONS[6], [192, 28, 175, 12], CHECK, BUTTON, "Password Protection"),
        (RAIL_ICONS[7], [192, 42, 175, 12], CHECK, BUTTON, "Markdown Preview (Markdown files only)"),
        (RAIL_ICONS[8], [192, 56, 175, 12], CHECK, BUTTON, "Macros"),
        (-1, [8, 88, 359, 10], VISIBLE, STATIC, "A feature without an icon is still available in the menus."),
    ];
    [editing, documents, session, icons]
}

const PAGE_TITLES: [&str; 4] = ["Editing", "Documents", "Session and tabs", "Icon bar"];

fn dialog_template(locale: &crate::localization::Locale) -> Vec<u32> {
    use crate::dialog_layout::{
        BUTTON, BUTTON_HEIGHT, COMBO_BOX, CONTROL_HEIGHT, MARGIN, PUSH, SECTION, TAB_STOP, Template, command_top,
    };
    const TABS_HEIGHT: u16 = 16;
    const PAGE_TOP: u16 = MARGIN + TABS_HEIGHT + 6;
    const PAGE_HEIGHT: u16 = 197;
    const SIZE: [u16; 2] = [391, PAGE_TOP + PAGE_HEIGHT + SECTION + BUTTON_HEIGHT + MARGIN];
    let mut dialog = Template::modal(locale.preference_label(0, "Preferences"), SIZE, locale.rtl);
    dialog.named(PAGES as u16, "SysTabControl32", TAB_STOP, [MARGIN, MARGIN, SIZE[0] - 2 * MARGIN, TABS_HEIGHT], "");
    for (id, [x, y, width, height], style, class, text) in page_controls().into_iter().flatten() {
        // The height of a combo box includes its open list, which may leave the page.
        let closed = if class == COMBO_BOX { CONTROL_HEIGHT } else { height };
        debug_assert!(y + closed <= PAGE_HEIGHT);
        let legacy_id = match id {
            COMPLETION => 6808,
            ADD_DOCUMENT_ON_STARTUP => 6432,
            FIRST_LINE_TAB_NAME => 6433,
            COMPLETION_NUMBERS => 6824,
            COMPLETION_TIPS => 6815,
            COMPLETION_BRIEF => 6872,
            SQL_BACKSLASH_ESCAPES => 6335,
            _ => 0,
        };
        let text = if legacy_id == 0 { text } else { locale.preference_label(legacy_id, text) };
        dialog.control(id as u16, class, style, [x + MARGIN, y + PAGE_TOP, width, height], text);
    }
    let commands = command_top(SIZE[1]);
    dialog
        .commands(SIZE, &[(IDOK as u16, "OK"), (IDCANCEL as u16, "Cancel")])
        .control(EDITOR_DISPLAY as u16, BUTTON, PUSH, [MARGIN, commands, 124, BUTTON_HEIGHT], "Editor display and selection...")
        .control(ALL_CATEGORIES as u16, BUTTON, PUSH, [MARGIN + 128, commands, 76, BUTTON_HEIGHT], "All categories...");
    dialog.finish()
}

fn insert_pages(window: HWND) {
    for (index, title) in PAGE_TITLES.into_iter().enumerate() {
        let mut title = wide(&crate::ui_text::tr(title));
        let item = TCITEMW { mask: TCIF_TEXT, pszText: title.as_mut_ptr(), ..Default::default() };
        send(window, PAGES, TCM_INSERTITEMW, index, (&raw const item) as isize);
    }
}

/// Shows the controls of one page and hides the others. Hidden controls keep
/// their values, so accepting the dialog reads every page.
fn show_page(window: HWND, selected: usize) {
    let mut child = unsafe { GetWindow(GetDlgItem(window, PAGES), GW_HWNDNEXT) };
    for (page, controls) in page_controls().iter().enumerate() {
        for _ in controls {
            if child.is_null() {
                return;
            }
            unsafe { ShowWindow(child, if page == selected { SW_SHOWNA } else { SW_HIDE }) };
            child = unsafe { GetWindow(child, GW_HWNDNEXT) };
        }
    }
    unsafe {
        use windows_sys::Win32::Graphics::Gdi::{RDW_ALLCHILDREN, RDW_ERASE, RDW_INVALIDATE, RedrawWindow};
        RedrawWindow(window, null(), std::ptr::null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN);
    }
}

type DialogControl = (i32, [u16; 4], u32, u16, &'static str);

fn build_dialog_template(
    title: &str,
    size: [u16; 2],
    controls: &[DialogControl],
    rtl: bool,
) -> Vec<u32> {
    let mut dialog = crate::dialog_layout::Template::modal(title, size, rtl);
    for &(id, bounds, style, class, text) in controls {
        dialog.control(id as u16, class, style, bounds, text);
    }
    dialog.finish()
}

#[cfg(test)]
mod layout_tests {
    use super::*;
    use std::ptr::null_mut;
    use windows_sys::Win32::{Foundation::RECT, UI::Controls::TCM_GETITEMCOUNT};

    unsafe extern "system" fn procedure(_: HWND, _: u32, _: usize, _: isize) -> isize {
        0
    }

    #[test]
    fn pages_hold_every_control_once_and_keep_the_original_translation_keys() {
        let korean = crate::localization::find("korean").unwrap();
        // These labels are looked up by the original preference IDs.
        for id in [6808, 6432, 6433, 6824, 6815, 6872, 6335] {
            assert_ne!(korean.preference_label(id, ""), "", "original preference label {id}");
        }
        let pages = page_controls();
        let mut ids: Vec<i32> = pages.iter().flatten().map(|control| control.0).filter(|&id| id != -1).collect();
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), count, "a control ID appears twice");
        let template = dialog_template(korean);
        unsafe {
            let window = CreateDialogIndirectParamW(
                GetModuleHandleW(null()),
                template.as_ptr().cast(),
                null_mut(),
                Some(procedure),
                0,
            );
            assert!(!window.is_null());
            insert_pages(window);
            assert_eq!(send(window, PAGES, TCM_GETITEMCOUNT, 0, 0), PAGE_TITLES.len() as isize);
            let mut units = [0; 256];
            assert_eq!(
                String::from_utf16_lossy(field_text(window, COMPLETION, &mut units)),
                korean.preference_label(6808, "")
            );
            let visible = |id| GetWindowLongW(GetDlgItem(window, id), GWL_STYLE) as u32 & WS_VISIBLE != 0;
            let mut commands = RECT::default();
            GetWindowRect(GetDlgItem(window, IDOK), &mut commands);
            for selected in 0..pages.len() {
                show_page(window, selected);
                for (page, controls) in pages.iter().enumerate() {
                    for &(id, ..) in controls.iter().filter(|control| control.0 != -1) {
                        let control = GetDlgItem(window, id);
                        assert!(!control.is_null(), "control {id} exists");
                        assert_eq!(visible(id), page == selected, "control {id} with page {selected} selected");
                        let mut bounds = RECT::default();
                        GetWindowRect(control, &mut bounds);
                        assert!(bounds.bottom <= commands.top, "control {id} stays above the command row");
                    }
                }
                // The command row belongs to every page.
                assert!([IDOK, IDCANCEL, EDITOR_DISPLAY, ALL_CATEGORIES].into_iter().all(visible));
            }
            DestroyWindow(window);
        }
    }
}
