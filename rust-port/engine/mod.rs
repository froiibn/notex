use std::{
    collections::BTreeMap,
    env,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

use quick_xml::{
    Reader, XmlVersion,
    escape::unescape,
    events::{BytesStart, Event},
};

#[path = "../src/editor/keyword_classes.rs"]
mod keyword_classes;
mod lexer_catalogue;
mod encoding_model_sources;
mod localization;
mod ported_lexers;
mod scintilla_keymap;
mod unicode_search_table;
mod word_boundary_table;

use keyword_classes::{HYPERTEXT_KEYWORDS, keyword_index};

fn port_dir() -> PathBuf {
    PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("Cargo manifest directory"))
}

fn upstream_dir() -> PathBuf {
    static ROOT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    ROOT.get_or_init(|| crate::upstream::root(&port_dir())).clone()
}

pub fn build() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest = env::var_os("CARGO_MANIFEST_DIR").expect("Cargo manifest directory");
    let upstream = upstream_dir();
    let repository = upstream.as_path();
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    generate_rust_data(repository, Path::new(&manifest), &output);
}

/// What the Rust sources of the product include from `OUT_DIR`, and the checks that their
/// data still is that of the original.
fn generate_rust_data(repository: &Path, manifest: &Path, output: &Path) {
    generate_profiles(&repository.join("PowerEditor/src"));
    generate_themes(&repository.join("PowerEditor/installer/themes"));
    localization::generate(&repository.join("PowerEditor/installer/nativeLang"));
    scintilla_keymap::generate(repository);
    let categories = repository.join("scintilla/src/CharacterCategoryMap.cxx");
    unicode_search_table::generate(&repository.join("scintilla/src/CaseConvert.cxx"));
    word_boundary_table::generate(&categories);
    ported_lexers::generate(repository, manifest, output);
    // The Rust lexers use Scintilla's category table for Lexilla's categories.
    word_boundary_table::verify_lexilla_equivalence(&categories, &repository.join("lexilla/lexlib/CharacterCategory.cxx"));
    lexer_catalogue::generate(repository, manifest, output);
    encoding_model_sources::verify(repository, manifest);
}

