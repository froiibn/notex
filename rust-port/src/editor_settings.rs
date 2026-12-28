use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::auto_indent::Mode;
use crate::document::{self, Encoding};

pub const AUTO_INDENT_OFF: u16 = 9060;
pub const AUTO_INDENT_BASIC: u16 = 9061;
pub const AUTO_INDENT_ADVANCED: u16 = 9062;
pub const TAB_WIDTH: u16 = 9063;
pub const INSERT_SPACES: u16 = 9064;
pub const AUTOMATIC_COMPLETION: u16 = 9065;
pub const PAIR_PARENTHESES: u16 = 9066;
pub const PAIR_BRACKETS: u16 = 9067;
pub const PAIR_BRACES: u16 = 9068;
pub const PAIR_SINGLE_QUOTES: u16 = 9069;
pub const PAIR_DOUBLE_QUOTES: u16 = 9070;
pub const PAIR_TAGS: u16 = 9071;
pub const PAIR_CUSTOM_FIRST: u16 = 9072;
pub const PAIR_CUSTOM_LAST: u16 = 9074;
pub const URL_MODE_FIRST: u16 = 9075;
pub const URL_MODE_LAST: u16 = 9079;
pub const HISTORY_MODE_FIRST: u16 = 9090;
pub const HISTORY_MODE_LAST: u16 = 9093;
pub const TRAY_MODE_FIRST: u16 = 9100;
pub const TRAY_MODE_LAST: u16 = 9103;
pub const LINE_NUMBER_DYNAMIC: u16 = 9104;
pub const LINE_NUMBER_CONSTANT: u16 = 9105;
pub const APPEARANCE_FIRST: u16 = 9106;
pub const APPEARANCE_LAST: u16 = 9108;
pub const CARET_WIDTH_FIRST: u16 = 9120;
pub const CARET_WIDTH_LAST: u16 = CARET_WIDTH_FIRST + 5;
pub const CARET_PERIOD: u16 = 9126;
pub const SCROLL_BEYOND_LAST_LINE: u16 = 9127;
pub const VIRTUAL_SPACE: u16 = 9128;
pub const TAB_CLOSE_BUTTONS: u16 = 9130;
pub const TAB_INACTIVE_BUTTONS: u16 = 9131;
pub const TAB_PIN_BUTTONS: u16 = 9132;
pub const TAB_PINNED_ONLY: u16 = 9133;
pub const WRAP_INDENT_FIRST: u16 = 9140;
pub const WRAP_INDENT_LAST: u16 = WRAP_INDENT_FIRST + 2;
pub const KEEP_SELECTION_ON_RIGHT_CLICK: u16 = 9143;
pub const SHOW_LINE_NUMBER_MARGIN: u16 = 9150;
pub const SHOW_BOOKMARK_MARGIN: u16 = 9151;
pub const CURRENT_LINE_FIRST: u16 = 9152;
pub const CURRENT_LINE_LAST: u16 = CURRENT_LINE_FIRST + 2;
pub const CURRENT_LINE_WIDTH_FIRST: u16 = 9155;
pub const CURRENT_LINE_WIDTH_LAST: u16 = CURRENT_LINE_WIDTH_FIRST + 5;
pub const TEXT_PADDING_LEFT: u16 = 9161;
pub const TEXT_PADDING_RIGHT: u16 = 9162;
pub const DISTRACTION_DIVISOR: u16 = 9163;
pub const FOLD_MARKERS_FIRST: u16 = 9166;
pub const FOLD_MARKERS_LAST: u16 = FOLD_MARKERS_FIRST + 4;
pub const SMOOTH_EDITOR_FONT: u16 = 9171;
pub const EDITOR_BORDER_EDGE: u16 = 9172;
pub const LINE_COPY_CUT: u16 = 9173;
pub const DRAG_SELECTION: u16 = 9174;
pub const MULTIPLE_SELECTION: u16 = 9175;
pub const COLUMN_TO_MULTI: u16 = 9176;
pub const EOL_APPEARANCE_FIRST: u16 = 9190;
pub const EOL_APPEARANCE_LAST: u16 = EOL_APPEARANCE_FIRST + 3;
pub const WRAP_INDENT_MODES: [crate::view_settings::WrapIndent; 3] = [
    crate::view_settings::WrapIndent::Fixed,
    crate::view_settings::WrapIndent::Aligned,
    crate::view_settings::WrapIndent::Indented,
];
pub const CARET_LABELS: [&str; 6] = [
    "Invisible",
    "1 Pixel",
    "2 Pixels",
    "3 Pixels",
    "Block",
    "Block After",
];
pub const APPEARANCE_MODES: [crate::dark_mode::Mode; 3] = [
    crate::dark_mode::Mode::Light,
    crate::dark_mode::Mode::Dark,
    crate::dark_mode::Mode::FollowWindows,
];
pub const TRAY_MODES: [crate::tray::Mode; 4] = [
    crate::tray::Mode::None,
    crate::tray::Mode::Minimize,
    crate::tray::Mode::Close,
    crate::tray::Mode::MinimizeAndClose,
];
pub const HISTORY_MODES: [crate::change_history::Mode; 4] = [
    crate::change_history::Mode::Off,
    crate::change_history::Mode::Margin,
    crate::change_history::Mode::Indicators,
    crate::change_history::Mode::Both,
];
pub const URL_MODES: [crate::url_links::Mode; 5] = [
    crate::url_links::Mode::Off,
    crate::url_links::Mode::NoUnderline,
    crate::url_links::Mode::Underline,
    crate::url_links::Mode::NoUnderlineBox,
    crate::url_links::Mode::UnderlineBox,
];

