use std::cell::Cell;
use std::ffi::{CStr, CString, c_char, c_void};
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;
use std::ptr::null_mut;

use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use windows_sys::Win32::Foundation::{HMODULE, HWND};
use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_PIN, GetModuleHandleExW,
    GetProcAddress,
};
use windows_sys::Win32::UI::WindowsAndMessaging::SendMessageW;

pub const FIRST_ID: isize = 97; // L_EXTERNAL in Notepad_plus_msgs.h.
const FIRST_COMMAND: u16 = 46165; // IDM_LANG_EXTERNAL in menuCmdID.h.
const LEGACY_COMMANDS: u16 = 15;
const EXTRA_COMMAND: u16 = 46211; // After the original User Defined Language IDs.
const MAX_LEXERS: usize = 30;
const MAX_NAME: usize = 128;
const MAX_XML: u64 = 2 * 1024 * 1024;
const SCI_SETILEXER: u32 = 4033;
const SCI_GETLEXERLANGUAGE: u32 = 4012;
const SCI_SETKEYWORDS: u32 = 4005;

type GetLexerCount = unsafe extern "system" fn() -> i32;
type GetLexerName = unsafe extern "system" fn(u32, *mut c_char, i32);
type CreateLexer = unsafe extern "system" fn(*const c_char) -> *mut c_void;
type Export = unsafe extern "system" fn() -> isize;

#[repr(i32)]
#[derive(Clone, Copy, Default, Eq, PartialEq)]
pub enum ExternalIndent {
    #[default]
    Standard = 0,
    CLike = 1,
    Custom = 2,
}

impl ExternalIndent {
    pub fn from_legacy(value: isize) -> Option<Self> {
        match value {
            0 => Some(Self::Standard),
            1 => Some(Self::CLike),
            2 => Some(Self::Custom),
            _ => None,
        }
    }
}

pub struct ExternalLexer {
    index: u16,
    module_order: usize,
    name: CString,
    description: Option<String>,
    default_extensions: String,
    user_extensions: String,
    default_order: Option<usize>,
    excluded: bool,
    styles: Vec<Style>,
    default_keywords: [String; 9],
    user_keywords: [String; 9],
    tab_width: Option<u8>,
    insert_spaces: bool,
    backspace_unindent: bool,
    comment_line: String,
    comment_open: String,
    comment_close: String,
    indent: Cell<ExternalIndent>,
    module: HMODULE,
    pinned: Cell<bool>,
    create: CreateLexer,
}

impl ExternalLexer {
    pub fn id(&self) -> isize {
        FIRST_ID + self.index as isize
    }

    pub fn command(&self) -> u16 {
        if self.index < LEGACY_COMMANDS {
            FIRST_COMMAND + self.index
        } else {
            EXTRA_COMMAND + self.index - LEGACY_COMMANDS
        }
    }

    pub fn name(&self) -> &str {
        self.name
            .to_str()
            .expect("registered lexer names are UTF-8")
    }

    pub fn description(&self) -> &str {
        self.description.as_deref().unwrap_or_else(|| self.name())
    }

    pub fn excluded(&self) -> bool {
        self.excluded
    }

