use std::{collections::BTreeMap, env, fmt::Write, fs, path::Path};

// Scintilla's vendored CaseConvert table is the compatibility source. Generate
// Rust data at build time for the editor and file search.
pub fn generate(source: &Path) {
    println!("cargo:rerun-if-changed={}", source.display());
    let source = fs::read_to_string(source).expect("read Scintilla case conversions");
    let mut folds = BTreeMap::new();
    let mut uppers = BTreeMap::new();
    let mut lowers = BTreeMap::new();

    let ranges = numeric_table(&source, "symmetricCaseConversionRanges");
    let (ranges, remainder) = ranges.as_chunks::<4>();
    assert!(remainder.is_empty());
    for [lower, upper, length, pitch] in ranges {
        for index in 0..*length {
            let offset = index * pitch;
            let lower = lower + offset;
            let upper = upper + offset;
            insert(&mut folds, upper, scalar(lower).to_string());
            insert(&mut lowers, upper, scalar(lower).to_string());
            insert(&mut uppers, lower, scalar(upper).to_string());
        }
    }

    let singletons = numeric_table(&source, "symmetricCaseConversions");
    let (singletons, remainder) = singletons.as_chunks::<2>();
    assert!(remainder.is_empty());
    for &[lower, upper] in singletons {
        insert(&mut folds, upper, scalar(lower).to_string());
        insert(&mut lowers, upper, scalar(lower).to_string());
        insert(&mut uppers, lower, scalar(upper).to_string());
    }

    let (_, complex) = source
        .split_once("constexpr std::string_view complexCaseConversions =")
        .expect("Scintilla complex case conversions");
    let rows: Vec<_> = complex
        .lines()
        .map(str::trim)
        .take_while(|line| *line != ";")
        .filter_map(|line| line.strip_prefix('"'))
        .flat_map(|line| literal(line.strip_suffix('"').expect("case conversion string")))
        .collect();
    let fields: Vec<_> = rows
        .strip_suffix(b"|")
        .expect("Scintilla case conversion field delimiter")
        .split(|&byte| byte == b'|')
        .map(|field| std::str::from_utf8(field).expect("Scintilla case conversion UTF-8"))
        .collect();
    let (fields, remainder) = fields.as_chunks::<4>();
    assert!(remainder.is_empty());
    for [original, folded, upper, lower] in fields {
        let mut original = original.chars();
        let character = original.next().expect("Scintilla case conversion source");
        assert!(original.next().is_none());
        for (table, value) in [
            (&mut folds, folded),
            (&mut uppers, upper),
            (&mut lowers, lower),
        ] {
            if !value.is_empty() {
                insert(table, character as u32, (*value).into());
            }
        }
    }

    let directory = env::var_os("OUT_DIR").expect("Cargo output directory");
    let mut output = String::from("// Generated from Scintilla CaseConvert.cxx.\n");
    for (name, conversions) in [("FOLD", folds), ("UPPER", uppers), ("LOWER", lowers)] {
        writeln!(output, "pub(crate) const {name}: &[(u32, &CStr)] = &[").unwrap();
        for (original, converted) in conversions {
            writeln!(output, "    ({original:#x}, c{converted:?}),").unwrap();
        }
        output.push_str("];\n");
    }
    fs::write(Path::new(&directory).join("case_conversions.rs"), output)
        .expect("write Rust case conversion tables");
}

fn numeric_table(source: &str, name: &str) -> Vec<u32> {
    let (_, source) = source
        .split_once(&format!("constexpr int {name}[] = {{"))
        .expect("Scintilla symmetric case conversion table");
    let (table, _) = source
        .split_once("};")
        .expect("end of case conversion table");
    table
        .lines()
        .map(|line| line.split_once("//").map_or(line, |(values, _)| values))
        .flat_map(|line| line.split(','))
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.parse().expect("decimal case conversion value"))
        .collect()
}

fn literal(mut text: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    while let Some(&byte) = text.as_bytes().first() {
        if let Some(escape) = text.strip_prefix("\\x") {
            let end = escape
                .find(|character: char| !character.is_ascii_hexdigit())
                .unwrap_or(escape.len());
            bytes.push(u8::from_str_radix(&escape[..end], 16).expect("case conversion escape"));
            text = &escape[end..];
        } else {
            assert!(byte.is_ascii() && byte != b'\\');
            bytes.push(byte);
            text = &text[1..];
        }
    }
    bytes
}

fn scalar(value: u32) -> char {
    char::from_u32(value).expect("Scintilla case conversion scalar")
}

fn insert(table: &mut BTreeMap<u32, String>, source: u32, converted: String) {
    if let Some(previous) = table.insert(source, converted.clone()) {
        assert_eq!(
            previous, converted,
            "conflicting Scintilla case conversion for {source:#x}"
        );
    }
}
