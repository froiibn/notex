pub mod catalog;
mod xml;

use std::{
    cell::RefCell, ffi::OsString, io, os::windows::ffi::OsStringExt, path::PathBuf, ptr::null,
};

use windows_sys::{
    Win32::{
        Foundation::HWND,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::{
                Dialogs::{
                    CommDlgExtendedError, GetOpenFileNameW, GetSaveFileNameW, OFN_EXPLORER,
                    OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST,
                    OPENFILENAMEW,
                },
                EM_SETLIMITTEXT, EM_SETSEL,
            },
            Input::KeyboardAndMouse::{EnableWindow, SetFocus},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

use crate::{
    document::{self, Encoding},
    editor::UserLanguage,
    identity::APP_NAME_W,
};

use self::xml::{Definition, Field, MAX_BYTES, check_limits, merge};

const LANGUAGES: i32 = 1001;
const NAME: i32 = 1002;
const EXTENSIONS: i32 = 1003;
const FIELD: i32 = 1004;
const CONTENT: i32 = 1005;
const HINT: i32 = 1006;
const NEW: i32 = 1007;
const REMOVE: i32 = 1008;
const IMPORT: i32 = 1009;
const EXPORT: i32 = 1010;
const DUPLICATE: i32 = 1011;
const PREVIEW_TIMER: usize = 1;

pub struct Changes {
    pub sources: Vec<String>,
    pub renamed: Vec<(String, String)>,
}

struct Manager<'a> {
    entries: Vec<Definition>,
    fields: Vec<Field>,
    selected: Option<usize>,
    group: usize,
    changed: bool,
    result: Option<Changes>,
    preview_language: Option<UserLanguage>,
    preview: &'a mut dyn FnMut(Option<&UserLanguage>),
}

pub fn show(
    owner: HWND,
    sources: &[String],
    active: Option<&str>,
    mut preview: impl FnMut(Option<&UserLanguage>),
) -> io::Result<Option<Changes>> {
    let mut entries = Vec::new();
    for xml in sources {
        merge(&mut entries, xml, true)?;
    }
    let selected = active
        .and_then(|name| entries.iter().position(|entry| entry.name == name))
        .or_else(|| (!entries.is_empty()).then_some(0));
    let state = RefCell::new(Manager {
        entries,
        fields: Field::all(),
        selected,
        group: 0,
        changed: false,
        result: None,
        preview_language: None,
        preview: &mut preview,
    });
    let template = dialog_template();
    let result = unsafe {
        DialogBoxIndirectParamW(
            GetModuleHandleW(null()),
            template.as_ptr().cast(),
            owner,
            Some(dialog_proc),
            (&raw const state) as isize,
        )
    };
    if result == -1 {
        Err(io::Error::last_os_error())
    } else {
        Ok(state.into_inner().result)
    }
}

impl Manager<'_> {
    fn preview(&mut self, window: HWND) -> io::Result<()> {
        if self.flush(window)? {
            let index = self.selected.expect("renamed language is selected");
            let label = wide(&self.entries[index].name);
            send(window, LANGUAGES, LB_DELETESTRING, index, 0);
            send(window, LANGUAGES, LB_INSERTSTRING, index, label.as_ptr() as isize);
            send(window, LANGUAGES, LB_SETCURSEL, index, 0);
        }
        let language = self.selected
            .map(|index| UserLanguage::from_xml(&self.entries[index].xml))
            .transpose()?;
        // Styling can run after this callback returns. Retain the definition
        // until the next valid preview or dialog close so Drop evicts its
        // cache after that deferred lex, rather than before cache insertion.
        self.preview_language = language.and_then(|languages| languages.into_iter().next());
        (self.preview)(self.preview_language.as_ref());
        Ok(())
    }

    fn populate(&self, window: HWND) -> io::Result<()> {
        send(window, LANGUAGES, LB_RESETCONTENT, 0, 0);
        for item in &self.entries {
            let name = wide(&item.name);
            send(window, LANGUAGES, LB_ADDSTRING, 0, name.as_ptr() as isize);
        }
        self.restore_selection(window);
        self.load_entry(window)
    }

    fn restore_selection(&self, window: HWND) {
        send(
            window,
            LANGUAGES,
            LB_SETCURSEL,
            self.selected.unwrap_or(usize::MAX),
            0,
        );
        send(window, FIELD, CB_SETCURSEL, self.group, 0);
    }

    fn load_entry(&self, window: HWND) -> io::Result<()> {
        for id in [NAME, EXTENSIONS, FIELD, CONTENT, REMOVE, EXPORT, DUPLICATE] {
            unsafe {
                EnableWindow(GetDlgItem(window, id), self.selected.is_some().into());
            }
        }
        if let Some(item) = self.selected.map(|index| &self.entries[index]) {
            set_text(window, NAME, &item.name);
            set_text(window, EXTENSIONS, &item.extensions()?);
        } else {
            set_text(window, NAME, "");
            set_text(window, EXTENSIONS, "");
        }
        self.load_field(window)
    }

    fn load_field(&self, window: HWND) -> io::Result<()> {
        let group = self.fields[self.group];
        if let Some(index) = self.selected {
            set_text(
                window,
                CONTENT,
                &self.entries[index].field(group)?.replace('\n', "\r\n"),
            );
            set_text(window, HINT, &crate::ui_text::tr(group.hint()));
        } else {
            set_text(window, CONTENT, "");
            set_text(
                window,
                HINT,
                &crate::ui_text::tr("Create a language or import a compatible user-defined language XML file."),
            );
        }
        Ok(())
    }

    fn flush(&mut self, window: HWND) -> io::Result<bool> {
        let Some(index) = self.selected else {
            return Ok(false);
        };
        let current = &self.entries[index];
        let mut draft = current.clone();
        let name = get_text(window, NAME);
        if self
            .entries
            .iter()
            .enumerate()
            .any(|(other, item)| other != index && item.name == name.trim())
        {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "A language with that name already exists.",
            ));
        }
        let extensions = get_text(window, EXTENSIONS);
        draft.set_identity(name, &extensions)?;
        let group = self.fields[self.group];
        let text = get_text(window, CONTENT).replace("\r\n", "\n");
        if text != current.field(group)? {
            draft.set_field(group, &text)?;
        }
        if draft.xml == current.xml {
            return Ok(false);
        }
        let total = self
            .entries
            .iter()
            .map(|entry| entry.xml.len())
            .sum::<usize>()
            - current.xml.len()
            + draft.xml.len();
        if total > MAX_BYTES {
            return Err(io::Error::other(
                "Language definitions exceed the catalog's 4 MiB limit.",
            ));
        }
        UserLanguage::from_xml(&draft.xml)?;
        let renamed = current.name != draft.name;
        self.entries[index] = draft;
        self.changed = true;
        Ok(renamed)
    }

    fn command(&mut self, window: HWND, id: i32, notification: u16) -> io::Result<bool> {
        match id {
            NAME | EXTENSIONS | CONTENT if notification == EN_CHANGE as u16 => {
                unsafe { SetTimer(window, PREVIEW_TIMER, 200, None) };
                return Ok(true);
            }
            LANGUAGES if notification == LBN_SELCHANGE as u16 => {
                let index = usize::try_from(send(window, LANGUAGES, LB_GETCURSEL, 0, 0)).ok();
                let renamed = self.flush(window)?;
                self.selected = index;
                if renamed {
                    self.populate(window)?;
                } else {
                    self.load_entry(window)?;
                }
            }
            FIELD if notification == CBN_SELCHANGE as u16 => {
                let index = usize::try_from(send(window, FIELD, CB_GETCURSEL, 0, 0))
                    .ok()
                    .filter(|index| *index < self.fields.len());
                if let Some(index) = index {
                    let renamed = self.flush(window)?;
                    self.group = index;
                    if renamed {
                        self.populate(window)?;
                    } else {
                        self.load_field(window)?;
                    }
                }
            }
            NEW => {
                if self.flush(window)? {
                    self.populate(window)?;
                }
                let mut name = crate::ui_text::tr("New language").into_owned();
                let mut counter = 2;
                while self.entries.iter().any(|item| item.name == name) {
                    name = crate::ui_text::tr(&format!("New language {counter}")).into_owned();
                    counter += 1;
                }
                self.entries.push(Definition::create(&name));
                if let Err(error) = check_limits(&self.entries) {
                    self.entries.pop();
                    return Err(error);
                }
                self.selected = Some(self.entries.len() - 1);
                self.changed = true;
                self.populate(window)?;
                unsafe { SetFocus(GetDlgItem(window, NAME)) };
                send(window, NAME, EM_SETSEL, 0, -1);
            }
            REMOVE => {
                let Some(index) = self.selected else {
                    return Ok(true);
                };
                let message = wide(&format!(
                    "Remove the user-defined language “{}”?",
                    self.entries[index].name
                ));
                let answer = unsafe {
                    crate::confirmation::message_box(
                        window,
                        message.as_ptr(),
                        APP_NAME_W,
                        MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
                    )
                };
                if answer == IDYES {
                    self.entries.remove(index);
                    self.selected = self
                        .entries
                        .len()
                        .checked_sub(1)
                        .map(|last| index.min(last));
                    self.changed = true;
                    self.populate(window)?;
                }
            }
            DUPLICATE => {
                if self.flush(window)? {
                    self.populate(window)?;
                }
                let Some(index) = self.selected else {
                    return Ok(true);
                };
                let Some(crate::prompt::InputValue::Text(name)) = crate::prompt::prompt(
                    window,
                    "Duplicate User Defined Language",
                    "Language name:",
                    crate::prompt::Input::Text {
                        initial: "",
                        numeric: false,
                    },
                )?
                else {
                    return Ok(true);
                };
                if self.entries.iter().any(|entry| entry.name == name.trim()) {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        "A language with that name already exists.",
                    ));
                }
                let mut draft = self.entries[index].clone();
                let extensions = draft.extensions()?;
                draft.set_identity(name, &extensions)?;
                draft.origin = None;
                self.entries.push(draft);
                if let Err(error) = check_limits(&self.entries) {
                    self.entries.pop();
                    return Err(error);
                }
                self.selected = Some(self.entries.len() - 1);
                self.changed = true;
                self.populate(window)?;
            }
            IMPORT => {
                if self.flush(window)? {
                    self.populate(window)?;
                }
                if let Some(path) = xml_file_dialog(window, false)? {
                    let xml = read_import(&path)?;
                    merge(&mut self.entries, &xml, false)?;
                    if self.selected.is_none() && !self.entries.is_empty() {
                        self.selected = Some(0);
                    }
                    self.changed = true;
                    self.populate(window)?;
                }
            }
            EXPORT => {
                if self.flush(window)? {
                    self.populate(window)?;
                }
                if let Some(index) = self.selected
                    && let Some(path) = xml_file_dialog(window, true)?
                {
                    let xml = self.entries[index].export_xml()?;
                    document::save(&path, &xml, Encoding::Utf8)?;
                }
            }
            IDOK => {
                self.flush(window)?;
                if self.changed {
                    check_limits(&self.entries)?;
                    let mut sources = Vec::with_capacity(self.entries.len());
                    let mut renamed = Vec::new();
                    for item in &self.entries {
                        if let Some(origin) = &item.origin
                            && origin != &item.name
                        {
                            renamed.push((origin.clone(), item.name.clone()));
                        }
                        sources.push(item.xml.clone());
                    }
                    self.result = Some(Changes { sources, renamed });
                }
                unsafe { EndDialog(window, IDOK as isize) };
            }
            _ => return Ok(false),
        }
        if id != IDOK {
            self.preview(window)?;
        }
        Ok(true)
    }
}

