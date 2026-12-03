use std::ffi::OsString;
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::dark_mode::Mode;
use crate::document::Encoding;
use crate::editor::{Editor, OverrideFlags};
use crate::editor_settings::{NewDocument, Newline};
use crate::recovery_settings::BackupMode;
use crate::session_xml::{local_absolute, local_metadata};
use crate::shortcuts_xml::{self, Element};

#[derive(Clone, Copy, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct LanguageMenu {
    pub compact: bool,
    excluded: [u8; 13],
}

impl Default for LanguageMenu {
    fn default() -> Self {
        Self {
            compact: true,
            excluded: [0; 13],
        }
    }
}

impl LanguageMenu {
    fn slot(id: &str) -> Option<usize> {
        let legacy = Editor::legacy_language_id(None, Some(id));
        let index = usize::try_from(legacy).ok()?;
        (index < 13 * 8 && Editor::language_id_from_legacy(legacy) == Some(id)).then_some(index)
    }

    pub fn is_managed(id: &str) -> bool {
        Self::slot(id).is_some()
    }

    pub fn includes(self, id: &str) -> bool {
        Self::slot(id).is_none_or(|index| self.excluded[index / 8] & (1 << (index % 8)) == 0)
    }

    pub fn set_included(&mut self, id: &str, included: bool) {
        if let Some(index) = Self::slot(id) {
            let group = &mut self.excluded[index / 8];
            let flag = 1 << (index % 8);
            if included {
                *group &= !flag;
            } else {
                *group |= flag;
            }
        }
    }

    fn from_xml(entry: &Element<'_>) -> io::Result<Self> {
        let mut menu = Self {
            compact: yes_no(entry, "langMenuCompact")?.unwrap_or(true),
            ..Self::default()
        };
        for (index, group) in menu.excluded.iter_mut().enumerate() {
            // Original files store eight LangType flags in each decimal mask.
            *group = entry.number(&format!("gr{index}"))?.unwrap_or(0);
        }
        Ok(menu)
    }
}

#[derive(Default)]
pub struct Defaults {
    pub new_document: NewDocument,
    pub default_udl: Option<String>,
    pub indent_mode: Option<crate::auto_indent::Mode>,
    pub tab_width: Option<u8>,
    pub insert_spaces: Option<bool>,
    pub backspace_unindent: Option<bool>,
    pub sql_backslash_escapes: Option<bool>,
    pub completion: Option<crate::completion::Settings>,
    pub pairs: Option<crate::matching_pairs::Settings>,
    pub style_overrides: Option<OverrideFlags>,
    pub url_mode: Option<crate::url_links::Mode>,
    pub change_history: Option<crate::change_history::Mode>,
    pub detect_encoding: Option<bool>,
    pub appearance: Option<Mode>,
    pub tray_mode: Option<crate::tray::Mode>,
    pub hide_tab_bars: Option<bool>,
    pub tab_multiline: Option<bool>,
    pub tab_vertical: Option<bool>,
    pub drag_tabs: Option<bool>,
    pub double_click_closes_tab: Option<bool>,
    pub quit_on_empty: Option<bool>,
    pub drop_folder_open_files: Option<bool>,
    pub tab_label_limit: Option<u16>,
    pub tab_buttons: crate::tab_drag::Buttons,
    pub language_menu: LanguageMenu,
    pub view_options: crate::view_settings::Options,
    pub constant_line_number_width: Option<bool>,
    pub bars: crate::view_mode::Bars,
    pub toolbar_icons: crate::toolbar_icons::Choice,
    pub toolbar_icon_sets: [Option<crate::toolbar_icons::Choice>; 2],
    pub remember_session: Option<bool>,
    pub session_extension: Option<String>,
    pub keep_unavailable: Option<bool>,
    pub snapshot: Option<bool>,
    pub snapshot_interval_ms: Option<u64>,
    pub backup_mode: Option<BackupMode>,
    pub open_save_directory: Option<OpenSaveDirectory>,
    pub save_all_types: Option<bool>,
    pub sort_function_list: Option<bool>,
    pub show_function_list: Option<bool>,
    pub keep_function_list_no_session: Option<bool>,
    pub save_all_confirm: Option<bool>,
    pub word_wrap: Option<bool>,
    pub character_marks: crate::view_settings::CharacterMarks,
    pub zoom: crate::editor_settings::ViewZoom,
    pub external_reload: Option<crate::external_reload::Policy>,
    pub large_files: crate::editor_settings::LargeFiles,
    custom_backup_directory: Option<String>,
}

