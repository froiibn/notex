mod document;

use std::{borrow::Cow, cell::RefCell, collections::BTreeSet, io, path::PathBuf, ptr::null};

use windows_sys::{
    Win32::{
        Foundation::HWND,
        Graphics::Gdi::{DEFAULT_CHARSET, EnumFontFamiliesExW, GetDC, LOGFONTW, ReleaseDC, TEXTMETRICW, RedrawWindow},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::{
                BST_CHECKED, BST_UNCHECKED,
                Dialogs::{
                    CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW, ChooseColorW, CommDlgExtendedError,
                },
                EM_SETLIMITTEXT,
            },
            Input::KeyboardAndMouse::EnableWindow,
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

pub use crate::editor::OverrideFlags;
use crate::editor::Theme;

use self::document::{Catalog, MAX_USER_WORDS, Values, parse_rgb};

pub const COMMAND: u16 = 46001;
const THEMES: i32 = 1100;
const LANGUAGES: i32 = 1101;
const STYLES: i32 = 1102;
const EXTENSIONS: i32 = 1103;
const FOREGROUND: i32 = 1104;
const BACKGROUND: i32 = 1105;
const PICK_FOREGROUND: i32 = 1106;
const PICK_BACKGROUND: i32 = 1107;
const USE_FOREGROUND: i32 = 1108;
const USE_BACKGROUND: i32 = 1109;
const FONT_NAME: i32 = 1110;
const FONT_SIZE: i32 = 1111;
const BOLD: i32 = 1112;
const ITALIC: i32 = 1113;
const UNDERLINE: i32 = 1114;
const USER_WORDS: i32 = 1115;
const USER_WORDS_LABEL: i32 = 1116;
const GLOBAL_LABEL: i32 = 1117;
const OVERRIDE_FOREGROUND: i32 = 1118;
const OVERRIDE_BACKGROUND: i32 = 1119;
const OVERRIDE_FONT: i32 = 1120;
const OVERRIDE_SIZE: i32 = 1121;
const OVERRIDE_BOLD: i32 = 1122;
const OVERRIDE_ITALIC: i32 = 1123;
const OVERRIDE_UNDERLINE: i32 = 1124;
const DEFAULT_EXTENSIONS: i32 = 1125;
const DEFAULT_WORDS: i32 = 1126;
const STYLE_DESCRIPTION: i32 = 1127;
const TRANSPARENT: i32 = 1128;
const OPACITY: i32 = 1129;
const OPEN_PREFERENCES: i32 = 1130;
const OVERRIDE_HELP: i32 = 1131;
const DEFAULT_WORDS_LABEL: i32 = 1132;
const DEFAULT_EXTENSIONS_LABEL: i32 = 1133;
const THEME_LABEL: i32 = 1134;
const LANGUAGE_LABEL: i32 = 1135;
const STYLES_LABEL: i32 = 1136;
const EXTENSIONS_LABEL: i32 = 1137;
const FONT_LABEL: i32 = 1138;
const SIZE_LABEL: i32 = 1139;
// STATIC_STYLES::SS_ENDELLIPSIS from the Windows SDK.
const SS_ENDELLIPSIS: u32 = 0x4000;
const PREVIEW_TIMER: usize = 1;

enum ThemeData<'a> { Inline(&'a str), File(PathBuf) }
struct ThemeChoice<'a> { name: String, data: ThemeData<'a> }
impl ThemeChoice<'_> {
    fn xml(&self) -> io::Result<Cow<'_, str>> {
        match &self.data {
            ThemeData::Inline(xml) => Ok(Cow::Borrowed(xml)),
            ThemeData::File(path) => {
                if std::fs::metadata(path)?.len() > 8 * 1024 * 1024 {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "Theme XML exceeds 8 MiB."));
                }
                Ok(Cow::Owned(crate::document::load(path)?.0))
            }
        }
    }
}

struct Dialog<'a> {
    sources: Vec<ThemeChoice<'a>>,
    drafts: Vec<Option<Catalog>>,
    theme: usize,
    group: usize,
    style: usize,
    custom_colors: [u32; 16],
    original_overrides: OverrideFlags,
    overrides: OverrideFlags,
    preview: &'a mut dyn FnMut(&Theme, OverrideFlags),
    result: Option<Changes>,
    preferences_requested: bool,
}