    pub fn for_style_extension<'a>(extension: &str, lexers: &'a [Self]) -> Option<&'a Self> {
        lexers
            .iter()
            .filter(|lexer| extension_matches(&lexer.user_extensions, extension))
            .min_by(|left, right| style_order(left.description(), right.description()))
    }

    pub fn for_default_extension<'a>(extension: &str, lexers: &'a [Self]) -> Option<&'a Self> {
        // Each plugin's Languages XML is appended during loading. Within
        // that XML the last Language declaration wins regardless of export order.
        let rank = |lexer: &Self| (lexer.module_order, lexer.default_order.unwrap_or_default());
        lexers
            .iter()
            .filter(|lexer| extension_matches(&lexer.default_extensions, extension))
            .max_by_key(|lexer| rank(lexer))
    }

    pub fn tab_settings(&self) -> Option<(u8, bool, bool)> {
        self.tab_width
            .map(|width| (width, self.insert_spaces, self.backspace_unindent))
    }

    pub fn comment_syntax(&self) -> Option<crate::comments::CommentSyntax<'_>> {
        (!self.comment_line.is_empty()
            || (!self.comment_open.is_empty() && !self.comment_close.is_empty()))
        .then_some(crate::comments::CommentSyntax {
            line: &self.comment_line,
            open: &self.comment_open,
            close: &self.comment_close,
            ..Default::default()
        })
    }

    pub fn indent_mode(&self) -> ExternalIndent {
        self.indent.get()
    }

    pub fn set_indent_mode(&self, value: ExternalIndent) {
        self.indent.set(value);
    }

    /// Install a lexer on this document. Cloned views share the instance.
    pub fn attach(&self, editor: HWND) -> io::Result<bool> {
        let mut existing = [0u8; MAX_NAME];
        let length = unsafe { SendMessageW(editor, SCI_GETLEXERLANGUAGE, 0, 0) };
        if length == self.name.as_bytes().len() as isize {
            unsafe {
                SendMessageW(
                    editor,
                    SCI_GETLEXERLANGUAGE,
                    0,
                    existing.as_mut_ptr() as isize,
                );
            }
            if CStr::from_bytes_until_nul(&existing).is_ok_and(|name| name == self.name.as_c_str())
            {
                return Ok(false);
            }
        }

        // Scintilla owns ILexer5 after SCI_SETILEXER. Its native destructor can
        // run during window destruction, even after a startup error.
        if !self.pinned.get() {
            let mut module = null_mut();
            if unsafe {
                GetModuleHandleExW(
                    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN,
                    self.module.cast(),
                    &mut module,
                )
            } == 0
            {
                return Err(io::Error::last_os_error());
            }
            self.pinned.set(true);
        }
        let mut lexer = null_mut();
        if unsafe { crate::plugin_ffi::notex_external_create(self.create as *const _, self.name.as_ptr(), &mut lexer) } == 0 {
            return Err(io::Error::other("The plugin lexer factory raised a native exception"));
        }
        if lexer.is_null() {
            return Err(io::Error::other("The plugin failed to create its lexer"));
        }
        unsafe { SendMessageW(editor, SCI_SETILEXER, 0, lexer as isize) };
        for (index, (default, user)) in self
            .default_keywords
            .iter()
            .zip(&self.user_keywords)
            .enumerate()
        {
            let words = match (default.is_empty(), user.is_empty()) {
                (true, _) => std::borrow::Cow::Borrowed(user.as_str()),
                (_, true) => std::borrow::Cow::Borrowed(default.as_str()),
                _ => std::borrow::Cow::Owned(format!("{default} {user}")),
            };
            if !words.is_empty()
                && let Ok(words) = CString::new(words.as_bytes())
            {
                unsafe { SendMessageW(editor, SCI_SETKEYWORDS, index, words.as_ptr() as isize) };
            }
        }
        Ok(true)
    }

    pub fn apply_styles(&self, editor: HWND) {
        for style in &self.styles {
            let id = usize::from(style.id);
            for (message, value) in [
                (2051, style.foreground.map(|color| color as isize)), // SCI_STYLESETFORE
                (2052, style.background.map(|color| color as isize)), // SCI_STYLESETBACK
                (2053, style.flags.map(|flags| isize::from(flags & 1 != 0))), // SCI_STYLESETBOLD
                (2054, style.flags.map(|flags| isize::from(flags & 2 != 0))), // SCI_STYLESETITALIC
                (2055, style.size.map(|size| size as isize)),         // SCI_STYLESETSIZE
                (2056, style.font.as_ref().map(|font| font.as_ptr() as isize)), // SCI_STYLESETFONT
                (2059, style.flags.map(|flags| isize::from(flags & 4 != 0))), // SCI_STYLESETUNDERLINE
            ] {
                if let Some(value) = value {
                    unsafe { SendMessageW(editor, message, id, value) };
                }
            }
        }
    }
}