#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq, Serialize)]
#[repr(u8)]
#[serde(rename_all = "snake_case")]
pub enum Newline {
    #[default]
    CrLf = 0,
    Cr = 1,
    Lf = 2,
}

#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct NewDocument {
    pub newline: Newline,
    pub encoding: Encoding,
    pub language_id: i16,
    pub use_first_line_as_name: bool,
    pub add_document_on_startup: bool,
    pub open_ascii_as_ansi: bool,
}

#[derive(Clone, Copy, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct LargeFiles {
    pub enabled: bool,
    pub threshold_mib: u16,
    pub deactivate_word_wrap: bool,
    pub allow_auto_completion: bool,
    pub allow_clickable_links: bool,
}

impl Default for LargeFiles {
    fn default() -> Self {
        Self {
            enabled: true,
            threshold_mib: 200,
            deactivate_word_wrap: true,
            allow_auto_completion: false,
            allow_clickable_links: false,
        }
    }
}

impl LargeFiles {
    pub const MAX_THRESHOLD_MIB: u16 = 4096;

    pub fn restricted(self, raw_size: u64) -> bool {
        self.enabled && self.at_threshold(raw_size)
    }

    pub fn at_threshold(self, raw_size: u64) -> bool {
        raw_size >= u64::from(self.threshold_mib) * 1024 * 1024
    }
}

impl NewDocument {
    pub fn language(self) -> Option<String> {
        crate::editor::Editor::language_id_from_legacy(self.language_id.into())
            .filter(|&id| id != "normal")
            .map(str::to_owned)
    }
}

pub const TAB_CAPTION_SCAN_BYTES: usize = 4096;

pub fn untitled_caption(line: &str) -> Option<String> {
    let mut caption = String::new();
    let mut units = 0;
    for character in line.trim_matches(' ').chars() {
        if character.is_control() || r#"\/:*?"<>|"#.contains(character) {
            continue;
        }
        units += character.len_utf16();
        if units > 63 {
            break;
        }
        caption.push(character);
    }
    let caption = caption.trim_matches(' ');
    (!caption.is_empty()).then(|| caption.to_owned())
}