pub struct OpenSaveDirectory {
    pub policy: Option<u8>,
    pub fixed: Option<String>,
    pub last: Option<String>,
}

impl Defaults {
    pub fn backup_directory(&self, profile: &Path) -> Option<PathBuf> {
        let directory = self.custom_backup_directory.as_deref()?;
        if directory.is_empty() || directory.contains('\0') {
            return None;
        }
        let expanded = crate::run_commands::expand_environment(directory).ok()?;
        if expanded.is_empty() {
            return None;
        }
        let directory = PathBuf::from(OsString::from_wide(&expanded));
        let profile = std::path::absolute(profile).ok()?;
        let path = local_absolute(&directory, Some(&profile)).ok()?;
        if local_metadata(&path)
            .ok()?
            .is_some_and(|info| !info.is_dir())
        {
            return None;
        }
        Some(path)
    }
}

pub fn load(profile: &Path) -> io::Result<Defaults> {
    shortcuts_xml::read_profile(profile, "config.xml", |root| {
        let mut defaults = Defaults::default();
        let Some(configs) = root.children("GUIConfigs").next() else {
            return Ok(defaults);
        };
        for entry in configs.children("GUIConfig") {
            match entry.attribute("name")?.as_deref() {
                Some("NewDocDefaultSettings") => {
                    defaults.default_udl = entry.attribute("udl")?.filter(|name| !name.is_empty());
                    defaults.new_document = new_document(entry, defaults.default_udl.is_some())?;
                }
                Some("MaintainIndent" | "MaitainIndent") => {
                    use crate::auto_indent::Mode;
                    defaults.indent_mode = Some(match entry.text.trim() {
                        "no" | "0" => Mode::None,
                        "2" => Mode::Basic,
                        _ => Mode::Advanced,
                    });
                }
                Some("TabSetting") => {
                    defaults.tab_width = entry
                        .number::<i32>("size")?
                        .filter(|size| *size > 0)
                        .map(|size| size.min(32) as u8);
                    defaults.insert_spaces = yes_no(entry, "replaceBySpace")?;
                    defaults.backspace_unindent = yes_no(entry, "backspaceUnindent")?;
                }
                Some("auto-completion") => defaults.completion = Some(completion(entry)?),
                Some("auto-insert") => defaults.pairs = Some(pairs(entry)?),
                Some("globalOverride") => {
                    let enabled = |attribute| -> io::Result<bool> {
                        Ok(yes_no(entry, attribute)?.unwrap_or_default())
                    };
                    defaults.style_overrides = Some(OverrideFlags {
                        foreground: enabled("fg")?,
                        background: enabled("bg")?,
                        font: enabled("font")?,
                        font_size: enabled("fontSize")?,
                        bold: enabled("bold")?,
                        italic: enabled("italic")?,
                        underline: enabled("underline")?,
                    });
                }
                Some("URL") => {
                    defaults.url_mode = entry
                        .text
                        .trim()
                        .parse()
                        .ok()
                        .and_then(crate::url_links::Mode::from_legacy);
                }
                Some("DarkMode") => {
                    defaults.appearance = if yes_no(entry, "enableWindowsMode")? == Some(true) {
                        Some(Mode::FollowWindows)
                    } else {
                        yes_no(entry, "enable")?
                            .map(|enable| if enable { Mode::Dark } else { Mode::Light })
                    };
                    for (index, attribute) in ["lightToolBarIconSet", "darkToolBarIconSet"]
                        .into_iter()
                        .enumerate()
                    {
                        defaults.toolbar_icon_sets[index] = entry
                            .attribute(attribute)?
                            .and_then(|value| value.parse::<usize>().ok())
                            .and_then(|choice| {
                                crate::toolbar_icons::Choice::CHOICES.get(choice).copied()
                            });
                    }
                }
                Some("ToolBar") => {
                    defaults.bars.hide_toolbar = yes_no(entry, "visible")? == Some(false);
                    defaults.toolbar_icons = crate::toolbar_icons::Choice::from_legacy(&entry.text);
                }
                Some("TrayIcon") => {
                    defaults.tray_mode = Some(match entry.text.trim() {
                        "yes" | "1" => crate::tray::Mode::Minimize,
                        "2" => crate::tray::Mode::Close,
                        "3" => crate::tray::Mode::MinimizeAndClose,
                        _ => crate::tray::Mode::None,
                    });
                }
                Some("StatusBar") => defaults.bars.hide_status = entry.text.trim() == "hide",
                Some("MenuBar") => defaults.bars.hide_menu = entry.text.trim() == "hide",
                Some("TabBar") => {
                    defaults.hide_tab_bars = yes_no(entry, "hide")?;
                    defaults.tab_multiline = yes_no(entry, "multiLine")?;
                    defaults.tab_vertical = yes_no(entry, "vertical")?;
                    defaults.drag_tabs = yes_no(entry, "dragAndDrop")?;
                    defaults.double_click_closes_tab = yes_no(entry, "doubleClick2Close")?;
                    defaults.quit_on_empty = yes_no(entry, "quitOnEmpty")?;
                    defaults.tab_label_limit = entry
                        .number::<u16>("tabCompactLabelLen")?
                        .map(|limit| limit.min(crate::tab_colors::MAX_LABEL_UNITS));
                    defaults.tab_buttons.close = yes_no(entry, "closeButton")?.unwrap_or(true);
                    defaults.tab_buttons.pin = yes_no(entry, "pinButton")?.unwrap_or(true);
                    defaults.tab_buttons.inactive =
                        yes_no(entry, "buttonsOninactiveTabs")?.unwrap_or_default();
                    defaults.tab_buttons.pinned_only =
                        yes_no(entry, "showOnlyPinnedButton")?.unwrap_or_default();
                }
                Some("langsExcluded") => defaults.language_menu = LanguageMenu::from_xml(entry)?,
                Some("Caret") => {
                    if let Some(width) = entry.number::<u8>("width")?.filter(|&width| width <= 5) {
                        defaults.view_options.caret_width = width;
                    }
                    if let Some(period) = entry.number("blinkRate")? {
                        defaults.view_options.caret_period = period;
                    }
                }
                Some("ScintillaPrimaryView") => {
                    use crate::change_history::Mode;
                    defaults.change_history =
                        match entry.attribute("isChangeHistoryEnabled")?.as_deref() {
                            Some("no" | "0") => Some(Mode::Off),
                            Some("yes" | "1") => Some(Mode::Margin),
                            Some("2") => Some(Mode::Indicators),
                            Some("3") => Some(Mode::Both),
                            _ => None,
                        };
                    defaults.word_wrap = yes_no(entry, "Wrap")?;
                    defaults.character_marks = crate::view_settings::CharacterMarks {
                        whitespace: entry.attribute("whiteSpaceShow")?.as_deref() == Some("show"),
                        end_of_line: entry.attribute("eolShow")?.as_deref() == Some("show"),
                        nonprinting: entry.attribute("npcShow")?.as_deref() == Some("show"),
                        controls: yes_no(entry, "ccShow")?.unwrap_or_default(),
                    };
                    defaults.zoom = crate::editor_settings::ViewZoom::new(
                        entry.number("zoom")?.unwrap_or_default(),
                        entry.number("zoom2")?.unwrap_or_default(),
                        yes_no(entry, "zoomSync")?.unwrap_or_default(),
                    );
                    defaults.view_options.multi_selection =
                        yes_no(entry, "multiSelection")?.unwrap_or(true);
                    defaults.view_options.column_to_multi = defaults.view_options.multi_selection
                        && yes_no(entry, "columnSel2MultiEdit")?.unwrap_or(true);
                    defaults.view_options.line_copy_cut =
                        yes_no(entry, "lineCopyCutWithoutSelection")?.unwrap_or(true);
                    defaults.view_options.drag_selection =
                        !yes_no(entry, "disableSelectedTextDragDrop")?.unwrap_or(false);
                    defaults.view_options.smooth_font =
                        yes_no(entry, "smoothFont")?.unwrap_or(false);
                    defaults.view_options.border_edge =
                        yes_no(entry, "borderEdge")?.unwrap_or(true);
                    defaults.view_options.fold_markers =
                        crate::view_settings::FoldMarkers::from_legacy(
                            entry.attribute("folderMarkStyle")?.as_deref(),
                        );
                    defaults.view_options.current_line =
                        crate::view_settings::CurrentLine::from_legacy(
                            entry.number("currentLineIndicator")?,
                            entry.attribute("currentLineHilitingShow")?.as_deref(),
                        );
                    defaults.view_options.current_line_frame_width = entry
                        .number::<i32>("currentLineFrameWidth")?
                        .unwrap_or(1)
                        .clamp(1, 6)
                        as u8;
                    defaults.view_options.text_padding = crate::view_settings::TextPadding {
                        left: entry
                            .number::<i32>("paddingLeft")?
                            .unwrap_or(0)
                            .clamp(0, 30) as u8,
                        right: entry
                            .number::<i32>("paddingRight")?
                            .unwrap_or(0)
                            .clamp(0, 30) as u8,
                        distraction_divisor: entry
                            .number::<i32>("distractionFreeDivPart")?
                            .unwrap_or(4)
                            .clamp(3, 9) as u8,
                    };
                    defaults.view_options.show_line_numbers =
                        entry.attribute("lineNumberMargin")?.as_deref() != Some("hide");
                    defaults.view_options.show_bookmark_margin =
                        entry.attribute("bookMarkMargin")?.as_deref() != Some("hide");
                    defaults.view_options.show_indent_guides =
                        entry.attribute("indentGuideLine")?.as_deref() == Some("show");
                    defaults.view_options.eol_appearance =
                        crate::view_settings::EolAppearance::from_legacy(entry.number("eolMode")?);
                    defaults.constant_line_number_width =
                        yes_no(entry, "lineNumberDynamicWidth")?.map(|dynamic| !dynamic);
                    defaults.view_options.scroll_beyond_last_line =
                        yes_no(entry, "scrollBeyondLastLine")?.unwrap_or(true);
                    defaults.view_options.virtual_space =
                        yes_no(entry, "virtualSpace")?.unwrap_or_default();
                    defaults.view_options.wrap_indent =
                        crate::view_settings::WrapIndent::from_legacy(
                            entry.attribute("lineWrapMethod")?.as_deref(),
                        );
                    defaults.view_options.wrap_markers =
                        entry.attribute("wrapSymbolShow")?.as_deref() == Some("show");
                    defaults.view_options.keep_selection_on_right_click =
                        yes_no(entry, "rightClickKeepsSelection")?.unwrap_or_default();
                }
                Some("RememberLastSession") => defaults.remember_session = boolean(&entry.text),
                Some("sessionExt") => defaults.session_extension = Some(entry.text.clone()),
                Some("SaveAllConfirm") => defaults.save_all_confirm = boolean(&entry.text),
                Some("KeepSessionAbsentFileEntries") => {
                    defaults.keep_unavailable = boolean(&entry.text);
                }
                Some("DetectEncoding") => defaults.detect_encoding = boolean(&entry.text),
                Some("Auto-detection") => {
                    defaults.external_reload =
                        Some(crate::external_reload::Policy::from_legacy(&entry.text));
                }
                Some("largeFileRestriction") => {
                    use crate::editor_settings::LargeFiles;
                    let standard = LargeFiles::default();
                    defaults.large_files = LargeFiles {
                        enabled: yes_no(entry, "isEnabled")?.unwrap_or(standard.enabled),
                        threshold_mib: entry
                            .number::<u16>("fileSizeMB")?
                            .filter(|value| (1..=LargeFiles::MAX_THRESHOLD_MIB).contains(value))
                            .unwrap_or(standard.threshold_mib),
                        deactivate_word_wrap: yes_no(entry, "deactivateWordWrap")?
                            .unwrap_or(standard.deactivate_word_wrap),
                        allow_auto_completion: yes_no(entry, "allowAutoCompletion")?
                            .unwrap_or_default(),
                        allow_clickable_links: yes_no(entry, "allowClickableLink")?
                            .unwrap_or_default(),
                    };
                }
                Some("openSaveDir") => {
                    defaults.open_save_directory = Some(OpenSaveDirectory {
                        policy: entry.number("value")?,
                        fixed: entry.attribute("defaultDirPath")?,
                        last: entry.attribute("lastUsedDirPath")?,
                    });
                }
                Some("DockingManager") => {
                    for panel in entry.children("PluginDlg") {
                        if panel.number::<u16>("id")? == Some(44084)
                            && panel.attribute("pluginName")?.as_deref()
                                == Some("Notepad++::InternalFunction")
                        {
                            defaults.show_function_list = yes_no(panel, "isVisible")?;
                            break;
                        }
                    }
                }
                Some("multiInst") => {
                    defaults.keep_function_list_no_session = yes_no(entry, "fuctionList")?;
                }
                Some("MISC") => {
                    defaults.drop_folder_open_files = yes_no(entry, "isFolderDroppedOpenFiles")?;
                    defaults.sql_backslash_escapes =
                        yes_no(entry, "backSlashIsEscapeCharacterForSql")?;
                    defaults.save_all_types = yes_no(entry, "saveDlgExtFilterToAllTypes")?;
                    defaults.sort_function_list = yes_no(entry, "sortFunctionList")?;
                }
                Some("Backup") => {
                    defaults.backup_mode = match entry.number::<u8>("action")? {
                        Some(0) => Some(BackupMode::None),
                        Some(1) => Some(BackupMode::Simple),
                        Some(2) => Some(BackupMode::Verbose),
                        _ => None,
                    };
                    defaults.snapshot = yes_no(entry, "isSnapshotMode")?;
                    defaults.snapshot_interval_ms = entry.number("snapshotBackupTiming")?;
                    // The misspelled attribute is part of the original schema.
                    defaults.custom_backup_directory =
                        if yes_no(entry, "useCustumDir")? == Some(true) {
                            entry.attribute("dir")?
                        } else {
                            None
                        };
                }
                _ => {}
            }
        }
        Ok(defaults)
    })
}