pub struct Changes {
    pub xml: Option<String>,
    pub overrides: OverrideFlags,
}

pub struct Outcome { pub changes: Option<Changes>, pub preferences_requested: bool }

pub fn show_with_overrides(
    owner: HWND,
    current_xml: &str,
    overrides: OverrideFlags,
    locale: &'static crate::localization::Locale,
    mut preview: impl FnMut(&Theme, OverrideFlags),
) -> io::Result<Outcome> {
    let mut sources = vec![ThemeChoice { name: "Current theme".into(), data: ThemeData::Inline(current_xml) }];
    for (label, xml) in Theme::bundled() {
        sources.push(ThemeChoice { name: label.into(), data: ThemeData::Inline(xml) });
    }
    if let Some(directory) = crate::identity::profile_dir().map(|profile| profile.join("themes")) {
        match std::fs::read_dir(directory) {
            Ok(entries) => {
                let mut files: Vec<_> = entries.take(1024).filter_map(Result::ok)
                    .map(|entry| entry.path()).filter(|path|
                        path.is_file() && path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("xml")))
                    .take(128).collect();
                files.sort();
                for path in files {
                    let name = format!("User: {}", path.file_stem().unwrap_or_default().to_string_lossy());
                    sources.push(ThemeChoice { name, data: ThemeData::File(path) });
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {},
            Err(error) => return Err(error),
        }
    }
    let mut drafts: Vec<_> = (0..sources.len()).map(|_| None).collect();
    drafts[0] = Some(Catalog::parse(current_xml)?);
    let state = RefCell::new(Dialog {
        sources,
        drafts,
        theme: 0,
        group: 0,
        style: 0,
        custom_colors: [0; 16],
        original_overrides: overrides,
        overrides,
        preview: &mut preview,
        result: None,
        preferences_requested: false,
    });
    let template = dialog_template(locale);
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
        let state = state.into_inner();
        Ok(Outcome { changes: state.result, preferences_requested: state.preferences_requested })
    }
}