#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct ViewZoom {
    pub offsets: [i32; 2],
    pub synchronized: bool,
}

impl ViewZoom {
    pub fn new(primary: i64, secondary: i64, synchronized: bool) -> Self {
        // Match the zoom bounds of Scintilla's keyboard and menu commands.
        let bounded = |level: i64| level.clamp(-10, 60) as i32;
        Self {
            offsets: [
                bounded(primary),
                bounded(if synchronized { primary } else { secondary }),
            ],
            synchronized,
        }
    }
}

#[derive(Clone, Copy, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct Settings {
    pub indent_mode: Mode,
    pub tab_width: u8,
    pub insert_spaces: bool,
    pub backspace_unindent: bool,
    pub sql_backslash_escapes: bool,
    pub automatic_completion: bool,
    pub completion: crate::completion::Settings,
    pub pairs: crate::matching_pairs::Settings,
    pub url_mode: crate::url_links::Mode,
    pub change_history: crate::change_history::Mode,
    pub style_overrides: crate::editor::OverrideFlags,
    pub tray_mode: crate::tray::Mode,
    pub constant_line_number_width: bool,
    pub appearance: crate::dark_mode::Mode,
    pub incremental_search: crate::incremental_search::Settings,
    pub new_document: NewDocument,
    pub detect_encoding: bool,
    pub hide_tab_bars: bool,
    pub tab_multiline: bool,
    pub tab_vertical: bool,
    pub drag_tabs: bool,
    pub double_click_closes_tab: bool,
    pub quit_on_empty: bool,
    pub drop_folder_open_files: bool,
    pub save_all_confirm: bool,
    pub word_wrap: bool,
    pub character_marks: crate::view_settings::CharacterMarks,
    pub zoom: ViewZoom,
    pub sort_function_list: bool,
    pub show_function_list: bool,
    pub keep_function_list_no_session: bool,
    pub tab_label_limit: u16,
    pub tab_buttons: crate::tab_drag::Buttons,
    pub language_menu: crate::legacy_settings::LanguageMenu,
    pub view_options: crate::view_settings::Options,
    pub bars: crate::view_mode::Bars,
    pub rail_icons: crate::workbench::RailIcons,
    pub toolbar_icons: crate::toolbar_icons::Choice,
    pub toolbar_icon_sets: [Option<crate::toolbar_icons::Choice>; 2],
    pub external_reload: crate::external_reload::Policy,
    pub large_files: LargeFiles,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            indent_mode: Mode::Advanced,
            tab_width: 4,
            insert_spaces: false,
            backspace_unindent: false,
            sql_backslash_escapes: true,
            automatic_completion: true,
            completion: Default::default(),
            pairs: Default::default(),
            url_mode: Default::default(),
            change_history: Default::default(),
            style_overrides: Default::default(),
            tray_mode: Default::default(),
            constant_line_number_width: false,
            appearance: crate::dark_mode::Mode::Dark,
            incremental_search: Default::default(),
            new_document: Default::default(),
            detect_encoding: true,
            hide_tab_bars: false,
            tab_multiline: false,
            tab_vertical: false,
            drag_tabs: true,
            double_click_closes_tab: false,
            quit_on_empty: false,
            drop_folder_open_files: false,
            save_all_confirm: true,
            word_wrap: false,
            character_marks: Default::default(),
            zoom: ViewZoom::default(),
            sort_function_list: false,
            show_function_list: false,
            keep_function_list_no_session: false,
            tab_label_limit: 0,
            tab_buttons: Default::default(),
            language_menu: Default::default(),
            view_options: Default::default(),
            bars: Default::default(),
            rail_icons: Default::default(),
            toolbar_icons: Default::default(),
            toolbar_icon_sets: [None; 2],
            external_reload: Default::default(),
            large_files: Default::default(),
        }
    }
}