pub fn read_import(path: &std::path::Path) -> io::Result<String> {
    catalog::read_source(path, false)
}

unsafe extern "system" fn dialog_proc(
    window: HWND,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    if message == WM_CLOSE || (message == WM_COMMAND && wparam as u16 == IDCANCEL as u16) {
        unsafe { KillTimer(window, PREVIEW_TIMER) };
        unsafe { EndDialog(window, IDCANCEL as isize) };
        return 1;
    }
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, lparam as _) };
        crate::dark_mode::style_dialog(window);
    }
    if !matches!(message, WM_INITDIALOG | WM_COMMAND | WM_TIMER) {
        return 0;
    }
    let address = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) };
    let Some(state) = (unsafe { (address as *const RefCell<Manager<'_>>).as_ref() }) else {
        return 0;
    };
    let Ok(mut state) = state.try_borrow_mut() else {
        return 0;
    };
    if message == WM_TIMER && wparam == PREVIEW_TIMER {
        unsafe { KillTimer(window, PREVIEW_TIMER) };
        // Incomplete colors/options are normal while typing. Keep the last
        // valid preview; OK still reports invalid input without saving it.
        let _ = state.preview(window);
        return 1;
    }
    if message == WM_INITDIALOG {
        send(window, NAME, EM_SETLIMITTEXT, 1024, 0);
        send(window, EXTENSIONS, EM_SETLIMITTEXT, 32_768, 0);
        send(window, CONTENT, EM_SETLIMITTEXT, MAX_BYTES, 0);
        for field in &state.fields {
            let label = wide(&crate::ui_text::tr(&field.label()));
            send(window, FIELD, CB_ADDSTRING, 0, label.as_ptr() as isize);
        }
        if let Err(error) = state.populate(window).and_then(|()| state.preview(window)) {
            show_error(window, error);
        }
        return 1;
    }
    match state.command(window, (wparam & 0xffff) as i32, (wparam >> 16) as u16) {
        Ok(handled) => handled.into(),
        Err(error) => {
            state.restore_selection(window);
            show_error(window, error);
            1
        }
    }
}

fn show_error(window: HWND, error: io::Error) {
    let message = wide(&error.to_string());
    unsafe { crate::confirmation::message_box(window, message.as_ptr(), APP_NAME_W, MB_OK | MB_ICONERROR) };
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn send(window: HWND, id: i32, msg: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { SendMessageW(GetDlgItem(window, id), msg, wparam, lparam) }
}

fn set_text(window: HWND, id: i32, text: &str) {
    let text = wide(text);
    unsafe { SetDlgItemTextW(window, id, text.as_ptr()) };
}

fn get_text(window: HWND, id: i32) -> String {
    let control = unsafe { GetDlgItem(window, id) };
    let len = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut text = vec![0; len + 1];
    let copied = unsafe { GetWindowTextW(control, text.as_mut_ptr(), text.len() as i32) };
    String::from_utf16_lossy(&text[..copied.max(0) as usize])
}

fn xml_file_dialog(owner: HWND, save: bool) -> io::Result<Option<PathBuf>> {
    let mut filename = vec![0u16; 32_768];
    let operation = if save {
        OFN_OVERWRITEPROMPT
    } else {
        OFN_FILEMUSTEXIST
    };
    let filter = crate::ui_text::file_filter("UDL XML files (*.xml)\0*.xml\0All files (*.*)\0*.*\0");
    let mut settings = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: filter.as_ptr(),
        nFilterIndex: 1,
        lpstrFile: filename.as_mut_ptr(),
        nMaxFile: filename.len() as u32,
        lpstrDefExt: w!("xml"),
        Flags: OFN_EXPLORER | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST | operation,
        ..Default::default()
    };
    let selected = unsafe {
        if save {
            GetSaveFileNameW(&mut settings)
        } else {
            GetOpenFileNameW(&mut settings)
        }
    };
    if selected != 0 {
        let length = filename
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(filename.len());
        Ok(Some(OsString::from_wide(&filename[..length]).into()))
    } else {
        let error = unsafe { CommDlgExtendedError() };
        if error == 0 {
            Ok(None)
        } else {
            Err(io::Error::other(format!(
                "The file dialog failed with code {error:#x}."
            )))
        }
    }
}

fn dialog_template() -> Vec<u32> {
    use crate::dialog_layout::*;
    const SIZE: [u16; 2] = [414, 228];
    const LIST: u16 = 122;
    let commands = command_top(SIZE[1]);
    let half = (LIST - GAP) / 2;
    let right = MARGIN + LIST + SECTION;
    let width = SIZE[0] - MARGIN - right;
    let rows = [commands - 2 * (BUTTON_HEIGHT + GAP), commands - BUTTON_HEIGHT - GAP];
    let note = TAB_STOP | WS_BORDER | WS_VSCROLL | (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32;
    let mut dialog = Template::modal("User Defined Language", SIZE, false);
    dialog
        .control(NO_ID, STATIC, VISIBLE, [MARGIN, MARGIN, LIST, LABEL_HEIGHT], "Languages")
        .control(LANGUAGES as u16, LIST_BOX, TAB_STOP | WS_BORDER | WS_VSCROLL | LBS_NOTIFY as u32, [MARGIN, 20, LIST, rows[0] - GAP - 20], "")
        .control(NEW as u16, BUTTON, PUSH, [MARGIN, rows[0], half, BUTTON_HEIGHT], "&New")
        .control(REMOVE as u16, BUTTON, PUSH, [MARGIN + half + GAP, rows[0], half, BUTTON_HEIGHT], "&Remove")
        .control(IMPORT as u16, BUTTON, PUSH, [MARGIN, rows[1], half, BUTTON_HEIGHT], "&Import…")
        .control(EXPORT as u16, BUTTON, PUSH, [MARGIN + half + GAP, rows[1], half, BUTTON_HEIGHT], "E&xport…")
        .control(DUPLICATE as u16, BUTTON, PUSH, [MARGIN, commands, LIST, BUTTON_HEIGHT], "Dupli&cate…")
        .control(NO_ID, STATIC, VISIBLE, [right, MARGIN, width, LABEL_HEIGHT], "Language &name")
        .control(NAME as u16, EDIT, TEXT_FIELD, [right, 20, width, FIELD_HEIGHT], "")
        .control(NO_ID, STATIC, VISIBLE, [right, 38, width, LABEL_HEIGHT], "File &extensions or names (space-separated)")
        .control(EXTENSIONS as u16, EDIT, TEXT_FIELD, [right, 50, width, FIELD_HEIGHT], "")
        .control(FIELD as u16, COMBO_BOX, DROP_LIST, [right, 70, width, 140], "")
        .control(CONTENT as u16, EDIT, note, [right, 88, width, 86], "")
        .control(HINT as u16, STATIC, VISIBLE, [right, 178, width, 20], "")
        .commands(SIZE, &[(IDOK as u16, "OK"), (IDCANCEL as u16, "Cancel")]);
    dialog.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Editor;

    struct Window(HWND);
    impl Drop for Window {
        fn drop(&mut self) { unsafe { DestroyWindow(self.0) }; }
    }

    #[test]
    fn deferred_udl_styling_releases_previous_preview_configurations() -> io::Result<()> {
        let instance = unsafe { GetModuleHandleW(null()) };
        Editor::register_for_tests(instance)?;
        let owner = Window(unsafe { CreateWindowExW(0, w!("STATIC"), null(), WS_POPUP,
            0, 0, 400, 400, std::ptr::null_mut(), std::ptr::null_mut(), instance, null()) });
        if owner.0.is_null() { return Err(io::Error::last_os_error()) }
        for (id, value) in [(NAME, "Preview"), (EXTENSIONS, ""), (CONTENT, "WORD")] {
            let value = wide(value);
            if unsafe { CreateWindowExW(0, w!("EDIT"), value.as_ptr(), WS_CHILD,
                0, 0, 100, 20, owner.0, id as usize as _, instance, null()) }.is_null()
            { return Err(io::Error::last_os_error()) }
        }
        let editor = Editor::create(owner.0, instance)?;
        editor.set_text("WORD\n");
        let initial = crate::user_lexer::cached_configuration_count();
        let mut preview = |language: Option<&UserLanguage>| {
            if let Some(language) = language { assert!(editor.set_user_language(language, -9002, None)); }
        };
        let mut entries = Vec::new();
        merge(&mut entries, r#"<NotepadPlus><UserLang name="Preview" ext="" udlVersion="2.1">
            <Settings><Global caseIgnored="no" foldCompact="yes"/><Prefix Keywords1="no"/></Settings>
            <KeywordLists><Keywords name="Keywords1">WORD</Keywords></KeywordLists>
            <Styles><WordsStyle name="KEYWORDS1" styleID="4" fgColor="112233" bgColor="FFFFFF" fontStyle="0"/></Styles>
            </UserLang></NotepadPlus>"#, true)?;
        let mut manager = Manager {
            entries,
            fields: vec![Field::Keywords("Keywords1")],
            selected: Some(0), group: 0, changed: false, result: None,
            preview_language: None, preview: &mut preview,
        };
        for index in 0..32 {
            set_text(owner.0, CONTENT, &format!("WORD ALTERNATIVE{index}"));
            manager.preview(owner.0)?;
            // Match the actual GUI timing: lexing happens after the preview
            // callback returns (for example, on the next paint notification).
            unsafe { SendMessageW(editor.hwnd(), 4003, 0, -1) };
            assert_eq!(unsafe { SendMessageW(editor.hwnd(), 2010, 0, 0) }, 4);
            assert_eq!(crate::user_lexer::cached_configuration_count(), initial + 1);
        }
        drop(manager);
        assert_eq!(crate::user_lexer::cached_configuration_count(), initial);
        editor.set_language("normal");
        Ok(())
    }
}