fn completion(entry: &Element<'_>) -> io::Result<crate::completion::Settings> {
    use crate::completion::{CompletionMode, Settings};
    let defaults = Settings::default();
    Ok(Settings {
        mode: match entry.number::<u8>("autoCAction")? {
            Some(0) => None,
            Some(1) => Some(CompletionMode::Language),
            Some(2) => Some(CompletionMode::Document),
            Some(3) => Some(CompletionMode::Combined),
            _ => defaults.mode,
        },
        trigger_chars: entry
            .number::<i32>("triggerFromNbChar")?
            .map_or(defaults.trigger_chars, |value| value.clamp(1, 9) as u8),
        ignore_numbers: yes_no(entry, "autoCIgnoreNumbers")?.unwrap_or(defaults.ignore_numbers),
        accept_enter: yes_no(entry, "insertSelectedItemUseENTER")?.unwrap_or(defaults.accept_enter),
        accept_tab: yes_no(entry, "insertSelectedItemUseTAB")?.unwrap_or(defaults.accept_tab),
        brief: yes_no(entry, "autoCBrief")?.unwrap_or(defaults.brief),
        call_tips: yes_no(entry, "funcParams")?.unwrap_or(defaults.call_tips),
    })
}

fn pairs(entry: &Element<'_>) -> io::Result<crate::matching_pairs::Settings> {
    let enabled =
        |attribute| -> io::Result<bool> { Ok(yes_no(entry, attribute)?.unwrap_or_default()) };
    let mut settings = crate::matching_pairs::Settings {
        parentheses: enabled("parentheses")?,
        brackets: enabled("brackets")?,
        braces: enabled("curlyBrackets")?,
        single_quotes: enabled("quotes")?,
        double_quotes: enabled("doubleQuotes")?,
        tags: enabled("htmlXmlTag")?,
        ..Default::default()
    };
    let mut slots = settings.custom.iter_mut();
    for pair in entry.children("UserDefinePair") {
        let character = |attribute| -> io::Result<Option<char>> {
            Ok(pair
                .number::<u8>(attribute)?
                .filter(|value| (32..127).contains(value))
                .map(char::from))
        };
        if let (Some(open), Some(close)) = (character("open")?, character("close")?) {
            let Some(slot) = slots.next() else { break };
            *slot = Some((open, close));
        }
    }
    Ok(settings)
}