impl Settings {
    pub fn load() -> io::Result<Self> {
        let Some(path) = path() else {
            return Ok(Self::default());
        };
        let mut bytes = Vec::new();
        match File::open(&path) {
            Ok(file) => file.take(16_385).read_to_end(&mut bytes)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let directory = path.parent().expect("settings path includes its profile");
                let legacy = crate::legacy_settings::load(directory)?;
                return Ok(Self {
                    new_document: legacy.new_document,
                    indent_mode: legacy.indent_mode.unwrap_or_default(),
                    tab_width: legacy.tab_width.unwrap_or(4),
                    insert_spaces: legacy.insert_spaces.unwrap_or_default(),
                    backspace_unindent: legacy.backspace_unindent.unwrap_or_default(),
                    sql_backslash_escapes: legacy.sql_backslash_escapes.unwrap_or(true),
                    automatic_completion: legacy
                        .completion
                        .is_none_or(|options| options.mode.is_some()),
                    completion: legacy.completion.unwrap_or_default(),
                    pairs: legacy.pairs.unwrap_or_default(),
                    style_overrides: legacy.style_overrides.unwrap_or_default(),
                    url_mode: legacy.url_mode.unwrap_or_default(),
                    change_history: legacy.change_history.unwrap_or_default(),
                    detect_encoding: legacy.detect_encoding.unwrap_or(true),
                    appearance: legacy.appearance.unwrap_or(Self::default().appearance),
                    tray_mode: legacy.tray_mode.unwrap_or_default(),
                    hide_tab_bars: legacy.hide_tab_bars.unwrap_or_default(),
                    tab_multiline: legacy.tab_multiline.unwrap_or_default(),
                    tab_vertical: legacy.tab_vertical.unwrap_or_default(),
                    drag_tabs: legacy.drag_tabs.unwrap_or(true),
                    double_click_closes_tab: legacy.double_click_closes_tab.unwrap_or_default(),
                    quit_on_empty: legacy.quit_on_empty.unwrap_or_default(),
                    drop_folder_open_files: legacy.drop_folder_open_files.unwrap_or_default(),
                    save_all_confirm: legacy.save_all_confirm.unwrap_or(true),
                    word_wrap: legacy.word_wrap.unwrap_or_default(),
                    character_marks: legacy.character_marks,
                    zoom: legacy.zoom,
                    sort_function_list: legacy.sort_function_list.unwrap_or_default(),
                    show_function_list: legacy.show_function_list.unwrap_or_default(),
                    keep_function_list_no_session: legacy
                        .keep_function_list_no_session
                        .unwrap_or_default(),
                    tab_label_limit: legacy.tab_label_limit.unwrap_or_default(),
                    tab_buttons: legacy.tab_buttons,
                    language_menu: legacy.language_menu,
                    view_options: legacy.view_options,
                    constant_line_number_width: legacy
                        .constant_line_number_width
                        .unwrap_or_default(),
                    bars: legacy.bars,
                    toolbar_icons: legacy.toolbar_icons,
                    toolbar_icon_sets: legacy.toolbar_icon_sets,
                    external_reload: legacy.external_reload.unwrap_or_default(),
                    large_files: legacy.large_files,
                    ..Self::default()
                });
            }
            Err(error) => return Err(error),
        };
        if bytes.len() > 16_384 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Editor settings are too large",
            ));
        }
        let data: serde_json::Value = serde_json::from_slice(&bytes)?;
        let missing_edit_preferences = [
            "new_document",
            "indent_mode",
            "tab_width",
            "insert_spaces",
            "backspace_unindent",
            "sql_backslash_escapes",
            "automatic_completion",
            "completion",
            "pairs",
            "style_overrides",
            "url_mode",
            "change_history",
        ]
        .map(|key| data.get(key).is_none());
        let [
            new_document,
            indent,
            tab_width,
            spaces,
            backspace,
            sql_escapes,
            automatic,
            completion,
            pairs,
            style_overrides,
            url_mode,
            change_history,
        ] = missing_edit_preferences;
        let line_number_width = data.get("constant_line_number_width").is_none();
        let [
            line_numbers,
            bookmark_margin,
            current_line,
            current_line_frame_width,
            text_padding,
            fold_markers,
            smooth_font,
            border_edge,
            line_copy_cut,
            drag_selection,
            multi_selection,
            column_to_multi,
        ] = [
            "show_line_numbers",
            "show_bookmark_margin",
            "current_line",
            "current_line_frame_width",
            "text_padding",
            "fold_markers",
            "smooth_font",
            "border_edge",
            "line_copy_cut",
            "drag_selection",
            "multi_selection",
            "column_to_multi",
        ]
        .map(|name| {
            data.get("view_options")
                .and_then(|options| options.get(name))
                .is_none()
        });
        let tab_multiline = data.get("tab_multiline").is_none();
        let drop_folder_open_files = data.get("drop_folder_open_files").is_none();
        let save_all_confirm = data.get("save_all_confirm").is_none();
        let word_wrap = data.get("word_wrap").is_none();
        let character_marks = data.get("character_marks").is_none();
        let zoom = data.get("zoom").is_none();
        let sort_function_list = data.get("sort_function_list").is_none();
        let show_function_list = data.get("show_function_list").is_none();
        let keep_function_list_no_session = data.get("keep_function_list_no_session").is_none();
        let tab_vertical = data.get("tab_vertical").is_none();
        let bars = data.get("bars").is_none();
        let tray_mode = data.get("tray_mode").is_none();
        let toolbar_icons = data.get("toolbar_icons").is_none();
        let toolbar_icon_sets = data.get("toolbar_icon_sets").is_none();
        let [
            drag,
            double_click,
            quit,
            tab_label,
            tab_buttons,
            languages,
            view,
            large_files,
        ] = [
            "drag_tabs",
            "double_click_closes_tab",
            "quit_on_empty",
            "tab_label_limit",
            "tab_buttons",
            "language_menu",
            "view_options",
            "large_files",
        ]
        .map(|name| data.get(name).is_none());
        let [tab_pin, pinned_only] = ["pin", "pinned_only"].map(|name| {
            data.get("tab_buttons")
                .and_then(|buttons| buttons.get(name))
                .is_none()
        });
        let wrap_indent = data
            .get("view_options")
            .and_then(|options| options.get("wrap_indent"))
            .is_none();
        let indent_guides = data
            .get("view_options")
            .and_then(|options| options.get("show_indent_guides"))
            .is_none();
        let eol_appearance = data
            .get("view_options")
            .and_then(|options| options.get("eol_appearance"))
            .is_none();
        let wrap_markers = data
            .get("view_options")
            .and_then(|options| options.get("wrap_markers"))
            .is_none();
        let right_click = data
            .get("view_options")
            .and_then(|options| options.get("keep_selection_on_right_click"))
            .is_none();
        let mut settings: Self = serde_json::from_value(data)?;
        if (missing_edit_preferences.into_iter().any(|missing| missing)
            || drag
            || tab_multiline
            || drop_folder_open_files
            || tab_vertical
            || double_click
            || quit
            || save_all_confirm
            || word_wrap
            || character_marks
            || zoom
            || sort_function_list
            || show_function_list
            || keep_function_list_no_session
            || tab_label
            || tab_buttons
            || tab_pin
            || pinned_only
            || languages
            || view
            || line_number_width
            || line_numbers
            || bookmark_margin
            || current_line
            || current_line_frame_width
            || text_padding
            || fold_markers
            || smooth_font
            || border_edge
            || line_copy_cut
            || drag_selection
            || multi_selection
            || column_to_multi
            || bars
            || tray_mode
            || toolbar_icons
            || toolbar_icon_sets
            || wrap_indent
            || indent_guides
            || eol_appearance
            || wrap_markers
            || right_click
            || large_files)
            && let Some(directory) = path.parent()
            && let Ok(legacy) = crate::legacy_settings::load(directory)
        {
            if new_document {
                settings.new_document = legacy.new_document;
            }
            if indent {
                settings.indent_mode = legacy.indent_mode.unwrap_or_default();
            }
            if tab_width {
                settings.tab_width = legacy.tab_width.unwrap_or(4);
            }
            if spaces {
                settings.insert_spaces = legacy.insert_spaces.unwrap_or_default();
            }
            if backspace {
                settings.backspace_unindent = legacy.backspace_unindent.unwrap_or_default();
            }
            if sql_escapes {
                settings.sql_backslash_escapes = legacy.sql_backslash_escapes.unwrap_or(true);
            }
            if automatic && let Some(options) = legacy.completion {
                settings.automatic_completion = options.mode.is_some();
            }
            if completion {
                settings.completion = legacy.completion.unwrap_or_default();
            }
            if pairs {
                settings.pairs = legacy.pairs.unwrap_or_default();
            }
            if style_overrides {
                settings.style_overrides = legacy.style_overrides.unwrap_or_default();
            }
            if url_mode {
                settings.url_mode = legacy.url_mode.unwrap_or_default();
            }
            if change_history {
                settings.change_history = legacy.change_history.unwrap_or_default();
            }
            if tab_multiline {
                settings.tab_multiline = legacy.tab_multiline.unwrap_or_default();
            }
            if drop_folder_open_files {
                settings.drop_folder_open_files = legacy.drop_folder_open_files.unwrap_or_default();
            }
            if tab_vertical {
                settings.tab_vertical = legacy.tab_vertical.unwrap_or_default();
            }
            if drag {
                settings.drag_tabs = legacy.drag_tabs.unwrap_or(true);
            }
            if double_click {
                settings.double_click_closes_tab =
                    legacy.double_click_closes_tab.unwrap_or_default();
            }
            if quit {
                settings.quit_on_empty = legacy.quit_on_empty.unwrap_or_default();
            }
            if save_all_confirm {
                settings.save_all_confirm = legacy.save_all_confirm.unwrap_or(true);
            }
            if word_wrap {
                settings.word_wrap = legacy.word_wrap.unwrap_or_default();
            }
            if character_marks {
                settings.character_marks = legacy.character_marks;
            }
            if zoom {
                settings.zoom = legacy.zoom;
            }
            if sort_function_list {
                settings.sort_function_list = legacy.sort_function_list.unwrap_or_default();
            }
            if show_function_list {
                settings.show_function_list = legacy.show_function_list.unwrap_or_default();
            }
            if keep_function_list_no_session {
                settings.keep_function_list_no_session =
                    legacy.keep_function_list_no_session.unwrap_or_default();
            }
            if tab_label {
                settings.tab_label_limit = legacy.tab_label_limit.unwrap_or_default();
            }
            if tab_buttons {
                settings.tab_buttons = legacy.tab_buttons;
            } else {
                if tab_pin {
                    settings.tab_buttons.pin = legacy.tab_buttons.pin;
                }
                if pinned_only {
                    settings.tab_buttons.pinned_only = legacy.tab_buttons.pinned_only;
                }
            }
            if languages {
                settings.language_menu = legacy.language_menu;
            }
            if bars {
                settings.bars = legacy.bars;
            }
            if tray_mode {
                settings.tray_mode = legacy.tray_mode.unwrap_or_default();
            }
            if toolbar_icons {
                settings.toolbar_icons = legacy.toolbar_icons;
            }
            if toolbar_icon_sets {
                settings.toolbar_icon_sets = legacy.toolbar_icon_sets;
            }
            if view {
                settings.view_options = legacy.view_options;
            } else {
                if line_numbers {
                    settings.view_options.show_line_numbers = legacy.view_options.show_line_numbers;
                }
                if bookmark_margin {
                    settings.view_options.show_bookmark_margin =
                        legacy.view_options.show_bookmark_margin;
                }
                if current_line {
                    settings.view_options.current_line = legacy.view_options.current_line;
                }
                if current_line_frame_width {
                    settings.view_options.current_line_frame_width =
                        legacy.view_options.current_line_frame_width;
                }
                if text_padding {
                    settings.view_options.text_padding = legacy.view_options.text_padding;
                }
                if fold_markers {
                    settings.view_options.fold_markers = legacy.view_options.fold_markers;
                }
                if smooth_font {
                    settings.view_options.smooth_font = legacy.view_options.smooth_font;
                }
                if border_edge {
                    settings.view_options.border_edge = legacy.view_options.border_edge;
                }
                if line_copy_cut {
                    settings.view_options.line_copy_cut = legacy.view_options.line_copy_cut;
                }
                if drag_selection {
                    settings.view_options.drag_selection = legacy.view_options.drag_selection;
                }
                if multi_selection {
                    settings.view_options.multi_selection = legacy.view_options.multi_selection;
                }
                if column_to_multi {
                    settings.view_options.column_to_multi = legacy.view_options.column_to_multi;
                }
                if wrap_indent {
                    settings.view_options.wrap_indent = legacy.view_options.wrap_indent;
                }
                if indent_guides {
                    settings.view_options.show_indent_guides =
                        legacy.view_options.show_indent_guides;
                }
                if eol_appearance {
                    settings.view_options.eol_appearance = legacy.view_options.eol_appearance;
                }
                if wrap_markers {
                    settings.view_options.wrap_markers = legacy.view_options.wrap_markers;
                }
                if right_click {
                    settings.view_options.keep_selection_on_right_click =
                        legacy.view_options.keep_selection_on_right_click;
                }
            }
            if line_number_width {
                settings.constant_line_number_width =
                    legacy.constant_line_number_width.unwrap_or_default();
            }
            if large_files {
                settings.large_files = legacy.large_files;
            }
        }
        settings.tab_width = settings.tab_width.clamp(1, 32);
        settings.completion.trigger_chars = settings.completion.trigger_chars.clamp(1, 9);
        settings.tab_label_limit = settings
            .tab_label_limit
            .min(crate::tab_colors::MAX_LABEL_UNITS);
        settings.zoom = ViewZoom::new(
            settings.zoom.offsets[0].into(),
            settings.zoom.offsets[1].into(),
            settings.zoom.synchronized,
        );
        settings.view_options.caret_width = settings.view_options.caret_width.min(5);
        settings.view_options.column_to_multi &= settings.view_options.multi_selection;
        settings.view_options.current_line_frame_width =
            settings.view_options.current_line_frame_width.clamp(1, 6);
        settings.view_options.text_padding.left = settings.view_options.text_padding.left.min(30);
        settings.view_options.text_padding.right = settings.view_options.text_padding.right.min(30);
        settings.view_options.text_padding.distraction_divisor = settings
            .view_options
            .text_padding
            .distraction_divisor
            .clamp(3, 9);
        if !(1..=LargeFiles::MAX_THRESHOLD_MIB).contains(&settings.large_files.threshold_mib) {
            settings.large_files.threshold_mib = LargeFiles::default().threshold_mib;
        }
        Ok(settings)
    }

    pub fn toolbar_choice(self, dark: bool) -> crate::toolbar_icons::Choice {
        self.toolbar_icon_sets[usize::from(dark)].unwrap_or(self.toolbar_icons)
    }

    pub fn completion(self) -> crate::completion::Settings {
        let mut options = self.completion;
        if !self.automatic_completion {
            options.mode = None;
        }
        options
    }

    pub fn enable_completion(&mut self, enabled: bool) {
        self.automatic_completion = enabled;
        if enabled && self.completion.mode.is_none() {
            self.completion.mode = Some(crate::completion::CompletionMode::Combined);
        }
    }

    pub fn save(self, previous: Self) -> io::Result<()> {
        self.save_preferences(previous, None)
    }

    pub fn default_udl() -> io::Result<Option<String>> {
        let Some(path) = path() else { return Ok(None) };
        read_default_udl(&path)
    }

    pub fn save_preferences(
        self,
        previous: Self,
        selection: Option<(Option<&str>, Option<&str>)>,
    ) -> io::Result<()> {
        let Some(path) = path() else {
            return Ok(());
        };
        let directory = path.parent().expect("settings path includes its profile");
        fs::create_dir_all(directory)?;
        let _lock = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0)
            .open(directory.join("editor-settings.lock"))?;
        if Self::load()? != previous {
            return Err(io::Error::other(
                "Editor settings changed in another window. Restart this window to edit them.",
            ));
        }
        let current_udl = read_default_udl(&path)?;
        let udl = if let Some((old, new)) = selection {
            if current_udl.as_deref() != old {
                return Err(io::Error::other(
                    "The default user language changed in another window.",
                ));
            }
            new
        } else {
            current_udl.as_deref()
        };
        let mut data = serde_json::to_value(self)?;
        data["default_udl"] = serde_json::to_value(udl)?;
        let data = serde_json::to_string_pretty(&data)?;
        document::save(&path, &data, Encoding::Utf8)
    }
}