impl Dialog<'_> {
    fn catalog(&self) -> &Catalog {
        self.drafts[self.theme]
            .as_ref()
            .expect("current theme is loaded")
    }

    fn initialize(&self, window: HWND) -> io::Result<()> {
        for source in &self.sources {
            add_item(window, THEMES, CB_ADDSTRING, &crate::ui_text::tr(&source.name));
        }
        for name in installed_fonts(window) { add_item(window, FONT_NAME, CB_ADDSTRING, &name); }
        set_text(window, OPACITY, "85");
        unsafe { EnableWindow(GetDlgItem(window, OPACITY), 0) };
        send(window, THEMES, CB_SETCURSEL, 0, 0);
        for (id, limit) in [
            (EXTENSIONS, 2048),
            (FOREGROUND, 7),
            (BACKGROUND, 7),
            (FONT_NAME, 255),
            (FONT_SIZE, 5),
            (USER_WORDS, MAX_USER_WORDS),
        ] {
            send(window, id, if id == FONT_NAME { CB_LIMITTEXT } else { EM_SETLIMITTEXT }, limit, 0);
        }
        self.populate_groups(window)
    }

    fn populate_groups(&self, window: HWND) -> io::Result<()> {
        send(window, LANGUAGES, CB_RESETCONTENT, 0, 0);
        for group in &self.catalog().groups {
            add_item(window, LANGUAGES, CB_ADDSTRING, &crate::ui_text::tr(&group.name));
        }
        send(window, LANGUAGES, CB_SETCURSEL, self.group, 0);
        self.populate_styles(window)
    }

    fn populate_styles(&self, window: HWND) -> io::Result<()> {
        send(window, STYLES, LB_RESETCONTENT, 0, 0);
        let group = &self.catalog().groups[self.group];
        for style in &group.styles {
            // The names of a language's styles come from its lexer and stay as they are.
            let name = if group.lexer.is_none() { crate::ui_text::tr(&style.name) } else { (&*style.name).into() };
            add_item(window, STYLES, LB_ADDSTRING, &name);
        }
        send(window, STYLES, LB_SETCURSEL, self.style, 0);
        set_text(window, EXTENSIONS, &self.catalog().extensions(self.group)?);
        set_text(window, DEFAULT_EXTENSIONS, &self.catalog().defaults(self.group, self.style)?.0);
        unsafe { EnableWindow(GetDlgItem(window, EXTENSIONS), group.lexer.is_some().into()) };
        self.load_style(window)
    }

    fn load_style(&self, window: HWND) -> io::Result<()> {
        let selected = self.catalog().groups[self.group].styles.get(self.style);
        let enabled = selected.is_some();
        for id in [
            FOREGROUND,
            BACKGROUND,
            PICK_FOREGROUND,
            PICK_BACKGROUND,
            USE_FOREGROUND,
            USE_BACKGROUND,
            FONT_NAME,
            FONT_SIZE,
            BOLD,
            ITALIC,
            UNDERLINE,
        ] {
            unsafe { EnableWindow(GetDlgItem(window, id), enabled.into()) };
        }
        let style = self.catalog().values(self.group, self.style)?;
        set_text(window, STYLE_DESCRIPTION, &crate::ui_text::tr(&self.catalog().description(self.group, self.style)?));
        set_text(window, DEFAULT_WORDS, &self.catalog().defaults(self.group, self.style)?.1);
        for (id, value) in [
            (FOREGROUND, &style.foreground),
            (BACKGROUND, &style.background),
            (FONT_NAME, &style.font),
            (FONT_SIZE, &style.size),
        ] {
            set_text(window, id, value);
        }
        for (id, checked) in [
            (USE_FOREGROUND, style.color_flags & 1 != 0),
            (USE_BACKGROUND, style.color_flags & 2 != 0),
            (BOLD, style.font_flags & 1 != 0),
            (ITALIC, style.font_flags & 2 != 0),
            (UNDERLINE, style.font_flags & 4 != 0),
        ] {
            send(
                window,
                id,
                BM_SETCHECK,
                if checked { BST_CHECKED } else { BST_UNCHECKED } as usize,
                0,
            );
        }
        let show_keywords = selected.is_some_and(|style| style.keywords.is_some());
        for id in [USER_WORDS_LABEL, USER_WORDS, DEFAULT_WORDS_LABEL, DEFAULT_WORDS] {
            show_control(window, id, show_keywords);
        }
        set_text(window, USER_WORDS, &style.keywords.replace('\n', "\r\n"));
        let show_overrides = self.on_global_override();
        show_control(window, GLOBAL_LABEL, show_overrides);
        for (id, checked) in [
            (OVERRIDE_FOREGROUND, self.overrides.foreground),
            (OVERRIDE_BACKGROUND, self.overrides.background),
            (OVERRIDE_FONT, self.overrides.font),
            (OVERRIDE_SIZE, self.overrides.font_size),
            (OVERRIDE_BOLD, self.overrides.bold),
            (OVERRIDE_ITALIC, self.overrides.italic),
            (OVERRIDE_UNDERLINE, self.overrides.underline),
        ] {
            show_control(window, id, show_overrides);
            send(
                window,
                id,
                BM_SETCHECK,
                if checked { BST_CHECKED } else { BST_UNCHECKED } as usize,
                0,
            );
        }
        for id in [OPEN_PREFERENCES, OVERRIDE_HELP] { show_control(window, id, show_overrides); }
        Ok(())
    }

    fn on_global_override(&self) -> bool {
        self.group == 0
            && self.catalog().groups[0]
                .styles
                .get(self.style)
                .is_some_and(|style| style.name.eq_ignore_ascii_case("global override"))
    }

    fn flush(&mut self, window: HWND) -> io::Result<()> {
        unsafe { KillTimer(window, PREVIEW_TIMER) };
        let read = |id| get_text(window, id);
        let checked = |id| u8::from(send(window, id, BM_GETCHECK, 0, 0) == BST_CHECKED as isize);
        let style = Values {
            foreground: read(FOREGROUND),
            background: read(BACKGROUND),
            color_flags: checked(USE_FOREGROUND) | (checked(USE_BACKGROUND) << 1),
            font: read(FONT_NAME),
            size: read(FONT_SIZE),
            font_flags: checked(BOLD) | (checked(ITALIC) << 1) | (checked(UNDERLINE) << 2),
            keywords: read(USER_WORDS),
        };
        let changed = self.drafts[self.theme]
            .as_mut()
            .expect("current theme is loaded")
            .update(self.group, self.style, read(EXTENSIONS), style)?;
        let overrides = if self.on_global_override() {
            OverrideFlags {
                foreground: checked(OVERRIDE_FOREGROUND) != 0,
                background: checked(OVERRIDE_BACKGROUND) != 0,
                font: checked(OVERRIDE_FONT) != 0,
                font_size: checked(OVERRIDE_SIZE) != 0,
                bold: checked(OVERRIDE_BOLD) != 0,
                italic: checked(OVERRIDE_ITALIC) != 0,
                underline: checked(OVERRIDE_UNDERLINE) != 0,
            }
        } else {
            self.overrides
        };
        if changed || overrides != self.overrides {
            self.overrides = overrides;
            self.apply()?;
        }
        Ok(())
    }

    fn apply(&mut self) -> io::Result<()> {
        let theme = Theme::from_xml(&self.catalog().render()?)?;
        (self.preview)(&theme, self.overrides);
        Ok(())
    }

    fn choose_color(&mut self, window: HWND, id: i32) -> io::Result<()> {
        let field = if id == PICK_FOREGROUND {
            FOREGROUND
        } else {
            BACKGROUND
        };
        let checked = if id == PICK_FOREGROUND {
            USE_FOREGROUND
        } else {
            USE_BACKGROUND
        };
        let rgb = parse_rgb(&get_text(window, field)).unwrap_or(0);
        let mut dialog = CHOOSECOLORW {
            lStructSize: std::mem::size_of::<CHOOSECOLORW>() as u32,
            hwndOwner: window,
            rgbResult: swap_red_blue(rgb),
            lpCustColors: self.custom_colors.as_mut_ptr(),
            Flags: CC_FULLOPEN | CC_RGBINIT,
            ..Default::default()
        };
        if unsafe { ChooseColorW(&mut dialog) } != 0 {
            set_text(
                window,
                field,
                &format!("{:06X}", swap_red_blue(dialog.rgbResult)),
            );
            send(window, checked, BM_SETCHECK, BST_CHECKED as usize, 0);
            self.flush(window)?;
        } else {
            let error = unsafe { CommDlgExtendedError() };
            if error != 0 {
                return Err(io::Error::other(format!(
                    "The color picker failed ({error:#x})."
                )));
            }
        }
        Ok(())
    }

    fn select(&mut self, window: HWND, control: i32) -> io::Result<()> {
        self.flush(window)?;
        let message = if control == STYLES {
            LB_GETCURSEL
        } else {
            CB_GETCURSEL
        };
        let Ok(index) = usize::try_from(send(window, control, message, 0, 0)) else {
            return Ok(());
        };
        match control {
            THEMES if index < self.drafts.len() => {
                if self.drafts[index].is_none() {
                    self.drafts[index] = Some(Catalog::parse(&self.sources[index].xml()?)?);
                }
                self.theme = index;
                self.group = 0;
                self.style = 0;
                self.apply()?;
                self.populate_groups(window)?;
            }
            LANGUAGES if index < self.catalog().groups.len() => {
                self.group = index;
                self.style = 0;
                self.populate_styles(window)?;
            }
            STYLES if index < self.catalog().groups[self.group].styles.len() => {
                self.style = index;
                self.load_style(window)?;
            }
            _ => {}
        }
        Ok(())
    }

    fn command(&mut self, window: HWND, id: i32, code: u16) -> io::Result<bool> {
        match id {
            IDOK => {
                self.flush(window)?;
                if self.drafts.iter().enumerate().any(|(index, draft)| index != self.theme && draft.as_ref().is_some_and(Catalog::has_changes)) {
                    let message = wide("Other themes have unsaved drafts. Save and Close saves the selected theme only. Continue?");
                    if unsafe { crate::confirmation::message_box(window, message.as_ptr(), w!("NoteX"), MB_OKCANCEL | MB_ICONWARNING) } != IDOK { return Ok(true); }
                }
                let xml = if self.theme != 0 || self.catalog().has_changes() {
                    let result = self.catalog().render()?;
                    Theme::from_xml(&result)?;
                    Some(result)
                } else {
                    None
                };
                if xml.is_some() || self.overrides != self.original_overrides {
                    self.result = Some(Changes {
                        xml,
                        overrides: self.overrides,
                    });
                }
                unsafe { EndDialog(window, IDOK as isize) };
            }
            THEMES | LANGUAGES if code == CBN_SELCHANGE as u16 => self.select(window, id)?,
            STYLES if code == LBN_SELCHANGE as u16 => self.select(window, id)?,
            PICK_FOREGROUND | PICK_BACKGROUND => self.choose_color(window, id)?,
            TRANSPARENT | OPACITY if id == TRANSPARENT || code == EN_CHANGE as u16 => self.transparency(window)?,
            OPEN_PREFERENCES => {
                self.flush(window)?;
                if self.drafts.iter().flatten().any(Catalog::has_changes) || self.overrides != self.original_overrides {
                    let message = wide("Open Preferences and discard unsaved style previews?");
                    if unsafe { crate::confirmation::message_box(window, message.as_ptr(), w!("NoteX"), MB_OKCANCEL | MB_ICONWARNING) } != IDOK { return Ok(true); }
                }
                self.preferences_requested = true;
                unsafe { EndDialog(window, IDCANCEL as isize) };
            }
            OVERRIDE_HELP => {
                let message = wide("Global override applies only the properties enabled by these checkboxes to every language style. Unchecked properties retain their language-specific values. The default style supplies properties that a language does not define.");
                unsafe { crate::confirmation::message_box(window, message.as_ptr(), w!("NoteX"), MB_OK | MB_ICONINFORMATION) };
            }
            FONT_NAME if matches!(code, value if value == CBN_EDITCHANGE as u16 || value == CBN_SELCHANGE as u16) => { unsafe { SetTimer(window, PREVIEW_TIMER, 140, None) }; }
            USE_FOREGROUND | USE_BACKGROUND | BOLD | ITALIC | UNDERLINE => self.flush(window)?,
            OVERRIDE_FOREGROUND..=OVERRIDE_UNDERLINE => self.flush(window)?,
            EXTENSIONS | FOREGROUND | BACKGROUND | FONT_NAME | FONT_SIZE | USER_WORDS
                if code == EN_CHANGE as u16 =>
            {
                unsafe { SetTimer(window, PREVIEW_TIMER, 140, None) };
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn restore_selection(&self, window: HWND) {
        send(window, THEMES, CB_SETCURSEL, self.theme, 0);
        send(window, LANGUAGES, CB_SETCURSEL, self.group, 0);
        send(window, STYLES, LB_SETCURSEL, self.style, 0);
    }

    fn transparency(&self, window: HWND) -> io::Result<()> {
        let enabled = send(window, TRANSPARENT, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
        unsafe { EnableWindow(GetDlgItem(window, OPACITY), enabled.into()) };
        let opacity = get_text(window, OPACITY).parse::<u32>().ok().filter(|value| (20..=100).contains(value));
        let Some(opacity) = opacity else { return Ok(()); };
        unsafe {
            let previous = GetWindowLongPtrW(window, GWL_EXSTYLE);
            SetWindowLongPtrW(window, GWL_EXSTYLE, if enabled { previous | WS_EX_LAYERED as isize } else { previous & !(WS_EX_LAYERED as isize) });
            if enabled && SetLayeredWindowAttributes(window, 0, (opacity * 255 / 100) as u8, LWA_ALPHA) == 0 { return Err(io::Error::last_os_error()); }
            RedrawWindow(window, null(), std::ptr::null_mut(), 0x0085);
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
    if message == WM_CLOSE || (message == WM_COMMAND && wparam as u16 == IDCANCEL as u16) {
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
    let pointer = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) };
    let Some(dialog) = (unsafe { (pointer as *const RefCell<Dialog<'_>>).as_ref() }) else {
        return 0;
    };
    let Ok(mut dialog) = dialog.try_borrow_mut() else {
        return 0;
    };
    if message == WM_TIMER && wparam == PREVIEW_TIMER {
        // Partially entered colors may be temporarily invalid.
        let _ = dialog.flush(window);
        return 1;
    }
    let result = if message == WM_INITDIALOG {
        dialog.initialize(window).map(|()| true)
    } else {
        dialog.command(window, (wparam & 0xffff) as i32, (wparam >> 16) as u16)
    };
    match result {
        Ok(handled) => handled.into(),
        Err(error) => {
            dialog.restore_selection(window);
            let message = wide(&error.to_string());
            unsafe { crate::confirmation::message_box(window, message.as_ptr(), w!("NoteX"), MB_OK | MB_ICONERROR) };
            1
        }
    }
}

fn swap_red_blue(rgb: u32) -> u32 {
    (rgb & 0xff00) | ((rgb & 0xff) << 16) | ((rgb >> 16) & 0xff)
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}

fn send(window: HWND, id: i32, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { SendMessageW(GetDlgItem(window, id), message, wparam, lparam) }
}

fn add_item(window: HWND, id: i32, message: u32, value: &str) {
    let value = wide(value);
    send(window, id, message, 0, value.as_ptr() as isize);
}

fn set_text(window: HWND, id: i32, value: &str) {
    let value = wide(value);
    unsafe { SetDlgItemTextW(window, id, value.as_ptr()) };
}

fn show_control(window: HWND, id: i32, visible: bool) {
    unsafe {
        ShowWindow(
            GetDlgItem(window, id),
            if visible { SW_SHOW } else { SW_HIDE },
        )
    };
}

fn get_text(window: HWND, id: i32) -> String {
    let control = unsafe { GetDlgItem(window, id) };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0);
    let mut units = vec![0u16; length as usize + 1];
    let copied = unsafe { GetWindowTextW(control, units.as_mut_ptr(), units.len() as i32) }.max(0);
    String::from_utf16_lossy(&units[..copied as usize])
}

fn installed_fonts(window: HWND) -> BTreeSet<String> {
    unsafe extern "system" fn collect(font: *const LOGFONTW, _: *const TEXTMETRICW, _: u32, data: isize) -> i32 {
        let Some(font) = (unsafe { font.as_ref() }) else { return 1; };
        let length = font.lfFaceName.iter().position(|unit| *unit == 0).unwrap_or(font.lfFaceName.len());
        let name = String::from_utf16_lossy(&font.lfFaceName[..length]);
        if !name.is_empty() && !name.starts_with('@') { unsafe { &mut *(data as *mut BTreeSet<String>) }.insert(name); }
        1
    }
    let mut names = BTreeSet::new();
    unsafe {
        let dc = GetDC(window);
        if !dc.is_null() {
            let font = LOGFONTW { lfCharSet: DEFAULT_CHARSET, ..Default::default() };
            EnumFontFamiliesExW(dc, &font, Some(collect), (&raw mut names) as isize, 0);
            ReleaseDC(window, dc);
        }
    }
    names
}

fn dialog_template(locale: &'static crate::localization::Locale) -> Vec<u32> {
    // Two columns: language and style lists on the left, the selected style's
    // properties on the right. Language keywords and global overrides share rows.
    let mut dialog = crate::dialog_layout::Template::modal(
        locale.dialog_label("StyleConfig", 0, "Style Configurator"),
        [388, 320],
        locale.rtl,
    );
    let visible = WS_CHILD | WS_VISIBLE;
    let tab = visible | WS_TABSTOP;
    let combo = tab | WS_VSCROLL | CBS_DROPDOWNLIST as u32;
    let edit = tab | WS_BORDER | ES_AUTOHSCROLL as u32;
    let check = tab | BS_AUTOCHECKBOX as u32;
    let controls = [
        (THEME_LABEL, [8, 10, 44, 10], visible, 0x82, "&Theme"),
        (THEMES, [54, 8, 326, 152], combo, 0x85, ""),
        (LANGUAGE_LABEL, [8, 28, 148, 10], visible, 0x82, "&Language"),
        (LANGUAGES, [8, 40, 148, 135], combo, 0x85, ""),
        (STYLES_LABEL, [8, 60, 148, 10], visible, 0x82, "&Style"),
        (
            STYLES,
            [8, 72, 148, 170],
            tab | WS_BORDER | WS_VSCROLL | LBS_NOTIFY as u32,
            0x83,
            "",
        ),
        (
            EXTENSIONS_LABEL,
            [164, 28, 216, 10],
            visible,
            0x82,
            "User file &extensions",
        ),
        (EXTENSIONS, [164, 40, 216, 14], edit, 0x81, ""),
        (
            USE_FOREGROUND,
            [164, 61, 96, 12],
            check,
            0x80,
            "Use &foreground",
        ),
        (FOREGROUND, [264, 60, 60, 14], edit, 0x81, ""),
        (PICK_FOREGROUND, [330, 60, 50, 14], tab, 0x80, "Color…"),
        (
            USE_BACKGROUND,
            [164, 79, 96, 12],
            check,
            0x80,
            "Use &background",
        ),
        (BACKGROUND, [264, 78, 60, 14], edit, 0x81, ""),
        (PICK_BACKGROUND, [330, 78, 50, 14], tab, 0x80, "Color…"),
        (FONT_LABEL, [164, 98, 160, 10], visible, 0x82, "Font &name"),
        (SIZE_LABEL, [330, 98, 50, 10], visible, 0x82, "Si&ze"),
        (FONT_NAME, [164, 110, 160, 128], tab | WS_VSCROLL | CBS_DROPDOWN as u32, 0x85, ""),
        (
            FONT_SIZE,
            [330, 110, 50, 14],
            edit | ES_NUMBER as u32,
            0x81,
            "",
        ),
        (BOLD, [164, 130, 56, 12], check, 0x80, "B&old"),
        (ITALIC, [224, 130, 56, 12], check, 0x80, "&Italic"),
        (UNDERLINE, [284, 130, 96, 12], check, 0x80, "&Underline"),
        (
            USER_WORDS_LABEL,
            [164, 148, 216, 10],
            visible,
            0x82,
            "User &keywords",
        ),
        (
            USER_WORDS,
            [164, 160, 216, 44],
            edit | WS_VSCROLL | ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32 | ES_WANTRETURN as u32,
            0x81,
            "",
        ),
        (DEFAULT_EXTENSIONS_LABEL, [8, 246, 148, 10], visible, 0x82, "Default extensions"),
        (DEFAULT_EXTENSIONS, [8, 258, 148, 14], edit | ES_READONLY as u32, 0x81, ""),
        (STYLE_DESCRIPTION, [164, 278, 216, 10], visible | SS_ENDELLIPSIS, 0x82, ""),
        (DEFAULT_WORDS_LABEL, [164, 210, 216, 10], visible, 0x82, "Default keywords"),
        (DEFAULT_WORDS, [164, 222, 216, 50], edit | WS_VSCROLL | ES_MULTILINE as u32 | ES_READONLY as u32, 0x81, ""),
        (OPEN_PREFERENCES, [164, 208, 100, 14], tab, 0x80, "Go to settings"),
        (OVERRIDE_HELP, [164, 226, 216, 14], tab, 0x80, "What is Global override?"),
        (TRANSPARENT, [8, 277, 112, 12], check, 0x80, "Transparency (opacity %)"),
        (OPACITY, [124, 276, 32, 14], edit | ES_NUMBER as u32, 0x81, ""),
        (
            GLOBAL_LABEL,
            [164, 148, 216, 10],
            visible,
            0x82,
            "Apply these properties to all text styles",
        ),
        (
            OVERRIDE_FOREGROUND,
            [164, 160, 70, 12],
            check,
            0x80,
            "Foreground",
        ),
        (
            OVERRIDE_BACKGROUND,
            [238, 160, 73, 12],
            check,
            0x80,
            "Background",
        ),
        (OVERRIDE_FONT, [313, 160, 67, 12], check, 0x80, "Font name"),
        (OVERRIDE_SIZE, [164, 174, 70, 12], check, 0x80, "Font size"),
        (OVERRIDE_BOLD, [238, 174, 73, 12], check, 0x80, "Bold"),
        (OVERRIDE_ITALIC, [313, 174, 67, 12], check, 0x80, "Italic"),
        (
            OVERRIDE_UNDERLINE,
            [164, 188, 73, 12],
            check,
            0x80,
            "Underline",
        ),
        (
            IDOK,
            [256, 298, 70, 14],
            tab | BS_DEFPUSHBUTTON as u32,
            0x80,
            "&Save and Close",
        ),
        (IDCANCEL, [330, 298, 50, 14], tab, 0x80, "Cancel"),
    ];
    for (id, bounds, style, class, fallback) in controls {
        let original = match id {
            IDOK => Some(("StyleConfig",2301)), IDCANCEL => Some(("StyleConfig",2)),
            THEME_LABEL => Some(("StyleConfig",2306)), TRANSPARENT => Some(("StyleConfig",2303)),
            LANGUAGE_LABEL => Some(("StyleConfig/SubDialog",2225)), STYLES_LABEL => Some(("StyleConfig/SubDialog",2211)),
            EXTENSIONS_LABEL => Some(("StyleConfig/SubDialog",2216)), DEFAULT_EXTENSIONS_LABEL => Some(("StyleConfig/SubDialog",2214)),
            FONT_LABEL => Some(("StyleConfig/SubDialog",2208)), SIZE_LABEL => Some(("StyleConfig/SubDialog",2209)),
            USE_FOREGROUND => Some(("StyleConfig/SubDialog",2206)), USE_BACKGROUND => Some(("StyleConfig/SubDialog",2207)),
            BOLD => Some(("StyleConfig/SubDialog",2204)), ITALIC => Some(("StyleConfig/SubDialog",2205)), UNDERLINE => Some(("StyleConfig/SubDialog",2218)),
            DEFAULT_WORDS_LABEL => Some(("StyleConfig/SubDialog",2219)), USER_WORDS_LABEL => Some(("StyleConfig/SubDialog",2221)),
            OVERRIDE_FOREGROUND..=OVERRIDE_UNDERLINE => Some(("StyleConfig/SubDialog",(id-OVERRIDE_FOREGROUND+2226) as u16)),
            OPEN_PREFERENCES => Some(("StyleConfig/SubDialog",2234)), OVERRIDE_HELP => Some(("StyleConfig/SubDialog",2235)),
            _ => None,
        };
        let label = original.map_or(fallback, |(tag,id)| locale.dialog_label(tag,id,fallback));
        dialog.control(id as u16, class, style, bounds, label);
    }
    dialog.finish()
}


#[cfg(test)]
mod layout_tests {
    use super::*;

    unsafe extern "system" fn procedure(_: HWND, _: u32, _: usize, _: isize) -> isize {
        0
    }

    #[test]
    fn template_keeps_control_ids_and_the_original_translation_keys() {
        let korean = crate::localization::find("korean").unwrap();
        let template = dialog_template(korean);
        unsafe {
            let window = CreateDialogIndirectParamW(
                GetModuleHandleW(null()),
                template.as_ptr().cast(),
                std::ptr::null_mut(),
                Some(procedure),
                0,
            );
            assert!(!window.is_null());
            for id in (THEMES..=SIZE_LABEL).chain([IDOK, IDCANCEL]) {
                assert!(!GetDlgItem(window, id).is_null(), "control {id} exists");
            }
            let label = |id| {
                let mut units = [0; 128];
                let count = GetDlgItemTextW(window, id, units.as_mut_ptr(), units.len() as i32);
                String::from_utf16_lossy(&units[..count as usize])
            };
            // Labels come from the original dialog tags and resource IDs.
            assert_eq!(label(IDOK), korean.dialog_label("StyleConfig", 2301, ""));
            assert_eq!(label(IDCANCEL), korean.dialog_label("StyleConfig", 2, ""));
            assert_eq!(label(DEFAULT_EXTENSIONS_LABEL), korean.dialog_label("StyleConfig/SubDialog", 2214, ""));
            assert_eq!(label(OVERRIDE_UNDERLINE), korean.dialog_label("StyleConfig/SubDialog", 2232, ""));
            for id in [IDOK, IDCANCEL, DEFAULT_EXTENSIONS_LABEL, OVERRIDE_UNDERLINE] {
                assert!(!label(id).is_empty(), "control {id} is translated");
            }
            DestroyWindow(window);
        }
    }
}
