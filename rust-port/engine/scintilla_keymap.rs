use std::collections::HashMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::{env, fs};

pub fn generate(repository: &Path) {
    let read = |relative: &str| {
        let path = repository.join(relative);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
    };
    let parameters = read("PowerEditor/src/Parameters.cpp");
    let scintilla = read("scintilla/include/Scintilla.h");
    let menu = read("PowerEditor/src/menuCmdID.h");
    let scintilla = definitions(&scintilla);
    let menu = definitions(&menu);
    let table = parameters
        .split_once("ScintillaKeyDefinition scintKeyDefs[]")
        .and_then(|(_, text)| text.split_once("\n};"))
        .expect("vendored Scintilla key definitions")
        .0;

    let mut generated = String::from("const DEFAULTS: &[Definition] = &[\n");
    let mut previous = None;
    for row in table
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("{L\""))
    {
        let row = row.split_once('}').expect("Scintilla key definition row").0;
        let fields: Vec<_> = row.split(',').map(str::trim).collect();
        let [_, command, ctrl, alt, shift, key, menu_id] = fields.as_slice() else {
            panic!("invalid Scintilla key definition: {row}");
        };
        let command = scintilla[command]
            .parse::<u32>()
            .expect("Scintilla command ID");
        if previous != Some(command) {
            if previous.is_some() {
                generated.push_str("] },\n");
            }
            let menu_id = number(menu_id, &menu);
            write!(
                generated,
                "Definition {{ command: {command}, menu: {menu_id}, chords: &["
            )
            .unwrap();
            previous = Some(command);
        }
        let key = virtual_key(key);
        if key != 0 {
            let modifier = |value: &str| u8::from(value.parse::<bool>().expect("key modifier"));
            let modifiers = modifier(shift) | modifier(ctrl) << 1 | modifier(alt) << 2;
            write!(generated, "key_definition({key}, {modifiers}), ").unwrap();
        }
    }
    assert!(previous.is_some(), "empty vendored Scintilla key map");
    generated.push_str("] },\n];\n");
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    fs::write(output.join("scintilla_keymap.rs"), generated)
        .expect("write vendored Scintilla key map");
}

fn definitions(header: &str) -> HashMap<&str, &str> {
    header
        .lines()
        .filter_map(|line| {
            let line = line.trim().strip_prefix("#define")?.trim_start();
            let (name, value) = line.split_once(char::is_whitespace)?;
            let value = value.split("//").next()?.trim();
            Some((name, value))
        })
        .collect()
}

fn number(value: &str, definitions: &HashMap<&str, &str>) -> u16 {
    if let Ok(value) = value.parse() {
        return value;
    }
    if let Some(expression) = value
        .strip_prefix('(')
        .and_then(|value| value.strip_suffix(')'))
    {
        let (left, right) = expression.split_once('+').expect("menu command offset");
        return number(left.trim(), definitions) + number(right.trim(), definitions);
    }
    number(definitions[value], definitions)
}

fn virtual_key(name: &str) -> u16 {
    if let Some([key]) = name.strip_prefix("VK_").map(str::as_bytes)
        && key.is_ascii_alphanumeric()
    {
        return u16::from(*key);
    }
    match name {
        "0" => 0,
        "VK_BACK" => 0x08,
        "VK_TAB" => 0x09,
        "VK_RETURN" => 0x0d,
        "VK_ESCAPE" => 0x1b,
        "VK_PRIOR" => 0x21,
        "VK_NEXT" => 0x22,
        "VK_END" => 0x23,
        "VK_HOME" => 0x24,
        "VK_LEFT" => 0x25,
        "VK_UP" => 0x26,
        "VK_RIGHT" => 0x27,
        "VK_DOWN" => 0x28,
        "VK_INSERT" => 0x2d,
        "VK_DELETE" => 0x2e,
        "VK_ADD" => 0x6b,
        "VK_SUBTRACT" => 0x6d,
        "VK_DIVIDE" => 0x6f,
        "VK_OEM_2" => 0xbf,
        "VK_OEM_4" => 0xdb,
        "VK_OEM_5" => 0xdc,
        "VK_OEM_6" => 0xdd,
        _ => panic!("unsupported vendored Scintilla key: {name}"),
    }
}