fn read_default_udl(path: &Path) -> io::Result<Option<String>> {
    match File::open(path) {
        Ok(file) => {
            let mut bytes = Vec::new();
            file.take(16_385).read_to_end(&mut bytes)?;
            if bytes.len() > 16_384 {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Editor settings are too large",
                ));
            }
            let data: serde_json::Value = serde_json::from_slice(&bytes)?;
            if let Some(value) = data.get("default_udl") {
                return Ok(serde_json::from_value(value.clone())?);
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let profile = path.parent().expect("settings path includes its profile");
    Ok(crate::legacy_settings::load(profile)?.default_udl)
}

fn path() -> Option<PathBuf> {
    crate::identity::profile_dir().map(|directory| directory.join("editor-settings.json"))
}

pub(crate) fn language_tab_settings(name: &str) -> Option<(u8, bool, bool)> {
    if crate::preferences::extra::with_current(|s|s.indentation_default.contains(name)){return None;}
    if let Some(value) = crate::preferences::extra::with_current(|settings| settings.indentation.get(name).copied()) {
        return Some((value.width, value.spaces, value.backspace));
    }
    let (value, backspace) = crate::editor::Editor::profile_language_tab_settings(name)
        .unwrap_or_else(|| (matches!(name, "python" | "yaml").then_some(132), false));
    let value = value.filter(|&value| value != -1)?;
    let width = (value & 0x7f) as u8;
    (width != 0).then_some((width, value & 0x80 != 0, backspace))
}

#[cfg(test)]
mod tests {
    use super::{LargeFiles, untitled_caption};

    #[test]
    fn large_file_threshold_is_inclusive_and_switchable() {
        let policy = LargeFiles::default();
        let threshold = 200 * 1024 * 1024;
        assert!(!policy.restricted(threshold - 1));
        assert!(policy.restricted(threshold));
        let disabled = LargeFiles {
            enabled: false,
            ..policy
        };
        assert!(!disabled.restricted(u64::MAX));
    }

    #[test]
    fn derives_a_bounded_unicode_caption() {
        assert_eq!(untitled_caption("  A<:>/\\B?\t  ").as_deref(), Some("AB"));
        assert_eq!(untitled_caption(" <> |\0\t "), None);
        let text = format!("{}🙂after", "가".repeat(62));
        assert_eq!(untitled_caption(&text), Some("가".repeat(62)));
        let text = format!("{}🙂after", "가".repeat(61));
        assert_eq!(
            untitled_caption(&text),
            Some(format!("{}🙂", "가".repeat(61)))
        );
    }
}
