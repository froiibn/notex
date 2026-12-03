use std::{
    borrow::Cow,
    collections::HashMap,
    ffi::{OsStr, OsString},
    fs::File,
    io::{self, Read},
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};

use quick_xml::{Reader, XmlVersion, events::Event};
use serde::Serialize;
use windows_sys::{
    Win32::{
        Foundation::HWND,
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WS_POPUP},
    },
    core::w,
};

use crate::{
    document::{self, Encoding},
    editor::{Editor, Theme, UserLanguage},
    identity,
    session::{Snapshot, ThemeSource},
    udl_manager::catalog::Catalog,
};

use super::parser::{self, Symbol};

const MAX_RULE_BYTES: usize = 4 * 1024 * 1024;
// LangType::L_EXTERNAL and the range reserved by FunctionParsersManager for UDLs.
const LEGACY_PARSER_COUNT: isize = 97 + 25;

pub fn export_headless(
    files: &[PathBuf],
    language: Option<&str>,
    user_language: Option<&str>,
) -> io::Result<()> {
    let mut opened = None;
    let mut error = None;
    // The original command exports the active file, which is the last input
    // that can be opened.
    for path in files.iter().rev() {
        match document::load(path) {
            Ok((text, encoding)) => {
                opened = Some((path, text, encoding));
                break;
            }
            Err(source) => {
                error.get_or_insert_with(|| {
                    io::Error::new(source.kind(), format!("{}: {source}", path.display()))
                });
            }
        }
    }
    let Some((path, text, encoding)) = opened else {
        return error.map_or(Ok(()), Err);
    };
    let root = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Expected an input filename"))?
        .to_string_lossy();
    let profile = identity::profile_dir();
    let dark = crate::editor_settings::Settings::load()
        .and_then(|settings| crate::dark_mode::Theme::new(settings.appearance))
        .is_ok_and(|theme| theme.dark());
    let theme = profile
        .as_deref()
        .and_then(|profile| profile_theme(profile, dark));
    let explicit = language.and_then(language_id);
    let builtin = explicit.or_else(|| {
        Editor::detect_language(
            Some(path),
            Editor::content_language_hint(&text, encoding),
            theme.as_ref(),
        )
    });
    let builtin_id = Editor::legacy_language_id(None, builtin);
    let configured_users = if user_language.is_some() || explicit.is_none() {
        profile
            .as_deref()
            .map(profile_languages)
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let configured_user = if let Some(name) = user_language {
        configured_users
            .iter()
            .find(|language| language.name().eq_ignore_ascii_case(name))
    } else {
        UserLanguage::for_path(&configured_users, path, dark)
    };
    let user = configured_user.map(UserLanguage::name).or(user_language);
    let directories = rule_directories(profile.as_deref());

    let mut output = Export {
        leaves: Vec::new(),
        nodes: Vec::new(),
        root: &root,
    };
    if let Some(rule) = load_rule(&directories, builtin_id, user)? {
        let instance = unsafe { GetModuleHandleW(null()) };
        if instance.is_null() {
            return Err(io::Error::last_os_error());
        }
        Editor::register(instance)?;
        // A hidden built-in parent supplies the Win32 environment required by
        // Scintilla and never creates a regular notex window or starts a loop.
        let host = unsafe {
            CreateWindowExW(
                0,
                w!("Static"),
                null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                instance,
                null(),
            )
        };
        if host.is_null() {
            return Err(io::Error::last_os_error());
        }
        let host = HiddenParent(host);
        let editor = Editor::create(host.0, instance)?;
        editor.set_text(&text);
        if let Some(language) = configured_user {
            editor.set_user_language(language, 1, None);
        } else if user.is_none() {
            if let Some(id) = builtin {
                editor.set_language(id);
            } else {
                editor.set_language_for_path(Some(path));
            }
        }
        output.add(parser::symbols(&editor, &rule)?);
    }
    let mut name = path.as_os_str().to_owned();
    name.push(".result.json");
    let json = serde_json::to_string(&output)?;
    document::save(Path::new(&name), &json, Encoding::Utf8)
}

fn profile_theme(profile: &Path, dark: bool) -> Option<Theme> {
    match crate::theme_preferences::load(profile, dark).ok()?? {
        ThemeSource::Default => None,
        ThemeSource::Bundled(name) => Theme::bundled()
            .find(|(label, _)| *label == name)
            .and_then(|(_, xml)| Theme::from_xml(xml).ok()),
        ThemeSource::File(path) => Theme::load(Path::new(&OsString::from_wide(&path))).ok(),
    }
}

fn language_id(name: &str) -> Option<&'static str> {
    // The original command line uses "javascript", while its standalone
    // editor profile identifies the same language as "javascript.js".
    let name = if name.eq_ignore_ascii_case("javascript") {
        "javascript.js"
    } else {
        name
    };
    Editor::supported_languages()
        .find(|(id, label)| id.eq_ignore_ascii_case(name) || label.eq_ignore_ascii_case(name))
        .map(|(id, _)| id)
}

