use std::{env, fmt::Write, fs, path::Path};

// Generate the Unicode category and derived classes from Scintilla's data.
pub fn generate(source: &Path) {
    let header = source.with_extension("h");
    println!("cargo:rerun-if-changed={}", source.display());
    println!("cargo:rerun-if-changed={}", header.display());
    let source = fs::read_to_string(source).expect("read Scintilla character categories");
    let header = fs::read_to_string(header).expect("read Scintilla category enumeration");

    let (_, categories) = header
        .split_once("enum CharacterCategory {")
        .expect("Scintilla category enumeration");
    let (categories, _) = categories
        .split_once("};")
        .expect("end of category enumeration");
    let categories: Vec<_> = categories.split(',').map(str::trim).collect();
    let classes: Vec<_> = categories
        .iter()
        .map(|&category| match category {
            // Document::WordCharacterClass groups letters, marks, and numbers.
            "ccLu" | "ccLl" | "ccLt" | "ccLm" | "ccLo" | "ccMn" | "ccMc" | "ccMe" | "ccNd"
            | "ccNl" | "ccNo" => 2,
            "ccPc" | "ccPd" | "ccPs" | "ccPe" | "ccPi" | "ccPf" | "ccPo" | "ccSm" | "ccSc"
            | "ccSk" | "ccSo" => 3,
            "ccZl" | "ccZp" => 1,
            "ccZs" | "ccCc" | "ccCf" | "ccCs" | "ccCo" | "ccCn" => 0,
            category => panic!("unrecognized Scintilla character category {category}"),
        })
        .collect();
    assert!(source.contains("constexpr int shiftCategory = 5;"));
    assert!(source.contains("constexpr int maskCategory = 0x1F;"));
    let (_, ranges) = source
        .split_once("const int catRanges[] = {")
        .expect("Scintilla category ranges");
    let (ranges, _) = ranges.split_once("};").expect("end of category ranges");

    let mut core = String::from("// Generated from Scintilla CharacterCategoryMap.cxx.\n");
    core.push_str("pub(crate) const CATEGORY_RANGES: &[u32] = &[\n");
    let mut previous = None;
    for entry in ranges
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("//"))
    {
        let entry: u32 = entry
            .strip_suffix(',')
            .expect("category range entry")
            .parse()
            .expect("packed category range");
        let start = entry >> 5;
        assert!(((entry & 31) as usize) < classes.len());
        writeln!(core, "    {entry:#x},").unwrap();
        assert!(previous.map_or(start == 0, |previous| start > previous));
        previous = Some(start);
    }
    assert_eq!(
        previous,
        Some(0x11_0000),
        "category ranges must cover Unicode"
    );
    core.push_str("];\n");
    writeln!(core, "pub(crate) const WORD_CLASSES: &[u8] = &{classes:?};").unwrap();
    let unassigned = categories.iter().position(|&name| name == "ccCn").unwrap();
    writeln!(core, "const UNASSIGNED: u8 = {unassigned};").unwrap();
    let start = category_mask(
        &categories,
        &["ccLu", "ccLl", "ccLt", "ccLm", "ccLo", "ccNl"],
    );
    let cont = category_mask(&categories, &["ccMn", "ccMc", "ccNd", "ccPc"]) | start;
    writeln!(core, "const ID_START: u32 = {start:#x};").unwrap();
    writeln!(core, "const ID_CONTINUE: u32 = {cont:#x};").unwrap();
    let directory = env::var_os("OUT_DIR").expect("Cargo output directory");
    let directory = Path::new(&directory);
    fs::write(directory.join("character_categories.rs"), core)
        .expect("write Rust Unicode category ranges");
}

fn category_mask(categories: &[&str], included: &[&str]) -> u32 {
    categories
        .iter()
        .enumerate()
        .fold(0, |mask, (index, name)| {
            mask | (u32::from(included.contains(name)) << index)
        })
}

// Sharing a table is valid only while both vendored Unicode databases and
// identifier policies match exactly. A future upstream divergence must fail
// the build instead of silently changing the lexer catalogue's behavior.
pub fn verify_lexilla_equivalence(scintilla: &Path, lexilla: &Path) {
    let read = |path: &Path| {
        println!("cargo:rerun-if-changed={}", path.display());
        fs::read_to_string(path).expect("read shared Unicode model").replace("\r\n", "\n")
    };
    let first = read(scintilla);
    let second = read(lexilla);
    let span = |text: &str, start: &str, end: &str| -> String {
        text.split_once(start).expect("Unicode model start").1
            .split_once(end).expect("Unicode model end").0.to_owned()
    };
    assert_eq!(span(&first, "const int catRanges[] = {", "CharacterCategoryMap::CharacterCategoryMap"),
        span(&second, "const int catRanges[] = {", "CharacterCategoryMap::CharacterCategoryMap"),
        "Lexilla and Scintilla Unicode data or identifier policy diverged");
    assert_eq!(span(&read(&scintilla.with_extension("h")), "enum CharacterCategory {", "};"),
        span(&read(&lexilla.with_extension("h")), "enum CharacterCategory {", "};"),
        "Lexilla and Scintilla category enums diverged");
}