pub fn style_order(left: &str, right: &str) -> std::cmp::Ordering {
    left.encode_utf16().cmp(right.encode_utf16())
}

fn extension_matches(list: &str, extension: &str) -> bool {
    list.split_whitespace().any(|candidate| {
        candidate
            .trim_start_matches('.')
            .eq_ignore_ascii_case(extension)
    })
}

#[derive(Default)]
struct Style {
    id: u8,
    foreground: Option<u32>,
    background: Option<u32>,
    font: Option<CString>,
    size: Option<u16>,
    flags: Option<u8>,
}

/// The module must be an authorized, live plugin on the application GUI
/// thread. The returned registry entries must live inside its plugin host.
pub(crate) unsafe fn register(
    module: HMODULE,
    module_path: &Path,
    existing: &[ExternalLexer],
) -> io::Result<Vec<ExternalLexer>> {
    // ILexer5 is a C++ interface. The original plugin ABI uses MSVC's vtable
    // layout, which a GNU build of Scintilla cannot consume.
    if !cfg!(target_env = "msvc") || existing.len() >= MAX_LEXERS {
        return Ok(Vec::new());
    }
    let Some(count) = (unsafe { GetProcAddress(module, c"GetLexerCount".as_ptr().cast()) }) else {
        return Ok(Vec::new());
    };
    let count = unsafe { std::mem::transmute::<Export, GetLexerCount>(count) };
    let get_name =
        unsafe { std::mem::transmute::<Export, GetLexerName>(export(module, c"GetLexerName")?) };
    let create =
        unsafe { std::mem::transmute::<Export, CreateLexer>(export(module, c"CreateLexer")?) };
    let mut exported_count = 0;
    if unsafe { crate::plugin_ffi::notex_external_count(count as *const _, &mut exported_count) } == 0 {
        return Err(invalid("GetLexerCount raised a native exception"));
    }
    if exported_count < 0 { return Err(invalid("GetLexerCount returned a negative count")); }
    let count = exported_count.min(MAX_LEXERS as i32) as usize;
    let mut lexers: Vec<ExternalLexer> = Vec::new();
    for index in 0..count {
        let mut bytes = [0u8; MAX_NAME];
        if unsafe { crate::plugin_ffi::notex_external_name(get_name as *const _, index as u32, bytes.as_mut_ptr().cast(), bytes.len() as i32) } == 0 {
            return Err(invalid("GetLexerName raised a native exception"));
        }
        let Ok(name) = CStr::from_bytes_until_nul(&bytes) else {
            continue;
        };
        let Ok(text) = name.to_str() else {
            continue;
        };
        if text.trim() != text
            || text.is_empty()
            || text.chars().any(char::is_control)
            || crate::editor::Editor::supported_languages().any(|(id, label)| {
                id.eq_ignore_ascii_case(text) || label.eq_ignore_ascii_case(text)
            })
            || existing
                .iter()
                .chain(&lexers)
                .any(|lexer| lexer.name().eq_ignore_ascii_case(text))
        {
            continue;
        }
        lexers.push(ExternalLexer {
            index: (existing.len() + lexers.len()) as u16,
            module_order: existing.len(),
            name: name.to_owned(),
            description: None,
            default_extensions: String::new(),
            user_extensions: String::new(),
            default_order: None,
            excluded: false,
            styles: Vec::new(),
            default_keywords: Default::default(),
            user_keywords: Default::default(),
            tab_width: None,
            insert_spaces: false,
            backspace_unindent: false,
            comment_line: String::new(),
            comment_open: String::new(),
            comment_close: String::new(),
            indent: Cell::default(),
            module,
            pinned: Cell::default(),
            create,
        });
        if existing.len() + lexers.len() == MAX_LEXERS {
            break;
        }
    }
    if !lexers.is_empty() {
        parse_config(&read_config(module_path)?, &mut lexers)?;
    }
    Ok(lexers)
}

fn export(module: HMODULE, name: &CStr) -> io::Result<Export> {
    unsafe { GetProcAddress(module, name.as_ptr().cast()) }
        .ok_or_else(|| invalid(format!("Missing lexer export {}", name.to_string_lossy())))
}