fn profile_languages(profile: &Path) -> Vec<UserLanguage> {
    let sources = match Catalog::open(profile) {
        Ok((_, Some(sources))) => sources,
        Ok((_, None)) => Snapshot::read_file(&profile.join("session.json"))
            .map(|snapshot| snapshot.user_language_sources)
            .unwrap_or_default(),
        Err(_) => Vec::new(),
    };
    let mut languages: Vec<UserLanguage> = Vec::new();
    for source in sources {
        let Ok(imported) = UserLanguage::from_xml(&source) else {
            continue;
        };
        for language in imported {
            if let Some(current) = languages
                .iter_mut()
                .find(|item| item.name() == language.name())
            {
                *current = language;
            } else {
                languages.push(language);
            }
        }
    }
    languages
}

pub(super) fn rule_directories(profile: Option<&Path>) -> Vec<PathBuf> {
    let mut directories = Vec::new();
    if let Some(profile) = profile {
        directories.push(profile.join("functionList"));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent().map(|parent| parent.join("functionList"))
        && !directories.contains(&dir)
    {
        directories.push(dir);
    }
    directories
}

pub(super) fn load_rule(
    directories: &[PathBuf],
    builtin_id: isize,
    user: Option<&str>,
) -> io::Result<Option<Cow<'static, str>>> {
    let mut assigned = None;
    for dir in directories {
        if let Some(xml) = read_xml(&dir.join("overrideMap.xml"))?
            && let Ok(Some(mapping)) = association(&xml, builtin_id, user)
        {
            assigned = mapping;
            break;
        }
    }
    let bundled = if let Some(user) = user {
        parser::user_rule(user)
    } else {
        parser::builtin_rule(builtin_id)
    };
    let conventional = if assigned.is_none() && bundled.is_none() && user.is_none() {
        Editor::language_id_from_legacy(builtin_id).map(|id| format!("{id}.xml"))
    } else {
        None
    };
    let filename = assigned
        .as_deref()
        .or_else(|| bundled.map(|rule| rule.filename))
        .or(conventional.as_deref());
    let Some(filename) = filename else {
        return Ok(None);
    };
    if filename.contains([':', '/', '\\', '<', '>', '|', '?', '*', '"'])
        || filename.ends_with(['.', ' '])
        || Path::new(filename).file_name() != Some(OsStr::new(filename))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Expected a Function List parser filename, found {filename:?}"),
        ));
    }
    for dir in directories {
        if let Some(xml) = read_xml(&dir.join(filename))? {
            return Ok(Some(Cow::Owned(xml)));
        }
    }
    Ok(parser::rule_for_filename(filename).map(|rule| Cow::Borrowed(rule.xml)))
}

