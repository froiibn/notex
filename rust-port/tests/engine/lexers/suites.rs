//! The lexers that were ported together: the texts, keywords and properties of
//! `tests/lexer_fixtures/*.json` and upstream's examples, with every line end.

use super::*;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Deserialize)]
struct Suite {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    #[serde(default)]
    keywords: Vec<String>,
    #[serde(default)]
    properties: BTreeMap<String, String>,
    #[serde(default)]
    property_variants: Vec<BTreeMap<String, String>>,
    texts: Vec<String>,
}

fn examples(name: &str) -> Vec<(String, Vec<u8>)> {
    let directory = Path::new(env!("NOTEX_UPSTREAM_DIR")).join("lexilla/test/examples").join(name.to_ascii_lowercase());
    let mut samples = Vec::new();
    for entry in std::fs::read_dir(directory).into_iter().flatten() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_file() && ![".styled", ".folded", ".properties", ".txt~"].iter().any(|ending| name.ends_with(ending)) {
            samples.push((name, with_crlf(&std::fs::read(path).unwrap())));
        }
    }
    samples.sort();
    samples
}

/// The texts of a case, each with LF, CRLF and CR where it has only LF.
fn samples(case: &Case) -> Vec<(String, Vec<u8>)> {
    let mut samples: Vec<_> =
        case.texts.iter().enumerate().map(|(index, text)| (format!("fixture {index}"), text.as_bytes().to_vec())).collect();
    samples.extend(examples(&case.name));
    samples.push(("malformed UTF-8".into(), b"x=\"\xff\xc0\x80\"\n#\xed\xa0\x80\n".to_vec()));
    samples.push(("embedded NUL".into(), b"x\0y = \"a\0b\";\n/* \0 */\n".to_vec()));
    samples.push(("UTF-8 BOM".into(), b"\xef\xbb\xbftext\r\n".to_vec()));
    for (label, bytes) in samples.clone() {
        if bytes.contains(&b'\n') && !bytes.windows(2).any(|pair| pair == b"\r\n") {
            let with = |ending: &[u8]| bytes.split(|&byte| byte == b'\n').collect::<Vec<_>>().join(ending);
            samples.push((format!("{label} CRLF"), with(b"\r\n")));
            samples.push((format!("{label} CR"), with(b"\r")));
        }
    }
    samples
}

const SPLITS: [usize; 8] = [1, 2, 7, 64, 255, 4095, 4096, 4097];

/// A part of a text must leave what is after it alone. The original scanners of comments in
/// Magik and assembler did not return when a part ended within one, so there is no answer
/// to compare with.
fn leaves_the_rest_alone(symbol: &str, case: &Case, properties: &BTreeMap<String, String>, bytes: &[u8]) {
    let lexer = Handle::new(symbol);
    configure(&lexer, case, properties, &mut Digest::default());
    for split in SPLITS.into_iter().filter(|&split| split < bytes.len()) {
        let mut text = Text::new(bytes, true);
        lexer.style(&mut text, 0, split);
        assert!(text.styles[split..].iter().all(|&style| style == 0), "{} styled beyond {split}", case.name);
        lexer.style(&mut text, split, bytes.len());
    }
}

fn configure(lexer: &Handle, case: &Case, properties: &BTreeMap<String, String>, log: &mut Digest) {
    for (slot, words) in case.keywords.iter().enumerate() {
        log.add(lexer.words(slot as i32, words));
    }
    for (name, value) in properties {
        log.add(lexer.property(name, value));
        lexer.describe_property(name, log);
    }
}

#[test]
fn lexer_suites_as_recorded() {
    let mut files: Vec<_> = std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/lexer_fixtures"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "json"))
        .collect();
    files.sort();
    let mut recorded = Recorded::in_groups("lexer_suites", 24);
    let mut covered = BTreeSet::new();
    for path in files {
        let suite: Suite = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        for case in suite.cases {
            let symbol = registry::symbol(&case.name).unwrap_or_else(|| panic!("no lexer is called {}", case.name));
            covered.insert(symbol);
            let samples = samples(&case);
            let none = [BTreeMap::new()];
            for (index, variant) in if case.property_variants.is_empty() { &none[..] } else { &case.property_variants }.iter().enumerate() {
                for fold in ["1", "0"] {
                    let mut properties = case.properties.clone();
                    properties.extend(variant.clone());
                    properties.insert("fold".into(), fold.into());
                    for (label, bytes) in &samples {
                        for mode in [Mode::Whole, Mode::Lines, Mode::Partial, Mode::Edited] {
                            if matches!(mode, Mode::Partial) && matches!(case.name.as_str(), "magiksf" | "asm" | "as") {
                                leaves_the_rest_alone(symbol, &case, &properties, bytes);
                                continue;
                            }
                            let lexer = Handle::new(symbol);
                            let mut log = Digest::default();
                            lexer.describe(&mut log);
                            configure(&lexer, &case, &properties, &mut log);
                            let mut text = Text::new(bytes, true);
                            run(&lexer, &mut text, mode, &SPLITS, editable(bytes), &|_| false, &mut log);
                            recorded.check(&format!("{:05} {} {index} fold={fold} {label} {mode:?}", recorded.scripts(), case.name), &log);
                        }
                    }
                }
            }
        }
    }
    assert!(covered.len() >= 66, "only {} lexers have texts", covered.len());
    recorded.finish();
}
