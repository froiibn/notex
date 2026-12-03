//! Functional preferences which are not part of the Copy editor/session settings.
//! The dialog edits a draft; only the parent Preferences commit writes it.
use std::{fs::{self, File}, io::{self, Read},
    path::{Path, PathBuf}, sync::{Arc, Mutex, OnceLock}};
use serde::{Deserialize, Serialize};

const FILENAME: &str = "preferences-extra.json";
const MAX_BYTES: u64 = 128 * 1024;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct Settings {
    pub hide_menu_shortcuts: bool,
    pub dialog_font: String,
    pub dialog_font_size: u8,
    pub short_title: bool,
    pub mute_sounds: bool,
    pub rendering_technology: u8,
    pub document_switcher: bool,
    pub switcher_mru: bool,
    pub peek_tabs: bool,
    pub peek_document_map: bool,
    pub tab_reduce: bool,
    pub tab_alternate_icons: bool,
    pub tab_inactive_colour: bool,
    pub tab_active_bar: bool,
    pub toolbar_monochrome: bool,
    pub toolbar_colour: u8,
    pub toolbar_custom_colour: u32,
    pub dark_tone: u8,
    pub dark_colours: [u32; 12],
    pub fold_toggle: bool,
    pub selection_single_foreground: bool,
    pub disable_advanced_scrolling: bool,
    pub nonprinting_codepoint: bool,
    pub nonprinting_custom_colour: bool,
    pub nonprinting_include_controls: bool,
    pub prevent_control_input: bool,
    pub border_width: u8,
    pub edge_columns: String,
    pub edge_background: bool,
    pub custom_word_characters: bool,
    pub word_characters: String,
    pub delimiter_open: String,
    pub delimiter_close: String,
    pub delimiter_multiline: bool,
    pub mark_match_case: bool,
    pub mark_whole_word: bool,
    pub smart_highlight: bool,
    pub smart_another_view: bool,
    pub smart_match_case: bool,
    pub smart_whole_word: bool,
    pub smart_find_settings: bool,
    pub tag_highlight: bool,
    pub tag_attributes: bool,
    pub tag_non_html: bool,
    pub search_fill_directory: bool,
    pub search_fill_selection: bool,
    pub search_fill_word: bool,
    pub search_fill_limit: u16,
    pub selection_threshold: u16,
    pub search_monospace: bool,
    pub search_remains_open: bool,
    pub search_one_entry_per_line: bool,
    pub search_prefer_disk: bool,
    pub check_recent_files: bool,
    pub recent_in_submenu: bool,
    pub instance_mode: u8,
    pub keep_panels_without_session: [bool; 8],
    pub workspace_symlinks: bool,
    pub workspace_extension: String,
    pub cloud_directory: String,
    pub large_allow_smart: bool,
    pub large_allow_braces: bool,
    pub suppress_large_warning: bool,
    pub print: Print,
    pub indentation: std::collections::BTreeMap<String, Indentation>,
    pub indentation_default: std::collections::BTreeSet<String>,
    pub update_interval_days: u16,
    pub update_mode:u8,
    pub registered_extensions: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct Print {
    pub line_numbers: bool,
    pub form_feed: bool,
    pub colour_mode: u8,
    pub margins: [u16; 4],
    pub header: [String; 3],
    pub footer: [String; 3],
    pub header_font: String,
    pub footer_font: String,
    pub header_size: u8,
    pub footer_size: u8,
    pub header_bold: bool,
    pub header_italic: bool,
    pub footer_bold: bool,
    pub footer_italic: bool,
}

impl Default for Print {
    fn default() -> Self { Self { line_numbers: true, form_feed: false, colour_mode: 3,
        margins: [0; 4], header: Default::default(), footer: Default::default(),
        header_font: "Arial".into(), footer_font: "Arial".into(), header_size: 10,
        footer_size: 10, header_bold: false, header_italic: false, footer_bold: false,
        footer_italic: false } }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Indentation { pub width: u8, pub spaces: bool, pub backspace: bool }

impl Default for Settings {
    fn default() -> Self { Self {
        hide_menu_shortcuts: false, dialog_font: crate::ui_design::FONT_FAMILY.into(), dialog_font_size: crate::ui_design::DIALOG_PT,
        short_title: false, mute_sounds: false, rendering_technology: 0,
        document_switcher: true, switcher_mru: true, peek_tabs: false, peek_document_map: false,
        tab_reduce: true, tab_alternate_icons: false, tab_inactive_colour: true, tab_active_bar: true,
        toolbar_monochrome: false, toolbar_colour: 0, toolbar_custom_colour: 0,
        dark_tone: 0, dark_colours: [0x202020,0x383838,0x454545,0x202020,0xb00000,0xe0e0e0,0xc0c0c0,0x808080,0xffff00,0x646464,0x9b9b9b,0x484848],
        fold_toggle: false, selection_single_foreground: false, disable_advanced_scrolling: false,
        nonprinting_codepoint: false, nonprinting_custom_colour: false,
        nonprinting_include_controls: false, prevent_control_input: true, border_width: 2,
        edge_columns: String::new(), edge_background: false, custom_word_characters: false,
        word_characters: String::new(), delimiter_open: "(".into(), delimiter_close: ")".into(),
        delimiter_multiline: false, mark_match_case: false, mark_whole_word: true,
        smart_highlight: true, smart_another_view: false, smart_match_case: false,
        smart_whole_word: true, smart_find_settings: false, tag_highlight: true,
        tag_attributes: true, tag_non_html: false, search_fill_directory: false,
        search_fill_selection: true, search_fill_word: true, search_fill_limit: 1024,
        selection_threshold: 1024, search_monospace: false, search_remains_open: false,
        search_one_entry_per_line: true, search_prefer_disk: false, check_recent_files: false,
        recent_in_submenu: false, instance_mode: 0, keep_panels_without_session: [false; 8],
        workspace_symlinks: false, workspace_extension: String::new(), cloud_directory: String::new(),
        large_allow_smart: false, large_allow_braces: false, suppress_large_warning: false,
        print: Print::default(), indentation: Default::default(), indentation_default: Default::default(), update_interval_days:15, update_mode:1, registered_extensions: String::new(),
    } }
}

impl Settings {
    pub fn validate(&self) -> io::Result<()> {
        let invalid = |message| io::Error::new(io::ErrorKind::InvalidInput, message);
        if !(5..=32).contains(&self.dialog_font_size) || self.rendering_technology > 3
            || self.update_mode>2 || self.update_interval_days>365 || self.toolbar_colour > 9 || (self.dark_tone > 6 && self.dark_tone != 32) || self.instance_mode > 2
            || self.border_width > 30 || self.selection_threshold > 1024
            || !(1..=16383).contains(&self.search_fill_limit) || self.print.colour_mode > 4
            || !(6..=72).contains(&self.print.header_size) || !(6..=72).contains(&self.print.footer_size)
            || self.print.margins.iter().any(|&value| value > 500)
            || self.indentation.values().any(|value| !(1..=32).contains(&value.width))
        { return Err(invalid("A preference is outside its supported range.")); }
        for text in [&self.dialog_font, &self.word_characters, &self.delimiter_open,
            &self.delimiter_close, &self.edge_columns, &self.workspace_extension,
            &self.cloud_directory, &self.print.header_font, &self.print.footer_font,
            &self.registered_extensions].into_iter().chain(self.print.header.iter()).chain(self.print.footer.iter()) {
            if text.contains('\0') || text.encode_utf16().count() > 32767 { return Err(invalid("A preference contains an invalid or overly long string.")); }
        }
        if self.dialog_font.chars().any(char::is_control) || self.dialog_font.len()>256
            || self.print.header_font.len()>256 || self.print.footer_font.len()>256
            || self.delimiter_open.chars().count()!=1 || self.delimiter_close.chars().count()!=1
        { return Err(invalid("Enter a valid font name and one character for each delimiter.")); }
        let extension=self.workspace_extension.trim().trim_start_matches('.');
        if !extension.is_empty()&&(extension.len()>24||!extension.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'||b==b'-')){return Err(invalid("Workspace extension must contain at most24 ASCII letters, digits, hyphens or underscores."));}
        for column in self.edge_columns.split_whitespace() {
            if column.parse::<u32>().ok().is_none_or(|value|value==0||value>999999) {
                return Err(invalid("Vertical edge columns must be space-separated numbers from 1 to 999999."));
            }
        }
        if self.toolbar_custom_colour>0xffffff || self.dark_colours.iter().any(|&v|v>0xffffff) {
            return Err(invalid("A colour must contain six hexadecimal RGB digits."));
        }
        for extension in self.registered_extensions.split_whitespace() {
            let extension=extension.trim_start_matches('.');
            if extension.is_empty() || extension.len()>64 || !extension.bytes().all(|b|b.is_ascii_alphanumeric()||b"+_-".contains(&b)) {return Err(invalid("Enter file extensions separated by spaces."));}
        }
        Ok(())
    }

    pub fn load() -> io::Result<Self> {
        crate::identity::profile_dir().map_or_else(|| Ok(Self::default()), |profile| Self::read(&profile))
    }

    pub fn read(profile: &Path) -> io::Result<Self> {
        let file = match File::open(profile.join(FILENAME)) {
            Ok(file)=>file,
            Err(error) if error.kind()==io::ErrorKind::NotFound=>return Self::legacy(profile),
            Err(error)=>return Err(error),
        };
        let mut bytes=Vec::new();file.take(MAX_BYTES+1).read_to_end(&mut bytes)?;
        if bytes.len() as u64>MAX_BYTES {return Err(io::Error::new(io::ErrorKind::InvalidData,"Preferences are too large."));}
        let mut value:Self=serde_json::from_slice(&bytes)?;value.validate()?;normalize_cloud(profile,&mut value);Ok(value)
    }

    fn legacy(profile:&Path)->io::Result<Self>{
        let mut imported=crate::shortcuts_xml::read_profile(profile,"config.xml",|root|{
            let mut result=Self::default();
            if let Some(history)=root.children("History").next(){result.recent_in_submenu=history.attribute("inSubMenu")?.as_deref()==Some("yes");}
            for node in root.children("GUIConfigs").flat_map(|group|group.children("GUIConfig")){
                let Some(name)=node.attribute("name")?else{continue};
                let boolean=|key:&str,default:bool|->io::Result<bool>{Ok(node.attribute(key)?.map_or(default,|s|matches!(s.as_str(),"yes"|"true"|"show"|"1")))};
                let text_bool=||matches!(node.text.trim(),"yes"|"true"|"show"|"1");
                match name.as_str(){
                    "DialogFont"=>{result.dialog_font=node.attribute("fontName")?.unwrap_or(result.dialog_font);result.dialog_font_size=node.number::<u8>("size")?.filter(|v|(5..=32).contains(v)).unwrap_or(8);},
                    "MenuBar"=>result.hide_menu_shortcuts=boolean("hideRightShortcuts",false)?,
                    "TabBar"=>{result.tab_reduce=boolean("reduce",true)?;result.tab_alternate_icons=boolean("alternateIcons",false)?;result.tab_inactive_colour=boolean("drawInactiveTab",true)?;result.tab_active_bar=boolean("drawTopBar",true)?;},
                    "ToolBar"=>{result.toolbar_monochrome=boolean("fluentMono",false)?;result.toolbar_colour=node.number("fluentColor")?.unwrap_or(0);result.toolbar_custom_colour=node.number("fluentCustomColor")?.unwrap_or(0);},
                    "DarkMode"=>{
                        result.dark_tone=node.number("colorTone")?.unwrap_or(0);
                        let dark=boolean("enable",false)?;let (colour,custom,mono,tab)=if dark{("darkTbFluentColor","darkTbFluentCustomColor","darkTbFluentMono","darkTabIconSet")}else{("lightTbFluentColor","lightTbFluentCustomColor","lightTbFluentMono","lightTabIconSet")};
                        result.toolbar_colour=node.number(colour)?.unwrap_or(0);result.toolbar_monochrome=boolean(mono,false)?;
                        if let Some(value)=node.number::<u32>(custom)?{result.toolbar_custom_colour=((value&255)<<16)|(value&0xff00)|((value>>16)&255);}
                        result.tab_alternate_icons=node.number::<u8>(tab)?.unwrap_or(0)!=0;
                        for(index,key)in ["customColorMain","customColorActive","customColorMenuHotTrack","customColorTop","customColorError","customColorText","customColorDarkText","customColorDisabledText","customColorLinkText","customColorEdge","customColorHotEdge","customColorDisabledEdge"].into_iter().enumerate(){
                            if let Some(value)=node.number::<u32>(key)?{result.dark_colours[index]=((value&255)<<16)|(value&0xff00)|((value>>16)&255);}
                        }
                    },
                    "MISC"=>{result.hide_menu_shortcuts=boolean("hideMenuRightShortcuts",false)?;result.rendering_technology=node.number("writeTechnologyEngine")?.unwrap_or(0);result.peek_tabs=boolean("docPeekOnTab",false)?;result.peek_document_map=boolean("docPeekOnMap",false)?;result.mute_sounds=boolean("muteSounds",false)?;result.fold_toggle=boolean("enableFoldCmdToggable",false)?;result.workspace_symlinks=boolean("isFawSymlinkAllowed",false)?;},
                    "Print"=>{
                        let print=&mut result.print;print.line_numbers=boolean("lineNumber",true)?;print.form_feed=boolean("formFeedPageBreak",false)?;print.colour_mode=node.number("printOption")?.unwrap_or(3);
                        for(index,key)in ["margeLeft","margeTop","margeRight","margeBottom"].into_iter().enumerate(){print.margins[index]=node.number(key)?.unwrap_or(0);}
                        for(index,key)in ["headerLeft","headerMiddle","headerRight"].into_iter().enumerate(){print.header[index]=node.attribute(key)?.unwrap_or_default();}
                        for(index,key)in ["footerLeft","footerMiddle","footerRight"].into_iter().enumerate(){print.footer[index]=node.attribute(key)?.unwrap_or_default();}
                        print.header_font=node.attribute("headerFontName")?.filter(|v|!v.is_empty()).unwrap_or(print.header_font.clone());print.footer_font=node.attribute("footerFontName")?.filter(|v|!v.is_empty()).unwrap_or(print.footer_font.clone());
                        print.header_size=node.number::<u8>("headerFontSize")?.filter(|v|(6..=72).contains(v)).unwrap_or(10);print.footer_size=node.number::<u8>("footerFontSize")?.filter(|v|(6..=72).contains(v)).unwrap_or(10);
                        let header=node.number::<u8>("headerFontStyle")?.unwrap_or(0);let footer=node.number::<u8>("footerFontStyle")?.unwrap_or(0);print.header_bold=header&1!=0;print.header_italic=header&2!=0;print.footer_bold=footer&1!=0;print.footer_italic=footer&2!=0;
                    },
                    "ScintillaPrimaryView"=>{
                        result.selection_single_foreground=boolean("selectedTextForegroundSingleColor",false)?;result.disable_advanced_scrolling=boolean("disableAdvancedScrolling",false)?;
                        result.nonprinting_codepoint=node.number::<u8>("npcMode")?.unwrap_or(0)==2;result.nonprinting_custom_colour=boolean("npcCustomColor",false)?;result.nonprinting_include_controls=boolean("npcIncludeCcUniEOL",false)?;result.prevent_control_input=boolean("npcNoInputC0",true)?;
                        result.border_width=node.number("borderWidth")?.unwrap_or(2);result.edge_columns=node.attribute("edgeMultiColumnPos")?.unwrap_or(result.edge_columns);result.edge_background=boolean("isEdgeBgMode",false)?;
                    },
                    "MarkAll"=>{result.mark_match_case=boolean("matchCase",false)?;result.mark_whole_word=boolean("wholeWordOnly",true)?;},
                    "SmartHighLight"=>{result.smart_highlight=text_bool();result.smart_another_view=boolean("onAnotherView",false)?;result.smart_match_case=boolean("matchCase",false)?;result.smart_whole_word=boolean("wholeWordOnly",true)?;result.smart_find_settings=boolean("useFindSettings",false)?;},
                    "TagsMatchHighLight"=>{result.tag_highlight=text_bool();result.tag_attributes=boolean("TagAttrHighLight",true)?;result.tag_non_html=boolean("HighLightNonHtmlZone",false)?;},
                    "FinderConfig"=>{result.search_one_entry_per_line=boolean("showOnlyOneEntryPerFoundLine",true)?;result.search_prefer_disk=boolean("FiF_ignoreunsavedChangesInOpenedFiles",false)?;},
                    "Searching"=>{
                        result.search_fill_directory=boolean("fillDirFieldFromActiveDoc",false)?;result.search_fill_selection=boolean("fillFindFieldWithSelected",true)?;result.search_fill_word=boolean("fillFindFieldSelectCaret",true)?;result.search_fill_limit=node.number("fillFindWhatThreshold")?.unwrap_or(1024);result.selection_threshold=node.number("inSelectionAutocheckThreshold")?.unwrap_or(1024);
                        result.search_monospace=boolean("monospacedFontFindDlg",false)?;result.search_remains_open=boolean("findDlgAlwaysVisible",false)?;
                    },
                    "TaskList"=>result.document_switcher=text_bool(),"MRU"=>result.switcher_mru=text_bool(),"CheckHistoryFiles"=>result.check_recent_files=text_bool(),
                    "titleBar"=>result.short_title=boolean("short",false)?,"ShortTitlebar"=>result.short_title=text_bool(),"MuteSounds"=>result.mute_sounds=text_bool(),
                    "multiInst"=>{result.instance_mode=node.number("setting")?.unwrap_or(0);for(index,key)in ["clipboardHistory","documentList","characterPanel","folderAsWorkspace","projectPanels","documentMap","fuctionList","pluginPanels"].into_iter().enumerate(){result.keep_panels_without_session[index]=boolean(key,false)?;}},
                    "ScintillaTechnology"=>result.rendering_technology=node.text.trim().parse().unwrap_or(0),
                    "largeFileRestriction"|"Performance"=>{result.large_allow_smart=boolean("allowSmartHilite",false)?;result.large_allow_braces=boolean("allowBraceMatch",false)?;result.suppress_large_warning=boolean("suppress2GBWarning",false)?;},
                    "noUpdate"=>{result.update_interval_days=node.number("intervalDays")?.unwrap_or(15);result.update_mode=node.number("autoUpdateMode")?.unwrap_or(if text_bool(){0}else{1});},
                    "openSaveDir"=>{},
                    "wordCharList"|"WordCharList"=>{result.custom_word_characters= !boolean("useDefault",true)?;result.word_characters=node.attribute("charsAdded")?.unwrap_or_default();},
                    "delimiterSelection"=>{if let Some(value)=node.number::<u32>("leftmostDelimiter")?.and_then(char::from_u32){result.delimiter_open=value.to_string();}
if let Some(value)=node.number::<u32>("rightmostDelimiter")?.and_then(char::from_u32){result.delimiter_close=value.to_string();}result.delimiter_multiline=boolean("delimiterSelectionOnEntireDocument",false)?;},
                    "workspaceExt"=>result.workspace_extension=node.text.trim().into(),
                    "Cloud"=>result.cloud_directory=node.attribute("path")?.unwrap_or_default(),
                    _=>{},
                }
            }
            result.rendering_technology=result.rendering_technology.min(3);
            result.validate()?;Ok(result)
        })?;
        let choice=profile.join("cloud").join("choice");
        if fs::metadata(&choice).is_ok_and(|m|m.len()<=65536)&& let Ok(value)=fs::read_to_string(choice){imported.cloud_directory=value.trim_end_matches(['\r','\n']).to_owned();}
        normalize_cloud(profile,&mut imported);
        Ok(imported)
    }
}

fn normalize_cloud(profile:&Path,settings:&mut Settings){
    if crate::identity::profile_anchor().as_deref()==Some(profile){
        let marker=profile.join("cloud-profile.json");
        if fs::metadata(&marker).is_ok_and(|m|m.len()<=65536)
            && let Ok(bytes)=fs::read(marker)&& serde_json::from_slice::<String>(&bytes).is_ok_and(|choice|choice.is_empty()){settings.cloud_directory.clear();}
    }
}

type Cached = Option<(PathBuf, Arc<Settings>)>;
static CURRENT: OnceLock<Mutex<Cached>>=OnceLock::new();
pub fn invalidate(){if let Ok(mut value)=CURRENT.get_or_init(||Mutex::new(None)).lock(){*value=None;}}
pub fn with_current<T>(read:impl FnOnce(&Settings)->T)->T{
    let profile=crate::identity::profile_dir().unwrap_or_default();
    let mut value=CURRENT.get_or_init(||Mutex::new(None)).lock().unwrap_or_else(|poison|poison.into_inner());
    if value.as_ref().is_none_or(|(path,_)|*path!=profile){*value=Some((profile.clone(),Arc::new(Settings::read(&profile).unwrap_or_default())));}
    let settings=Arc::clone(&value.as_ref().unwrap().1);
    drop(value);
    read(&settings)
}

#[cfg(test)]mod tests{
    use super::*;
    #[test]fn rejects_invalid_ranges_and_preserves_unicode_and_template_literals(){let mut s=Settings{dialog_font:"맑은 고딕".into(),..Default::default()};s.print.header[0]="$(FULL_CURRENT_PATH) — $(CURRENT_PRINTING_PAGE)".into();assert!(s.validate().is_ok());let data=serde_json::to_vec(&s).unwrap();let round:Settings=serde_json::from_slice(&data).unwrap();assert_eq!(round,s);s.search_fill_limit=0;assert!(s.validate().is_err());s.search_fill_limit=1024;s.edge_columns="80 120 x".into();assert!(s.validate().is_err());}
}

#[path="preferences_native.rs"]
pub mod native;

#[path="preferences_cloud.rs"]
pub mod cloud;
#[path="preferences_associations.rs"]
pub mod associations;

#[path="preferences_file_io.rs"]
pub(crate) mod file_io;

#[path="preferences_highlighting.rs"]
pub mod highlighting;

#[path="preferences_preview.rs"]
pub mod preview;
#[path="preferences_menu.rs"]
pub mod menu;

#[path="preferences_delimiter.rs"]
pub mod delimiter;

#[cfg(test)]
#[path="../tests/preferences_extra_import.rs"]
mod import_tests;

#[path="preferences_sound.rs"]
pub mod sound;

#[path="preferences_json.rs"]
pub(crate) mod json;
