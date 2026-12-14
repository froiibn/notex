use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::{CStr, CString, c_char},
    fs,
    io::Write,
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use serde::Deserialize;

include!(concat!(env!("OUT_DIR"), "/notex_ported_lexer_names.rs"));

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

unsafe extern "C" {
    fn notex_compare_named_lexer(
        name: *const c_char,
        text: *const u8,
        length: usize,
        mode: i32,
        keywords: *const *const c_char,
        keyword_count: usize,
        property_names: *const *const c_char,
        property_values: *const *const c_char,
        property_count: usize,
        error: *mut c_char,
        capacity: usize,
    ) -> bool;
    fn notex_lexer_comparison_stage(text: *mut c_char, capacity: usize);
}

/// The comparison that runs and since when.
type Running = Arc<Mutex<(Instant, String)>>;

/// Ends the run when one comparison does not return, and says which. A lexer that stops
/// making progress would otherwise hold a build until its time limit without a word. All
/// comparisons together take less than a minute.
fn watch(running: &Running) {
    const LIMIT: Duration = Duration::from_secs(180);
    let running = Arc::downgrade(running);
    std::thread::spawn(move || {
        while let Some(running) = running.upgrade() {
            let (since, name) = running.lock().unwrap().clone();
            if since.elapsed() > LIMIT {
                let mut stage = [0 as c_char; 256];
                unsafe { notex_lexer_comparison_stage(stage.as_mut_ptr(), stage.len()) };
                let stage = unsafe { CStr::from_ptr(stage.as_ptr()) }.to_string_lossy();
                // Not with `eprintln!`, whose output a test only shows when it ends
                let _ = writeln!(std::io::stderr(), "\nno end after {LIMIT:?}: {name}\n{stage}");
                std::process::exit(101);
            }
            drop(running);
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

fn compare(
    case: &Case,
    text: &[u8],
    mode: i32,
    properties: &BTreeMap<String, String>,
) -> Result<(), String> {
    let name = CString::new(case.name.as_str()).unwrap();
    let keywords: Vec<_> = case
        .keywords
        .iter()
        .map(|value| CString::new(value.as_str()).unwrap())
        .collect();
    let keyword_pointers: Vec<_> = keywords.iter().map(|value| value.as_ptr()).collect();
    let properties: Vec<_> = properties
        .iter()
        .map(|(key, value)| {
            (
                CString::new(key.as_str()).unwrap(),
                CString::new(value.as_str()).unwrap(),
            )
        })
        .collect();
    let keys: Vec<_> = properties.iter().map(|(key, _)| key.as_ptr()).collect();
    let values: Vec<_> = properties.iter().map(|(_, value)| value.as_ptr()).collect();
    let mut error = [0 as c_char; 512];
    let equal = unsafe {
        notex_compare_named_lexer(
            name.as_ptr(),
            text.as_ptr(),
            text.len(),
            mode,
            keyword_pointers.as_ptr(),
            keyword_pointers.len(),
            keys.as_ptr(),
            values.as_ptr(),
            properties.len(),
            error.as_mut_ptr(),
            error.len(),
        )
    };
    if equal {
        Ok(())
    } else {
        Err(unsafe { CStr::from_ptr(error.as_ptr()) }
            .to_string_lossy()
            .into_owned())
    }
}

fn examples(repository: &Path, name: &str) -> Vec<(String, Vec<u8>)> {
    let directory = repository
        .join("lexilla/test/examples")
        .join(name.to_ascii_lowercase());
    let mut samples = Vec::new();
    if let Ok(entries) = fs::read_dir(directory) {
        for entry in entries {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy();
            if path.is_file()
                && !name.ends_with(".styled")
                && !name.ends_with(".folded")
                && !name.ends_with(".properties")
                && !name.ends_with(".txt~")
            {
                samples.push((name.into_owned(), fs::read(path).unwrap()));
            }
        }
    }
    samples.sort_by(|a, b| a.0.cmp(&b.0));
    samples
}

#[test]
fn ported_lexers_match_original() {
    let _catalogue = crate::CATALOGUE
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repository = Path::new(env!("NOTEX_UPSTREAM_DIR"));
    let filter = std::env::var("NOTEX_LEXER_FILTER").unwrap_or_default();
    let enabled: BTreeSet<_> = MIGRATED_LEXER_NAMES
        .iter()
        .copied()
        .filter(|name| filter.is_empty() || filter.split(',').any(|item| item == *name))
        .collect();
    assert!(
        !enabled.is_empty(),
        "No registered Rust lexers match the requested filter"
    );
    let mut files: Vec<_> = fs::read_dir(manifest.join("tests/lexer_fixtures"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect();
    files.sort();
    let mut covered = BTreeSet::new();
    let mut failures = Vec::new();
    let mut comparisons = 0;
    let mut boundary_checks = 0;
    let running = Running::new(Mutex::new((Instant::now(), String::new())));
    watch(&running);
    for path in files {
        let suite: Suite = serde_json::from_slice(&fs::read(&path).unwrap())
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        for case in suite.cases {
            if !enabled.contains(case.name.as_str()) {
                continue;
            }
            covered.insert(case.name.clone());
            let mut samples: Vec<_> = case
                .texts
                .iter()
                .enumerate()
                .map(|(index, text)| (format!("fixture {index}"), text.as_bytes().to_vec()))
                .collect();
            samples.extend(examples(repository, &case.name));
            samples.extend([
                (
                    "malformed UTF-8".into(),
                    b"x=\"\xff\xc0\x80\"\n#\xed\xa0\x80\n".to_vec(),
                ),
                (
                    "embedded NUL".into(),
                    b"x\0y = \"a\0b\";\n/* \0 */\n".to_vec(),
                ),
                ("UTF-8 BOM".into(), b"\xef\xbb\xbftext\r\n".to_vec()),
            ]);
            let original = samples.clone();
            for (label, bytes) in original {
                let lf = bytes.windows(2).any(|pair| pair == b"\r\n");
                if !lf && bytes.contains(&b'\n') {
                    let crlf = bytes
                        .iter()
                        .flat_map(|&byte| {
                            if byte == b'\n' {
                                vec![b'\r', b'\n']
                            } else {
                                vec![byte]
                            }
                        })
                        .collect();
                    samples.push((format!("{label} CRLF"), crlf));
                    samples.push((
                        format!("{label} CR"),
                        bytes
                            .iter()
                            .map(|&byte| if byte == b'\n' { b'\r' } else { byte })
                            .collect(),
                    ));
                }
            }
            let variants = if case.property_variants.is_empty() {
                vec![BTreeMap::new()]
            } else {
                case.property_variants.clone()
            };
            let before = comparisons;
            let mut failed = 0;
            'variants: for variant in variants {
                let mut properties = case.properties.clone();
                properties.extend(variant);
                properties
                    .entry("fold".into())
                    .or_insert_with(|| "1".into());
                for fold in ["1", "0"] {
                    properties.insert("fold".into(), fold.into());
                    for (sample, bytes) in &samples {
                        for mode in 0..4 {
                            // Native Magik and ASM comment scanners can stop making
                            // progress at a requested byte boundary before line end.
                            // Mode 4 checks Rust request progress for those ranges.
                            let mode = if matches!(case.name.as_str(), "magiksf" | "asm" | "as")
                                && mode == 2
                            {
                                4
                            } else {
                                mode
                            };
                            if std::env::var_os("NOTEX_LEXER_TRACE").is_some() {
                                eprintln!("{} {sample} mode {mode} {properties:?}", case.name);
                            }
                            *running.lock().unwrap() = (
                                Instant::now(),
                                format!("{} {sample} mode {mode} {properties:?}", case.name),
                            );
                            comparisons += 1;
                            if mode == 4 {
                                boundary_checks += 1;
                            }
                            if let Err(error) = compare(&case, bytes, mode, &properties) {
                                failures.push(format!(
                                    "{} {} {sample}, mode {mode}, {properties:?}: {error}",
                                    path.file_name().unwrap().to_string_lossy(),
                                    case.name
                                ));
                                failed += 1;
                                if failed >= 3 {
                                    break 'variants;
                                }
                            }
                        }
                    }
                }
            }
            println!(
                "{}: {} comparisons, {} failures",
                case.name,
                comparisons - before,
                failed
            );
        }
    }
    let missing: Vec<_> = enabled
        .iter()
        .filter(|name| !covered.contains(**name))
        .collect();
    assert!(
        missing.is_empty(),
        "Missing differential fixtures for {missing:?}"
    );
    assert!(
        failures.is_empty(),
        "{}\n{} failures across {comparisons} checks",
        failures.join("\n"),
        failures.len()
    );
    println!(
        "Verified {} Rust lexer IDs in {} original comparisons and {boundary_checks} Rust boundary checks",
        covered.len(), comparisons - boundary_checks
    );
}
