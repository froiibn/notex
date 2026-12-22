use std::collections::BTreeMap;
use std::env;
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};

use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

#[derive(Default)]
struct Catalog {
    name: String,
    file_name: String,
    rtl: bool,
    untitled_prefix: Option<String>,
    main: BTreeMap<String, String>,
    submenus: BTreeMap<String, String>,
    commands: BTreeMap<u16, String>,
    preferences: BTreeMap<u16, String>,
    dialogs: BTreeMap<(String, u16), String>,
}

pub fn generate(directory: &Path) {
    println!("cargo:rerun-if-changed={}", directory.display());
    let mut files: Vec<_> = fs::read_dir(directory)
        .expect("read bundled menu languages")
        .map(|entry| entry.expect("read menu language entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "xml"))
        .collect();
    // The interface is in Korean and English only.
    files.retain(|path| path.file_stem().is_some_and(|id| id == "english" || id == "korean"));
    files.sort_unstable();
    let mut catalogs = BTreeMap::new();
    for path in files {
        let id = path
            .file_stem()
            .and_then(|id| id.to_str())
            .expect("locale ID");
        let catalog = fs::read_to_string(&path)
            .map_err(|error| error.to_string())
            .and_then(|xml| parse(&xml));
        match catalog {
            Ok(catalog) => {
                catalogs.insert(id.to_owned(), catalog);
            }
            Err(error) => println!("cargo:warning=Skipping menu locale {id}: {error}"),
        }
    }
    catalogs
        .entry("english".to_owned())
        .or_insert_with(|| Catalog {
            name: "English".to_owned(),
            file_name: "english.xml".to_owned(),
            ..Catalog::default()
        });

    let mut generated = String::from("static CATALOG: &[Locale] = &[\n");
    for (id, catalog) in catalogs {
        let korean = id == "korean";
        writeln!(
            generated,
            "    Locale {{ id: {id:?}, name: {:?}, source_filename: {:?}, rtl: {}, untitled_prefix: {:?},",
            catalog.name, catalog.file_name, catalog.rtl, catalog.untitled_prefix.as_deref().unwrap_or("new "),
        )
        .unwrap();
        for (field, labels) in [("main", catalog.main), ("submenus", catalog.submenus)] {
            writeln!(generated, "        {field}: &[").unwrap();
            for (key, label) in labels {
                writeln!(generated, "            ({key:?}, {label:?}),").unwrap();
            }
            generated.push_str("        ],\n");
        }
        generated.push_str("        commands: &[\n");
        for (id, label) in catalog.commands {
            // The original calls Mark a bookmark (책갈피), which is another feature.
            let label = if id == 43054 && korean { "표시(&M)..." } else { &label };
            writeln!(generated, "            ({id}, {label:?}),").unwrap();
        }
        generated.push_str("        ],\n        preferences: &[\n");
        for (id, label) in catalog.preferences {
            writeln!(generated, "            ({id}, {label:?}),").unwrap();
        }
        generated.push_str("        ],\n        dialogs: &[\n");
        for ((dialog, id), label) in catalog.dialogs {
            writeln!(generated, "            ({dialog:?}, {id}, {label:?}),").unwrap();
        }
        generated.push_str("        ],\n    },\n");
    }
    generated.push_str("];\n");
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    fs::write(output.join("menu_localization.rs"), generated)
        .expect("write generated menu locales");
}

fn parse(xml: &str) -> Result<Catalog, String> {
    let mut reader = Reader::from_str(xml);
    let mut catalog = Catalog::default();
    let mut path = Vec::new();
    let mut seen_root = false;
    loop {
        match reader.read_event().map_err(|error| error.to_string())? {
            Event::Start(node) => {
                if path.is_empty() {
                    if seen_root || node.name().as_ref() != "NotepadPlus" {
                        return Err("Invalid native language root".to_owned());
                    }
                    seen_root = true;
                }
                catalog.read(&path, &node)?;
                path.push(node.name().as_ref().to_owned());
            }
            Event::Empty(node) => {
                if path.is_empty() {
                    return Err("Invalid empty native language root".to_owned());
                }
                catalog.read(&path, &node)?;
            }
            Event::End(_) => {
                path.pop();
            }
            Event::DocType(_) => return Err("DOCTYPE is unsupported".to_owned()),
            Event::Eof => break,
            _ => {}
        }
    }
    if !path.is_empty() || catalog.name.is_empty() || catalog.file_name.is_empty() {
        return Err("Incomplete native language XML".to_owned());
    }
    Ok(catalog)
}

impl Catalog {
    fn read(&mut self, path: &[String], node: &BytesStart<'_>) -> Result<(), String> {
        let tag = node.name();
        let tag = tag.as_ref();
        let mut ancestors = path.iter().map(String::as_str);
        if ancestors.next() != Some("NotepadPlus") {
            return Ok(());
        }
        if tag == "Native-Langue" && path.len() == 1 {
            if !self.name.is_empty() {
                return Err("Multiple native language definitions".to_owned());
            }
            self.name = attribute(node, "name")?
                .and_then(clean_label)
                .unwrap_or_default();
            self.file_name = attribute(node, "filename")?.unwrap_or_default();
            self.rtl =
                attribute(node, "RTL")?.is_some_and(|value| value.eq_ignore_ascii_case("yes"));
            return Ok(());
        }
        if tag == "tab-untitled-string" && path == ["NotepadPlus", "Native-Langue", "MiscStrings"] {
            if let Some(value) = attribute(node, "value")? {
                let trailing = &value[value.trim_end().len()..];
                self.untitled_prefix = clean_label(value.clone()).map(|mut label| {
                    label.push_str(trailing);
                    label
                });
            }
            return Ok(());
        }
        if path.get(1).is_some_and(|tag| tag == "Native-Langue")
            && path.get(2).is_some_and(|tag| tag == "Dialog")
        {
            if tag == "Item" {
                if let Some(id) = attribute(node, "id")?.and_then(|value| value.parse().ok())
                    && let Some(label) = attribute(node, "name")?.and_then(clean_label)
                {
                    self.dialogs.insert((path[3..].join("/"), id), label);
                }
            } else if let Some(label) = attribute(node, "title")?.and_then(clean_label) {
                let mut key = path[3..].to_vec();
                key.push(tag.to_owned());
                self.dialogs.insert((key.join("/"), 0), label);
            }
            if path.len() == 3 && tag == "Preference" {
                if let Some(title) = attribute(node, "title")?.and_then(clean_label) {
                    self.preferences.insert(0, title);
                }
            } else if path.get(3).is_some_and(|tag| tag == "Preference")
                && tag == "Item"
                && let Some(id) = attribute(node, "id")?.and_then(|value| value.parse().ok())
                && matches!(id, 6335 | 6402..=6404 | 6432 | 6433
                    | 6808..=6810 | 6815 | 6816 | 6824 | 6872 | 7162..=7164)
                && let Some(label) = attribute(node, "name")?.and_then(clean_label)
            {
                self.preferences.insert(id, label);
            }
        }
        if tag != "Item"
            || path.len() != 5
            || ancestors.next() != Some("Native-Langue")
            || ancestors.next() != Some("Menu")
            || ancestors.next() != Some("Main")
        {
            return Ok(());
        }
        let Some(label) = attribute(node, "name")?.and_then(clean_label) else {
            return Ok(());
        };
        match ancestors.next() {
            Some("Entries") => {
                if let Some(key) = attribute(node, "menuId")? {
                    self.main.insert(key, label);
                }
            }
            Some("SubEntries") => {
                if let Some(key) = attribute(node, "subMenuId")? {
                    self.submenus.insert(key, label);
                }
            }
            Some("Commands") => {
                if let Some(id) = attribute(node, "id")?.and_then(|value| value.parse().ok()) {
                    self.commands.insert(id, label);
                }
            }
            _ => {}
        }
        Ok(())
    }
}

fn attribute(node: &BytesStart<'_>, key: &str) -> Result<Option<String>, String> {
    node.try_get_attribute(key)
        .map_err(|error| error.to_string())?
        .map(|attribute| {
            attribute
                .normalized_value(XmlVersion::Explicit1_0)
                .map(|value| value.into_owned())
                .map_err(|error| error.to_string())
        })
        .transpose()
}

fn clean_label(label: String) -> Option<String> {
    let label = label.trim();
    if label.is_empty() || label.chars().any(char::is_control) {
        return None;
    }
    let lower = label.to_ascii_lowercase();
    let mut clean = String::with_capacity(label.len());
    let mut cursor = 0;
    for (index, title) in lower.match_indices("notepad") {
        if index < cursor {
            continue;
        }
        let title_end = index + title.len();
        let suffix = &lower[title_end..];
        let range = if let Some(rest) = brand_part(suffix).and_then(brand_part) {
            index..lower.len() - rest.len()
        } else if let Some(prefix) = reverse_plus(&lower[..index]).and_then(reverse_plus) {
            // Some right-to-left assets spell the brand with plus signs first.
            prefix.len()..title_end
        } else {
            continue;
        };
        if range.start >= cursor {
            clean.push_str(&label[cursor..range.start]);
            clean.push_str("NoteX");
            cursor = range.end;
        }
    }
    clean.push_str(&label[cursor..]);
    Some(clean)
}

fn brand_part(tail: &str) -> Option<&str> {
    let tail =
        tail.trim_start_matches(|character: char| character.is_whitespace() || character == '-');
    tail.strip_prefix('+')
        .or_else(|| tail.strip_prefix('＋'))
        .or_else(|| tail.strip_prefix("plus"))
}

fn reverse_plus(prefix: &str) -> Option<&str> {
    let prefix = prefix.trim_end_matches(char::is_whitespace);
    prefix
        .strip_suffix('+')
        .or_else(|| prefix.strip_suffix('＋'))
}