fn read_config(module: &Path) -> io::Result<String> {
    let file_name = module.with_extension("xml");
    let file_name = file_name
        .file_name()
        .ok_or_else(|| invalid("Invalid lexer module path"))?;
    let executable = std::env::current_exe()?;
    let install = executable
        .parent()
        .ok_or_else(|| invalid("Missing installation folder"))?;
    let relative = Path::new("plugins").join("Config").join(file_name);
    let file = match File::open(install.join(&relative)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let profile = crate::identity::profile_dir().ok_or(error)?;
            File::open(profile.join(relative))?
        }
        other => other?,
    };
    let mut bytes = Vec::new();
    file.take(MAX_XML + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_XML {
        return Err(invalid("External lexer XML exceeds its size limit"));
    }
    crate::document::decode_auto(bytes).map(|(xml, _)| xml)
}

fn parse_config(xml: &str, lexers: &mut [ExternalLexer]) -> io::Result<()> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().expand_empty_elements = true;
    let mut root = false;
    let mut parents: Vec<String> = Vec::new();
    let mut active = None;
    let mut language_order = 0;
    loop {
        match reader.read_event().map_err(invalid)? {
            Event::Start(node) => {
                let name = node.name();
                match (parents.len(), name.as_ref()) {
                    (0, "NotepadPlus") if !root => root = true,
                    (0, _) => return Err(invalid("Expected one NotepadPlus XML root")),
                    (2, "Language" | "LexerType")
                        if parents[1] == "Languages" && name.as_ref() == "Language"
                            || parents[1] == "LexerStyles" && name.as_ref() == "LexerType" =>
                    {
                        active = attribute(&node, "name")?
                            .and_then(|name| lexers.iter().position(|lexer| lexer.name() == name));
                        if let Some(index) = active {
                            let lexer = &mut lexers[index];
                            if name.as_ref() == "Language" {
                                lexer.default_extensions =
                                    attribute(&node, "ext")?.unwrap_or_default();
                                lexer.default_order = Some(language_order);
                                language_order += 1;
                                if lexer.description.is_none() {
                                    lexer.description = attribute(&node, "desc")?;
                                }
                                if let Some(tabs) = attribute(&node, "tabSettings")?
                                    .and_then(|value| value.parse::<u8>().ok())
                                {
                                    lexer.tab_width = (tabs & 0x7f != 0).then_some(tabs & 0x7f);
                                    lexer.insert_spaces = tabs & 0x80 != 0;
                                }
                                lexer.backspace_unindent = attribute(&node, "backspaceUnindent")?
                                    .as_deref()
                                    == Some("yes");
                                lexer.comment_line =
                                    attribute(&node, "commentLine")?.unwrap_or_default();
                                lexer.comment_open =
                                    attribute(&node, "commentStart")?.unwrap_or_default();
                                lexer.comment_close =
                                    attribute(&node, "commentEnd")?.unwrap_or_default();
                            } else {
                                if let Some(description) = attribute(&node, "desc")? {
                                    lexer.description = Some(description);
                                }
                                lexer.user_extensions =
                                    attribute(&node, "ext")?.unwrap_or_default();
                                lexer.excluded =
                                    attribute(&node, "excluded")?.as_deref() == Some("yes");
                            }
                        }
                    }
                    (3, "Keywords" | "WordsStyle") if active.is_some() => {
                        let lexer = &mut lexers[active.expect("active lexer")];
                        if name.as_ref() == "WordsStyle"
                            && parents[2] == "LexerType"
                            && let Some(style) = parse_style(&node)?
                        {
                            lexer.styles.push(style);
                        }
                        let class = match (parents[2].as_str(), name.as_ref()) {
                            ("Language", "Keywords") => "name",
                            ("LexerType", "WordsStyle") => "keywordClass",
                            _ => "",
                        };
                        if !class.is_empty()
                            && let Some(set) =
                                attribute(&node, class)?.and_then(|class| keyword_set(&class))
                        {
                            let words = read_words(&mut reader, &node)?;
                            let list = if name.as_ref() == "Keywords" {
                                &mut lexer.default_keywords
                            } else {
                                &mut lexer.user_keywords
                            };
                            list[set] = words;
                            continue;
                        }
                    }
                    _ => {}
                }
                if parents.len() == 64 {
                    return Err(invalid("External lexer XML nests too deeply"));
                }
                parents.push(name.as_ref().to_owned());
            }
            Event::End(_) => {
                if parents.len() == 3 {
                    active = None;
                }
                parents.pop();
            }
            Event::DocType(_) => return Err(invalid("External lexer XML cannot declare a DTD")),
            Event::Eof if root && parents.is_empty() => return Ok(()),
            Event::Eof => return Err(invalid("Incomplete external lexer XML")),
            _ => {}
        }
    }
}

