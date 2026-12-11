use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, Read},
    path::PathBuf,
};

use quick_xml::{
    Reader, XmlVersion,
    events::{BytesStart, Event},
};

#[derive(Clone)]
pub(super) struct Environment {
    pub(super) ignore_case: bool,
    pub(super) start: char,
    pub(super) stop: char,
    pub(super) separator: char,
    pub(super) terminal: Option<char>,
    pub(super) extra: String,
}

impl Default for Environment {
    fn default() -> Self {
        Self {
            ignore_case: false,
            start: '(',
            stop: ')',
            separator: ',',
            terminal: None,
            extra: String::new(),
        }
    }
}

impl Environment {
    pub(super) fn word_char(&self, character: char) -> bool {
        word_char(character) || self.extra.contains(character)
    }

    pub(super) fn key(&self, name: &str) -> String {
        if self.ignore_case {
            name.to_lowercase()
        } else {
            name.to_owned()
        }
    }
}

pub(super) fn word_char(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

pub(super) struct Keyword {
    pub(super) name: String,
    pub(super) overloads: Vec<Overload>,
}

pub(super) struct Overload {
    pub(super) result: String,
    pub(super) description: String,
    pub(super) parameters: Vec<String>,
}

#[derive(Default)]
pub(super) struct Api {
    pub(super) environment: Environment,
    pub(super) entries: BTreeMap<String, Keyword>,
}

#[derive(Clone, Copy, PartialEq)]
enum Node {
    Other,
    Root,
    Completion,
    Environment,
    Keyword,
    Overload,
    Parameter,
}

impl Api {
    pub(super) fn load(lang_id: isize, custom: Option<&str>) -> io::Result<Self> {
        if let Some(name) = custom.or_else(|| file_name(lang_id))
            && let Some(api) = Self::override_api(name)?
        {
            return Ok(api);
        }
        if custom.is_some() {
            return Ok(Self::default());
        }
        let mut api = if let Some(xml) = xml_for(lang_id) {
            Self::read(xml)?
        } else {
            Self::default()
        };
        // The original tables include these names even where the Environment
        // does not list punctuation used in a macro or qualified identifier.
        api.environment.extra.push_str(match lang_id {
            2 | 3 | 7 => "#:.>",
            19 | 58 | 85 => ".$",
            24 => "\\",
            81 => "!:.",
            90 => ".",
            _ => "",
        });
        Ok(api)
    }

    fn override_api(name: &str) -> io::Result<Option<Self>> {
        const LIMIT: u64 = 8 * 1024 * 1024;
        if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\', ':', '\0']) {
            return Ok(None);
        }
        let executable = std::env::current_exe()?;
        let directories = crate::identity::profile_dir()
            .into_iter()
            .chain(executable.parent().map(PathBuf::from));
        for directory in directories {
            let path = directory.join("autoCompletion").join(format!("{name}.xml"));
            let file = match File::open(path) {
                Ok(file) => file,
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error),
            };
            let mut bytes = Vec::new();
            file.take(LIMIT + 1).read_to_end(&mut bytes)?;
            if bytes.len() as u64 > LIMIT {
                return Err(invalid_api("Autocomplete XML exceeds 8 MiB"));
            }
            let (xml, _) = crate::document::decode_auto(bytes)?;
            return Self::read(&xml).map(Some);
        }
        Ok(None)
    }

    pub(super) fn function(&self, name: &str) -> Option<&Keyword> {
        let lookup = |name| {
            self.entries
                .get(&self.environment.key(name))
                .filter(|entry| !entry.overloads.is_empty())
        };
        lookup(name).or_else(|| {
            let simple = name.rsplit(['.', ':', '>']).next()?;
            (simple != name).then(|| lookup(simple)).flatten()
        })
    }

    fn read(xml: &str) -> io::Result<Self> {
        let mut reader = Reader::from_str(xml);
        reader.config_mut().expand_empty_elements = true;
        let mut api = Self::default();
        api.environment.ignore_case = true;
        api.environment.terminal = Some(';');
        let mut keyword = None::<Keyword>;
        let mut callable = false;
        let mut overload = None::<Overload>;
        let mut stack = Vec::new();
        let mut autocomplete = false;
        loop {
            match reader.read_event().map_err(invalid_api)? {
                Event::Start(node) => {
                    let name = node.name();
                    let kind = match name.as_ref() {
                        "NotepadPlus" if stack.is_empty() => Node::Root,
                        "AutoComplete" if stack == [Node::Root] => {
                            autocomplete = true;
                            Node::Completion
                        }
                        "Environment" if stack == [Node::Root, Node::Completion] => {
                            Node::Environment
                        }
                        "KeyWord" if stack == [Node::Root, Node::Completion] => Node::Keyword,
                        "Overload"
                            if stack == [Node::Root, Node::Completion, Node::Keyword]
                                && callable =>
                        {
                            Node::Overload
                        }
                        "Param"
                            if stack
                                == [
                                    Node::Root,
                                    Node::Completion,
                                    Node::Keyword,
                                    Node::Overload,
                                ] =>
                        {
                            Node::Parameter
                        }
                        _ => Node::Other,
                    };
                    if stack.len() >= 32 {
                        return Err(invalid_api("Autocomplete XML is nested too deeply"));
                    }
                    stack.push(kind);
                    match kind {
                        Node::Environment => {
                            api.environment.ignore_case =
                                !attribute(&node, "ignoreCase")?.eq_ignore_ascii_case("no");
                            api.environment.start =
                                attribute(&node, "startFunc")?.chars().next().unwrap_or('(');
                            api.environment.stop =
                                attribute(&node, "stopFunc")?.chars().next().unwrap_or(')');
                            api.environment.separator = attribute(&node, "paramSeparator")?
                                .chars()
                                .next()
                                .unwrap_or(',');
                            api.environment.terminal =
                                attribute(&node, "terminal")?.chars().next().or(Some(';'));
                            api.environment.extra = attribute(&node, "additionalWordChar")?;
                        }
                        Node::Keyword => {
                            keyword = Some(Keyword {
                                name: attribute(&node, "name")?,
                                overloads: Vec::new(),
                            });
                            callable = attribute(&node, "func")?.eq_ignore_ascii_case("yes");
                        }
                        Node::Overload => {
                            overload = Some(Overload {
                                result: attribute(&node, "retVal")?,
                                description: attribute(&node, "descr")?,
                                parameters: Vec::new(),
                            });
                        }
                        Node::Parameter if let Some(overload) = &mut overload => {
                            overload.parameters.push(attribute(&node, "name")?);
                        }
                        _ => {}
                    }
                }
                Event::End(_) => match stack.pop() {
                    Some(Node::Overload)
                        if let (Some(keyword), Some(overload)) =
                            (&mut keyword, overload.take()) =>
                    {
                        keyword.overloads.push(overload);
                    }
                    Some(Node::Keyword) if let Some(keyword) = keyword.take() => {
                        if !keyword.name.is_empty()
                            && !keyword.name.contains(['\r', '\n', '\0', '\u{1f}'])
                        {
                            let key = api.environment.key(&keyword.name);
                            match api.entries.entry(key) {
                                std::collections::btree_map::Entry::Occupied(mut entry) => {
                                    entry.get_mut().overloads.extend(keyword.overloads)
                                }
                                std::collections::btree_map::Entry::Vacant(entry) => {
                                    entry.insert(keyword);
                                }
                            }
                        }
                        callable = false;
                    }
                    _ => {}
                },
                Event::Eof if autocomplete && stack.is_empty() => return Ok(api),
                Event::Eof => return Err(invalid_api("Expected NotepadPlus/AutoComplete")),
                _ => {}
            }
        }
    }
}

