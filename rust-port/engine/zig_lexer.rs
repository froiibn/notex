//! Native Zig property and keyword metadata around the Rust implementation.
use std::{
    fs,
    path::{Path, PathBuf},
};
pub fn generate(original: &Path, output: &Path) -> PathBuf {
    println!("cargo:rerun-if-changed={}", original.display());
    let original = fs::read_to_string(original)
        .expect("read Zig metadata")
        .replace("\r\n", "\n");
    let includes = &original[..original.find("namespace {").expect("Zig namespace")];
    let start = original.find("struct OptionsZig").expect("Zig options");
    let end = original
        .find("void LexerZig::Lex(")
        .expect("Zig lexical implementation");
    let metadata = &original[start..end];
    let generated = output.join("notex_zig_lexer.cxx");
    fs::write(&generated, format!("{includes}\nnamespace {{\n{metadata}\n{WRAPPER}\n}}\nextern const LexerModule lmZig(SCLEX_ZIG, LexerZig::LexerFactoryZig, \"zig\", zigWordListDesc);\n")).expect("write Zig Rust adapter");
    generated
}
const WRAPPER: &str = r#"
extern "C" void notex_zig_lex(void *, const void *, size_t, size_t, int);
extern "C" void notex_zig_fold(void *, size_t, size_t, bool);
void LexerZig::Lex(Sci_PositionU start, Sci_Position length, int init, IDocument *document) {
    Accessor accessor(document, nullptr);
    const auto size = static_cast<Sci_PositionU>(accessor.Length());
    if (length < 0 || start > size || static_cast<Sci_PositionU>(length) > size - start) return;
    WordList *words[] = {&keywordsPrimary, &keywordsSecondary, &keywordsTertiary, &keywordsTypes};
    notex_zig_lex(&accessor, words, start, static_cast<size_t>(length), init);
}
void LexerZig::Fold(Sci_PositionU start, Sci_Position length, int, IDocument *document) {
    Accessor accessor(document, nullptr);
    const auto size = static_cast<Sci_PositionU>(accessor.Length());
    if (length >= 0 && start <= size && static_cast<Sci_PositionU>(length) <= size - start)
        notex_zig_fold(&accessor, start, static_cast<size_t>(length), options.fold);
}
"#;