fn new_document(entry: &Element<'_>, has_udl: bool) -> io::Result<NewDocument> {
    let newline = match entry.number::<u8>("format")? {
        Some(1) => Newline::Cr,
        Some(2) => Newline::Lf,
        _ => Newline::CrLf,
    };
    let code_page = entry
        .number::<u16>("codepage")?
        .and_then(Encoding::from_code_page);
    let encoding = match code_page {
        Some(encoding) => encoding,
        None => match entry.number::<u8>("encoding")? {
            Some(0) => match Encoding::system_ansi() {
                // Upstream uses BOM UTF-8 when Windows' active ANSI code page is UTF-8.
                Encoding::Ansi(65001) => Encoding::Utf8Bom,
                ansi => ansi,
            },
            Some(1) => Encoding::Utf8Bom,
            Some(2) => Encoding::Utf16Be,
            Some(3) => Encoding::Utf16Le,
            Some(6) => Encoding::Utf16BeNoBom,
            Some(7) => Encoding::Utf16LeNoBom,
            _ => Encoding::Utf8,
        },
    };
    let language_id = entry
        .number::<i16>("lang")?
        .filter(|&id| {
            Editor::language_id_from_legacy(id.into()).is_some()
                || (has_udl && id == crate::editor::UserLanguage::legacy_id() as i16)
        })
        .unwrap_or_default();
    Ok(NewDocument {
        newline,
        encoding,
        language_id,
        use_first_line_as_name: yes_no(entry, "useContentAsTabName")?.unwrap_or_default(),
        add_document_on_startup: yes_no(entry, "addNewDocumentOnStartup")?.unwrap_or_default(),
        open_ascii_as_ansi: yes_no(entry, "openAnsiAsUTF8")? == Some(false),
    })
}