fn generate_themes(directory: &Path) {
    println!("cargo:rerun-if-changed={}", directory.display());
    let mut themes = fs::read_dir(directory)
        .expect("read bundled themes")
        .map(|entry| entry.expect("read bundled theme entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "xml"))
        .collect::<Vec<_>>();
    themes.sort_by_key(|path| path.file_name().unwrap().to_ascii_lowercase());

    let mut source = String::from("static BUNDLED_THEMES: &[(&str, &str)] = &[\n");
    for theme in themes {
        let label = theme
            .file_stem()
            .and_then(|name| name.to_str())
            .expect("theme filename");
        writeln!(
            source,
            "({label:?}, include_str!({:?})),",
            theme.to_str().expect("theme path")
        )
        .unwrap();
    }
    source.push_str("];\n");
    let out_dir = env::var_os("OUT_DIR").expect("Cargo output directory");
    fs::write(Path::new(&out_dir).join("bundled_themes.rs"), source)
        .expect("write bundled theme index");
}

#[derive(Default)]
struct Language {
    extensions: String,
    keywords: BTreeMap<String, String>,
}

struct WordStyle {
    id: u8,
    foreground: Option<u32>,
    background: Option<u32>,
    font_flags: u8,
}

fn read_model(directory: &Path, filename: &str) -> String {
    let path = directory.join(filename);
    println!("cargo:rerun-if-changed={}", path.display());
    fs::read_to_string(path).unwrap_or_else(|error| panic!("read {filename}: {error}"))
}

fn attribute(node: &BytesStart<'_>, name: &str) -> Option<String> {
    node.try_get_attribute(name)
        .expect("valid model XML attributes")
        .map(|attr| {
            attr.normalized_value(XmlVersion::Explicit1_0)
                .expect("valid model XML attribute value")
                .into_owned()
        })
}

fn languages(xml: &str) -> BTreeMap<String, Language> {
    let mut reader = Reader::from_str(xml);
    let mut languages = BTreeMap::<String, Language>::new();
    let mut active = String::new();
    loop {
        match reader.read_event().expect("valid langs.model.xml") {
            Event::Start(node) | Event::Empty(node) if node.name().as_ref() == "Language" => {
                active = attribute(&node, "name").expect("language name");
                languages.insert(
                    active.clone(),
                    Language {
                        extensions: attribute(&node, "ext").unwrap_or_default(),
                        ..Language::default()
                    },
                );
            }
            Event::Start(node) if node.name().as_ref() == "Keywords" => {
                let name = attribute(&node, "name").expect("keyword list name");
                let text = reader.read_text(node.name()).expect("keyword text");
                let text = text.xml_content(XmlVersion::Explicit1_0);
                let text = unescape(&text).expect("valid keyword text");
                if !text.trim().is_empty() {
                    languages
                        .get_mut(&active)
                        .expect("language for keyword list")
                        .keywords
                        .insert(name, text.into_owned());
                }
            }
            Event::Eof => return languages,
            _ => {}
        }
    }
}

fn styles(xml: &str) -> BTreeMap<String, Vec<WordStyle>> {
    let mut reader = Reader::from_str(xml);
    let mut styles = BTreeMap::<String, Vec<WordStyle>>::new();
    let mut active = String::new();
    loop {
        match reader.read_event().expect("valid stylers.model.xml") {
            Event::Start(node) if node.name().as_ref() == "LexerType" => {
                active = attribute(&node, "name").expect("style language name");
                styles.insert(active.clone(), Vec::new());
            }
            Event::Start(node) | Event::Empty(node) if node.name().as_ref() == "WordsStyle" => {
                let Some(language_styles) = styles.get_mut(&active) else {
                    continue;
                };
                let id = attribute(&node, "styleID")
                    .expect("style ID")
                    .parse()
                    .expect("numeric style ID");
                let font_flags = attribute(&node, "fontStyle")
                    .and_then(|flags| flags.parse().ok())
                    .unwrap_or(0);
                let color_flags = attribute(&node, "colorStyle")
                    .and_then(|flags| flags.parse::<u8>().ok())
                    .unwrap_or(3);
                let color = |name, flag| {
                    (color_flags & flag != 0)
                        .then(|| {
                            attribute(&node, name).map(|rgb| {
                                let rgb = u32::from_str_radix(&rgb, 16).expect("hex style color");
                                ((rgb & 0xff) << 16) | (rgb & 0xff00) | (rgb >> 16)
                            })
                        })
                        .flatten()
                };
                language_styles.push(WordStyle {
                    id,
                    foreground: color("fgColor", 1),
                    background: color("bgColor", 2),
                    font_flags,
                });
            }
            Event::End(node) if node.name().as_ref() == "LexerType" => active.clear(),
            Event::Eof => return styles,
            _ => {}
        }
    }
}

#[derive(Clone, Copy)]
struct LexerName<'a> {
    short: &'a str,
    long: &'a str,
    lexer: &'a str,
    symbol: &'a str,
}

fn lexer_names(source: &str) -> BTreeMap<&str, LexerName<'_>> {
    let (_, table) = source
        .split_once("ScintillaEditView::_langNameInfoArray[L_EXTERNAL + 1] = {")
        .expect("original lexer name table");
    let (table, _) = table.split_once("\n};").expect("end of lexer name table");
    table
        .lines()
        .filter_map(|line| {
            let entry = line.trim().strip_prefix("{L\"")?;
            let (language, rest) = entry.split_once('"')?;
            let (_, rest) = rest.split_once("L\"")?;
            let (short, rest) = rest.split_once('"')?;
            let (_, rest) = rest.split_once("L\"")?;
            let (long, rest) = rest.split_once('"')?;
            let (rest, _) = rest.split_once("\"}")?;
            let (prefix, lexer) = rest.rsplit_once('"')?;
            let (_, symbol) = prefix.trim().trim_end_matches(',').rsplit_once(',')?;
            Some((
                language,
                LexerName {
                    short,
                    long,
                    lexer,
                    symbol: symbol.trim(),
                },
            ))
        })
        .collect()
}

fn legacy_language_ids(header: &str) -> BTreeMap<&str, usize> {
    let (_, declaration) = header.split_once("enum LangType {").expect("LangType enum");
    let (declaration, _) = declaration.split_once("};").expect("end of LangType enum");
    declaration
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .flat_map(|line| line.trim_end().trim_end_matches('\\').split(','))
        .map(str::trim)
        .filter(|symbol| !symbol.is_empty())
        .enumerate()
        .map(|(id, symbol)| (symbol, id))
        .collect()
}