fn attribute(node: &BytesStart<'_>, name: &str) -> io::Result<Option<String>> {
    node.try_get_attribute(name)
        .map_err(invalid)?
        .map(|value| {
            value
                .normalized_value(XmlVersion::Explicit1_0)
                .map_err(invalid)
                .map(|value| value.trim().to_owned())
        })
        .transpose()
        .map(|value| value.filter(|value| !value.is_empty()))
}

fn parse_style(node: &BytesStart<'_>) -> io::Result<Option<Style>> {
    let Some(id) = attribute(node, "styleID")?.and_then(|value| value.parse::<u8>().ok()) else {
        return Ok(None);
    };
    let flags = attribute(node, "colorStyle")?
        .and_then(|value| value.parse::<u8>().ok())
        .unwrap_or(3);
    let color = |name, enabled: bool| -> io::Result<Option<u32>> {
        if !enabled {
            return Ok(None);
        }
        let rgb = attribute(node, name)?.and_then(|value| u32::from_str_radix(&value, 16).ok());
        Ok(rgb
            .filter(|&rgb| rgb <= 0xff_ffff)
            .map(|rgb| ((rgb & 0xff) << 16) | (rgb & 0xff00) | (rgb >> 16)))
    };
    Ok(Some(Style {
        id,
        foreground: color("fgColor", flags & 1 != 0)?,
        background: color("bgColor", flags & 2 != 0)?,
        font: attribute(node, "fontName")?.and_then(|font| CString::new(font).ok()),
        size: attribute(node, "fontSize")?
            .and_then(|value| value.parse::<u16>().ok())
            .filter(|&size| size != 0),
        flags: attribute(node, "fontStyle")?.and_then(|value| value.parse::<u8>().ok()),
    }))
}

fn read_words(reader: &mut Reader<&[u8]>, node: &BytesStart<'_>) -> io::Result<String> {
    let mut text = String::new();
    loop {
        match reader.read_event().map_err(invalid)? {
            Event::Text(value) => text.push_str(&value.xml_content(XmlVersion::Explicit1_0)),
            Event::CData(value) => text.push_str(&value.xml_content(XmlVersion::Explicit1_0)),
            Event::GeneralRef(reference) => {
                if let Some(character) = reference.resolve_char_ref().map_err(invalid)? {
                    text.push(character);
                } else if let Some(value) = resolve_predefined_entity(reference.as_ref()) {
                    text.push_str(value);
                } else {
                    return Err(invalid("Unknown entity in lexer keywords"));
                }
            }
            Event::End(end) if end.name() == node.name() => return Ok(text.trim().to_owned()),
            Event::Comment(_) => {}
            _ => return Err(invalid("Invalid lexer keyword list")),
        }
    }
}

fn keyword_set(name: &str) -> Option<usize> {
    match name {
        "instre1" => Some(0),
        "instre2" => Some(1),
        "type1" => Some(2),
        "type2" => Some(3),
        "type3" => Some(4),
        "type4" => Some(5),
        "type5" => Some(6),
        "type6" => Some(7),
        "type7" => Some(8),
        value if value.len() == 1 => value.parse::<usize>().ok().filter(|&index| index < 9),
        _ => None,
    }
}

fn invalid(error: impl ToString) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}
