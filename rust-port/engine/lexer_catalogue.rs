use std::{
    collections::BTreeSet,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

pub fn generate(repository: &Path, manifest: &Path, output: &Path) -> PathBuf {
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
    let rust_modules: Vec<String> = rust_modules.into_iter().map(|(symbol, _)| symbol).collect();
    let mut order = String::from("/// Lexilla's catalogue order.\npub const CATALOGUE_ORDER: [&str; 142] = [\n");
    for symbol in &symbols {
        writeln!(order, "    {symbol:?},").unwrap();
    }
    order.push_str("];\n");
    fs::write(output.join("notex_lexer_catalogue_order.rs"), order).expect("write catalogue order");
    let symbols: Vec<_> = symbols
        .into_iter()
        .filter(|symbol| !rust_modules.iter().any(|rust| rust == symbol))
        .collect();
    let mut source = String::from(
        r#"// Generated registration metadata only; Rust owns the runtime catalogue.
#include <cstddef>
#include <string>
#include <string_view>
#include "ILexer.h"
#include "LexerModule.h"
using namespace Lexilla;
struct NotexLexerEntry {
    int identifier;
    const char *name;
    const LexerModule *module;
    LexerFactoryFunction factory;
};
// Form a base-class member pointer from a permitted protected-access scope.
// Apply it to the real LexerModule without downcasting or assuming its layout.
class NotexModuleFactoryAccess : public LexerModule {
public:
    static auto FactoryMember() noexcept { return &NotexModuleFactoryAccess::fnFactory; }
};
static NotexLexerEntry Entry(const LexerModule *module) noexcept {
    return {module->GetLanguage(), module->languageName, module, module->*NotexModuleFactoryAccess::FactoryMember()};
}
"#,
    );
    for symbol in &symbols {
        writeln!(source, "extern const LexerModule {symbol};").unwrap();
    }
    source.push_str("extern \"C\" const NotexLexerEntry *notex_lexer_catalogue_builtins(size_t *count) {\n    static const NotexLexerEntry entries[] = {\n");
    for symbol in &symbols {
        writeln!(source, "        Entry(&{symbol}),").unwrap();
    }
    source.push_str(
        r#"    };
    *count = sizeof(entries) / sizeof(entries[0]);
    return entries;
}
extern "C" bool notex_lexer_catalogue_module_present(const void *) noexcept;
extern "C" Scintilla::ILexer5 *notex_lexer_catalogue_create(const LexerModule *module) noexcept {
    // Never unwind a C++ exception through a Rust FFI frame.
    try { if (notex_lexer_catalogue_module_present(module)) return module->Create(); } catch (...) {}
    return nullptr;
}
extern "C" void notex_lexer_catalogue_add(const NotexLexerEntry *entry);
void AddStaticLexerModule(const LexerModule *module) {
    if (notex_lexer_catalogue_module_present(module)) {
        const auto entry = Entry(module);
        notex_lexer_catalogue_add(&entry);
    }
}
"#,
    );
    let destination = output.join("notex_lexer_catalogue.cxx");
    fs::write(&destination, source).expect("write catalogue ABI metadata");
    destination
}