fn generate_profiles(directory: &Path) {
    let language_xml = read_model(directory, "langs.model.xml");
    let languages = languages(&language_xml);
    let styles = styles(&read_model(directory, "stylers.model.xml"));
    let source = read_model(directory, "ScintillaComponent/ScintillaEditView.cpp");
    let lexer_names = lexer_names(&source);
    let header = read_model(directory, "MISC/PluginsManager/Notepad_plus_msgs.h");
    let legacy_ids = legacy_language_ids(&header);
    let menu_header = read_model(directory, "menuCmdID.h");
    let parameters = read_model(directory, "Parameters.cpp");
    let mut profiles = String::from("static LANGUAGES: &[Language] = &[\n");
    for (name, language) in &languages {
        if language.extensions.is_empty() || name == "normal" {
            continue;
        }
        let LexerName {
            short: label,
            lexer,
            symbol,
            ..
        } = lexer_names[name.as_str()];
        let legacy_id = legacy_ids[symbol];
        let (lexer, style_names): (_, &[&str]) = match name.as_str() {
            "asp" | "html" | "jsp" | "php" => ("hypertext", &["html", "javascript", "php", "asp"]),
            "json5" => (lexer, &["json"]),
            _ => (lexer, &[name]),
        };
        let mut keywords = BTreeMap::<usize, &str>::new();
        if lexer == "hypertext" {
            for &(slot, language, class) in HYPERTEXT_KEYWORDS {
                keywords.insert(slot, &languages[language].keywords[class]);
            }
        } else {
            let keyword_source = if name == "json5" {
                &languages["json"]
            } else {
                language
            };
            for (class, words) in &keyword_source.keywords {
                if let Some(slot) = keyword_index(lexer, class) {
                    keywords.insert(slot, words);
                }
            }
            if matches!(lexer, "cpp" | "objc") && name != "rc" {
                keywords
                    .entry(2)
                    .or_insert(&languages["cpp"].keywords["type2"]);
            }
        }

        writeln!(
            profiles,
            "Language {{ name: {name:?}, label: {label:?}, legacy_id: {legacy_id}, lexer: c{lexer:?}, extensions: {:?}, keywords: &[",
            language.extensions
        )
        .unwrap();
        for (slot, words) in keywords {
            writeln!(profiles, "({slot}, c{words:?}),").unwrap();
        }
        profiles.push_str("], styles: &[\n");
        for style_name in style_names {
            for style in styles.get(*style_name).into_iter().flatten() {
                writeln!(
                    profiles,
                    "Style {{ id: {}, foreground: {:?}, background: {:?}, font_flags: {} }},",
                    style.id, style.foreground, style.background, style.font_flags
                )
                .unwrap();
            }
        }
        profiles.push_str("] },\n");
    }
    profiles.push_str("];\n");
    profiles.push_str("static LANGUAGE_EXTENSION_ORDER: &[&str] = &[\n");
    let mut reader = Reader::from_str(&language_xml);
    loop {
        match reader.read_event().expect("valid langs.model.xml") {
            Event::Start(node) | Event::Empty(node) if node.name().as_ref() == "Language" => {
                let name = attribute(&node, "name").expect("language name");
                writeln!(profiles, "{name:?},").unwrap();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    profiles.push_str("];\n");
    profiles.push_str("static LEGACY_LANGUAGE_MENU: &[(u16, isize)] = &[\n");
    for (command, id) in legacy_language_menu(&menu_header, &parameters, &legacy_ids) {
        writeln!(profiles, "({command}, {id}),").unwrap();
    }
    profiles.push_str("];\n");
    profiles.push_str("static LEGACY_LANGUAGE_NAMES: &[(&str, &str)] = &[\n");
    let names_by_symbol: BTreeMap<_, _> = lexer_names
        .values()
        .map(|entry| (legacy_ids[entry.symbol], (entry.short, entry.long)))
        .collect();
    for id in 0..=legacy_ids["L_EXTERNAL"] {
        let (short, long) = names_by_symbol[&id];
        writeln!(profiles, "({short:?}, {long:?}),").unwrap();
    }
    profiles.push_str("];\n");
    for (name, symbol) in [
        ("LEGACY_PLAIN_TEXT", "L_TEXT"),
        ("LEGACY_USER_LANGUAGE", "L_USER"),
    ] {
        writeln!(profiles, "const {name}: isize = {};", legacy_ids[symbol]).unwrap();
    }
    profiles.push_str("static PHP_SUBSTYLE_KEYWORDS: &[(usize, &CStr)] = &[\n");
    for (class, words) in &languages["php"].keywords {
        if let Some(number) = class.strip_prefix("substyle") {
            let offset = number.parse::<usize>().expect("PHP substyle index") - 1;
            writeln!(profiles, "({offset}, c{words:?}),").unwrap();
        }
    }
    profiles.push_str("];\n");
    let out_dir = env::var_os("OUT_DIR").expect("Cargo output directory");
    fs::write(Path::new(&out_dir).join("language_profiles.rs"), profiles)
        .expect("write lexer profiles");
}

fn legacy_language_menu(
    menu_header: &str,
    parameters: &str,
    language_ids: &BTreeMap<&str, usize>,
) -> BTreeMap<u16, usize> {
    let commands: BTreeMap<_, _> = menu_header
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            if fields.next()? != "#define" {
                return None;
            }
            let symbol = fields.next()?.strip_prefix("IDM_LANG_")?;
            let expression = line.split_once("(IDM_LANG +")?.1;
            let offset = expression.split_once(')')?.0.trim().parse::<u16>().ok()?;
            Some((symbol, 46_000 + offset))
        })
        .collect();
    let mapping = parameters
        .split_once("NppParameters::langTypeToCommandID(")
        .expect("original language menu mapping")
        .1;
    let mapping = mapping
        .split_once("return id;")
        .expect("end of original language menu mapping")
        .0;
    let mut active = None;
    let mut output = BTreeMap::new();
    for line in mapping.lines().map(str::trim) {
        if let Some(case) = line.strip_prefix("case ") {
            active = case
                .split_once(':')
                .and_then(|(name, _)| language_ids.get(name.trim()));
        } else if let Some((command, _)) = line
            .strip_prefix("id = IDM_LANG_")
            .and_then(|entry| entry.split_once(';'))
            && let Some(id) = active.take()
            && let Some(&command) = commands.get(command)
        {
            output.insert(command, *id);
        }
    }
    assert!(output.len() >= 90 && output.get(&46_016) == language_ids.get("L_TEXT"));
    output
}