fn yes_no(element: &Element<'_>, attribute: &str) -> io::Result<Option<bool>> {
    Ok(element.attribute(attribute)?.as_deref().and_then(boolean))
}

fn boolean(text: &str) -> Option<bool> {
    match text.trim() {
        "yes" => Some(true),
        "no" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{self, File};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    struct Profile(PathBuf);
    static NEXT_PROFILE: AtomicU64 = AtomicU64::new(0);

    impl Profile {
        fn create() -> io::Result<Self> {
            let nonce = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "notex-legacy-settings-{}-{nonce}-{}",
                std::process::id(),
                NEXT_PROFILE.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path)?;
            Ok(Self(path))
        }

        fn write(&self, xml: &str) -> io::Result<()> {
            fs::write(self.0.join("config.xml"), xml)
        }
    }

    impl Drop for Profile {
        fn drop(&mut self) {
            let _ = fs::remove_file(self.0.join("config.xml"));
            let _ = fs::remove_dir(&self.0);
        }
    }

    #[test]
    fn imports_original_tray_modes_without_writing() -> io::Result<()> {
        let profile = Profile::create()?;
        for (value, expected) in [
            ("no", crate::tray::Mode::None), ("0", crate::tray::Mode::None),
            ("yes", crate::tray::Mode::Minimize), ("1", crate::tray::Mode::Minimize),
            ("2", crate::tray::Mode::Close), ("3", crate::tray::Mode::MinimizeAndClose),
            ("invalid", crate::tray::Mode::None),
        ] {
            let xml = format!("<NotepadPlus><GUIConfigs><GUIConfig name=\"TrayIcon\">{value}</GUIConfig></GUIConfigs></NotepadPlus>");
            profile.write(&xml)?;
            assert_eq!(load(&profile.0)?.tray_mode, Some(expected));
            assert_eq!(fs::read_to_string(profile.0.join("config.xml"))?, xml);
        }
        Ok(())
    }

    #[test]
    fn imports_supported_original_gui_defaults_without_writing() -> io::Result<()> {
        let profile = Profile::create()?;
        let xml = r#"<NotepadPlus><GUIConfigs>
            <GUIConfig name="NewDocDefaultSettings" format="2" encoding="4" lang="2" codepage="949"
                useContentAsTabName="yes" addNewDocumentOnStartup="yes" openAnsiAsUTF8="no"/>
            <GUIConfig name="RememberLastSession">no</GUIConfig>
            <GUIConfig name="KeepSessionAbsentFileEntries">yes</GUIConfig>
            <GUIConfig name="Backup" action="2" useCustumDir="yes" dir="archive\a &amp; b"
                isSnapshotMode="yes" snapshotBackupTiming="7250"/>
            <GUIConfig name="DarkMode" enable="no" enableWindowsMode="yes"/>
            <GUIConfig name="ToolBar" visible="no">large</GUIConfig>
            <GUIConfig name="StatusBar">hide</GUIConfig>
            <GUIConfig name="MenuBar">hide</GUIConfig>
            <GUIConfig name="TabBar" hide="yes" dragAndDrop="no" doubleClick2Close="yes"
                tabCompactLabelLen="24"/>
            <GUIConfig name="langsExcluded" gr0="8" gr2="64" gr3="256" langMenuCompact="no"/>
            <GUIConfig name="Caret" width="5" blinkRate="0"/>
            <GUIConfig name="ScintillaPrimaryView" scrollBeyondLastLine="no" virtualSpace="yes"
                lineWrapMethod="indent" rightClickKeepsSelection="yes" currentLineIndicator="2"
                currentLineHilitingShow="hide" currentLineFrameWidth="9"/>
        </GUIConfigs></NotepadPlus>"#;
        profile.write(xml)?;
        let settings = load(&profile.0)?;

        assert!(settings.new_document.newline == Newline::Lf);
        assert_eq!(settings.new_document.encoding, Encoding::Windows949);
        assert_eq!(settings.new_document.language_id, 2);
        assert!(settings.new_document.use_first_line_as_name);
        assert!(settings.new_document.add_document_on_startup);
        assert!(settings.new_document.open_ascii_as_ansi);
        assert_eq!(settings.appearance, Some(Mode::FollowWindows));
        assert!(settings.bars.hide_toolbar && settings.bars.hide_status && settings.bars.hide_menu);
        assert_eq!(settings.hide_tab_bars, Some(true));
        assert_eq!(settings.drag_tabs, Some(false));
        assert_eq!(settings.double_click_closes_tab, Some(true));
        assert_eq!(settings.tab_label_limit, Some(24));
        assert!(!settings.language_menu.compact);
        assert!(!settings.language_menu.includes("cpp"));
        assert!(!settings.language_menu.includes("python"));
        assert!(settings.language_menu.includes("normal"));
        assert!(settings.language_menu.includes("rust"));
        assert_eq!(settings.view_options.caret_width, 5);
        assert_eq!(settings.view_options.caret_period, 0);
        assert!(!settings.view_options.scroll_beyond_last_line);
        assert!(settings.view_options.virtual_space);
        assert!(settings.view_options.wrap_indent == crate::view_settings::WrapIndent::Indented);
        assert!(settings.view_options.keep_selection_on_right_click);
        assert!(settings.view_options.current_line == crate::view_settings::CurrentLine::Off);
        assert_eq!(settings.view_options.current_line_frame_width, 6);
        assert_eq!(settings.remember_session, Some(false));
        assert_eq!(settings.keep_unavailable, Some(true));
        assert_eq!(settings.snapshot, Some(true));
        assert_eq!(settings.snapshot_interval_ms, Some(7250));
        assert_eq!(settings.backup_mode, Some(BackupMode::Verbose));
        let backup = settings.backup_directory(&profile.0).unwrap();
        assert_eq!(backup, profile.0.join(r"archive\a & b"));
        assert!(!backup.exists());
        assert_eq!(fs::read_to_string(profile.0.join("config.xml"))?, xml);
        Ok(())
    }

    #[test]
    fn validates_custom_directory_and_ignores_unsupported_values() -> io::Result<()> {
        let profile = Profile::create()?;
        let defaults = load(&profile.0)?;
        assert!(defaults.new_document == NewDocument::default());
        assert_eq!(defaults.remember_session, None);
        assert_eq!(defaults.backup_directory(&profile.0), None);

        for path in [
            r"\\server\share",
            r"\\.\C:\device",
            r"C:drive-relative",
            r"\root-relative",
            r"folder\..\escape",
            "NUL.txt",
        ] {
            let defaults = Defaults {
                custom_backup_directory: Some(path.into()),
                ..Defaults::default()
            };
            assert_eq!(defaults.backup_directory(&profile.0), None, "{path}");
        }

        profile.write(
            r#"<NotepadPlus><GUIConfigs>
                <GUIConfig name="NewDocDefaultSettings" format="1" encoding="2" lang="30000" codepage="-1"/>
                <GUIConfig name="Backup" action="10" useCustumDir="no" dir="backups"
                    isSnapshotMode="no" snapshotBackupTiming="invalid"/>
                <GUIConfig name="DarkMode" enable="yes" enableWindowsMode="no"/>
            </GUIConfigs></NotepadPlus>"#,
        )?;
        let settings = load(&profile.0)?;
        assert!(settings.new_document.newline == Newline::Cr);
        assert_eq!(settings.new_document.encoding, Encoding::Utf16Be);
        assert_eq!(settings.new_document.language_id, 0);
        assert_eq!(settings.backup_mode, None);
        assert_eq!(settings.snapshot, Some(false));
        assert_eq!(settings.snapshot_interval_ms, None);
        assert_eq!(settings.appearance, Some(Mode::Dark));
        assert_eq!(settings.backup_directory(&profile.0), None);
        Ok(())
    }

    #[test]
    fn rejects_dtd_and_oversize_config() -> io::Result<()> {
        let profile = Profile::create()?;
        profile.write(r#"<!DOCTYPE NotepadPlus SYSTEM "file:///fixture"><NotepadPlus/>"#)?;
        assert_eq!(
            load(&profile.0).err().unwrap().kind(),
            io::ErrorKind::InvalidData
        );
        File::create(profile.0.join("config.xml"))?.set_len(4 * 1024 * 1024 + 1)?;
        assert_eq!(
            load(&profile.0).err().unwrap().kind(),
            io::ErrorKind::InvalidData
        );
        Ok(())
    }
}
