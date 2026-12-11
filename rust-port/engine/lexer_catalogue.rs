use std::{collections::BTreeSet, fmt::Write, fs, path::Path};

pub fn generate(repository: &Path, manifest: &Path, output: &Path) {
    let original = repository.join("lexilla/src/Lexilla.cxx");
    println!("cargo:rerun-if-changed={}", original.display());
    let text = fs::read_to_string(&original).expect("read original catalogue inventory");
    let symbols: Vec<_> = text
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            line.strip_prefix('&')
                .and_then(|line| line.strip_suffix(','))
                .filter(|symbol| {
                    symbol.starts_with("lm") && symbol.chars().all(|ch| ch.is_ascii_alphanumeric())
                })
        })
        .collect();
    assert_eq!(
        symbols.len(),
        142,
        "review changed original catalogue inventory"
    );
    assert_eq!(
        symbols.iter().collect::<BTreeSet<_>>().len(),
        symbols.len(),
        "duplicate catalogue module"
    );
    let list = manifest.join("engine/rust_lexer_modules.txt");
    println!("cargo:rerun-if-changed={}", list.display());
    let rust_modules: Vec<(String, String)> = fs::read_to_string(&list)
        .expect("read Rust lexer module list")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let mut fields = line.split_whitespace();
            let symbol = fields.next().unwrap().to_owned();
            let path = fields.next().unwrap_or_else(|| panic!("module path for {symbol}"));
            assert!(fields.next().is_none(), "one module per line: {line}");
            (symbol, path.to_owned())
        })
        .collect();
    let mut registry = String::from("pub static MODULES: &[(&str, &LexerModule)] = &[\n");
    for (symbol, path) in &rust_modules {
        assert!(symbols.contains(&symbol.as_str()), "unknown Rust lexer module {symbol}");
        writeln!(registry, "    ({symbol:?}, &crate::{path}),").unwrap();
    }
    registry.push_str("];\n");
    fs::write(output.join("notex_rust_lexer_registry.rs"), registry).expect("write Rust lexer registry");
    let mut order = String::from("/// Lexilla's catalogue order.\npub const CATALOGUE_ORDER: [&str; 142] = [\n");
    for symbol in &symbols {
        writeln!(order, "    {symbol:?},").unwrap();
    }
    order.push_str("];\n");
    fs::write(output.join("notex_lexer_catalogue_order.rs"), order).expect("write catalogue order");
    // The product compiles no lexer: every catalogue module must be in Rust.
    let missing: Vec<_> = symbols
        .iter()
        .filter(|symbol| !rust_modules.iter().any(|(rust, _)| rust == *symbol))
        .collect();
    assert!(missing.is_empty(), "catalogue modules without a Rust lexer: {missing:?}");
    assert_eq!(
        rust_modules.iter().map(|(symbol, _)| symbol).collect::<BTreeSet<_>>().len(),
        rust_modules.len(),
        "duplicate Rust lexer module"
    );
}