fn attribute(node: &BytesStart<'_>, name: &str) -> io::Result<String> {
    node.try_get_attribute(name)
        .map_err(invalid_api)?
        .map(|value| {
            value
                .normalized_value(XmlVersion::Explicit1_0)
                .map(|text| text.into_owned())
                .map_err(invalid_api)
        })
        .transpose()
        .map(Option::unwrap_or_default)
}

fn invalid_api(reason: impl std::fmt::Display) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("Invalid autocomplete data: {reason}"),
    )
}

macro_rules! catalog {
    ($($id:pat => $name:literal),* $(,)?) => {
        fn file_name(lang_id: isize) -> Option<&'static str> {
            Some(match lang_id { $($id => $name,)* _ => return None })
        }
        fn xml_for(lang_id: isize) -> Option<&'static str> {
            Some(match lang_id {
                $($id => include_str!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/PowerEditor/installer/APIs/", $name, ".xml")),)*
                _ => return None,
            })
        }
    };
}

catalog! {
        1 => "php",
        2 => "c",
        3 => "cpp",
        4 => "cs",
        6 => "java",
        7 => "rc",
        8 => "html",
        9 => "xml",
        12 => "batch",
        17 => "sql",
        18 => "vb",
        19 | 58 => "javascript",
        20 => "css",
        21 => "perl",
        22 => "python",
        23 => "lua",
        24 => "tex",
        27 => "actionscript",
        28 => "nsis",
        30 => "lisp",
        38 => "vhdl",
        40 => "autoit",
        48 => "cmake",
        50 => "cobol",
        52 => "d",
        53 => "powershell",
        56 => "coffee",
        60 => "BaanC",
        81 => "rust",
        85 => "typescript",
        88 => "gdscript",
        90 => "go",
        91 => "raku",
        93 => "sas",
}