// A valid map can have no association for this language. That is distinct
// from an unusable map, for which the original consults the installed one.
fn association(
    xml: &str,
    builtin_id: isize,
    user: Option<&str>,
) -> io::Result<Option<Option<String>>> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().expand_empty_elements = true;
    let mut elements = Vec::new();
    let mut has_root = false;
    let mut has_function_list = false;
    let mut result = None;
    loop {
        match reader.read_event().map_err(invalid_data)? {
            Event::Start(node) => {
                let name = node.name().as_ref().to_owned();
                let path = elements.as_slice();
                if path.is_empty() && name == "NotepadPlus" {
                    has_root = true;
                } else if path == ["NotepadPlus"] && name == "functionList" {
                    has_function_list = true;
                }
                if path != ["NotepadPlus", "functionList", "associationMap"]
                    || name != "association"
                {
                    elements.push(name);
                    continue;
                }
                let attribute = |key: &str| {
                    node.try_get_attribute(key)
                        .map_err(invalid_data)?
                        .map(|value| {
                            value
                                .normalized_value(XmlVersion::Explicit1_0)
                                .map(Cow::into_owned)
                                .map_err(invalid_data)
                        })
                        .transpose()
                };
                let lang_id = attribute("langID")?
                    .and_then(|value| value.trim().parse::<isize>().ok())
                    .filter(|id| (0..LEGACY_PARSER_COUNT).contains(id));
                let matched = if let Some(user) = user {
                    lang_id.is_none() && attribute("userDefinedLangName")?.as_deref() == Some(user)
                } else {
                    lang_id == Some(builtin_id)
                };
                if matched
                    && (user.is_none() || result.is_none())
                    && let Some(filename) = attribute("id")?.filter(|id| !id.is_empty())
                {
                    result = Some(filename);
                }
                elements.push(name);
            }
            Event::End(_) => {
                elements.pop();
            }
            Event::Eof => {
                return Ok((has_root && has_function_list && elements.is_empty()).then_some(result));
            }
            _ => {}
        }
    }
}

fn read_xml(path: &Path) -> io::Result<Option<String>> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    file.take(MAX_RULE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_RULE_BYTES {
        return Err(invalid_data(format!(
            "Function List XML is too large: {}",
            path.display()
        )));
    }
    document::decode_auto_for_path(bytes, path).map(|(xml, _)| Some(xml))
}

fn invalid_data(reason: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason.to_string())
}

struct HiddenParent(HWND);

impl Drop for HiddenParent {
    fn drop(&mut self) {
        unsafe { DestroyWindow(self.0) };
    }
}

#[derive(Serialize)]
struct Export<'a> {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    leaves: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    nodes: Vec<Node>,
    root: &'a str,
}

#[derive(Serialize)]
struct Node {
    leaves: Vec<String>,
    name: String,
}

impl Export<'_> {
    fn add(&mut self, symbols: Vec<Symbol>) {
        let mut indices = HashMap::new();
        for Symbol { name, group, .. } in symbols {
            if let Some(group) = group.filter(|group| !group.name.is_empty()) {
                let index = *indices.entry(group.name.clone()).or_insert_with(|| {
                    let index = self.nodes.len();
                    self.nodes.push(Node {
                        leaves: Vec::new(),
                        name: group.name,
                    });
                    index
                });
                self.nodes[index].leaves.push(name);
            } else {
                self.leaves.push(name);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_override_precedence_uses_last_builtin_and_first_udl() {
        let xml = r#"<NotepadPlus><functionList><associationMap>
            <association id="before.xml" langID=" 22 " />
            <association id="after.xml" langID="22" />
            <association id="first.xml" langID="-1" userDefinedLangName="UDL" />
            <association id="later.xml" userDefinedLangName="UDL" />
        </associationMap></functionList></NotepadPlus>"#;
        assert_eq!(
            association(xml, 22, None).unwrap(),
            Some(Some("after.xml".into()))
        );
        assert_eq!(
            association(xml, 0, Some("UDL")).unwrap(),
            Some(Some("first.xml".into()))
        );
        assert_eq!(association(xml, 0, Some("udl")).unwrap(), Some(None));
        assert_eq!(
            association("<NotepadPlus><functionList /></NotepadPlus>", 22, None).unwrap(),
            Some(None)
        );
        assert_eq!(association("<NotepadPlus />", 22, None).unwrap(), None);
        assert!(parser::rule_for_filename("cobol-free.xml").is_some());
    }
}
