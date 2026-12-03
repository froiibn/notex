//! Native Nix property and keyword metadata around the Rust implementation.
use std::{
    fs,
    path::{Path, PathBuf},
};
pub fn generate(original: &Path, output: &Path) -> PathBuf {
    println!("cargo:rerun-if-changed={}", original.display());
    let original = fs::read_to_string(original)
        .expect("read Nix metadata")
        .replace("\r\n", "\n");
    let includes = &original[..original.find("namespace {").expect("Nix namespace")];
    let start = original.find("struct OptionsNix").expect("Nix options");
    let end = original
        .find("void LexerNix::BacktrackToStart(")
        .expect("Nix lexical implementation");
    let metadata = &original[start..end];
    let generated = output.join("notex_nix_lexer.cxx");
    fs::write(&generated, format!("{includes}\nnamespace {{\n{metadata}\n{WRAPPER}\n}}\nextern const LexerModule lmNix(SCLEX_NIX, LexerNix::LexerFactoryNix, \"nix\", nixWordListDesc);\n")).expect("write Nix Rust adapter");
    generated
}
const WRAPPER: &str = r#"
extern "C" void notex_nix_lex(void *, const void *, size_t, size_t, int);
extern "C" void notex_nix_fold(void *, size_t, size_t, int, bool);
void LexerNix::Lex(Sci_PositionU start, Sci_Position length, int init, IDocument *document) {
    Accessor accessor(document, nullptr);
    const auto size = static_cast<Sci_PositionU>(accessor.Length());
    if (length < 0 || start > size || static_cast<Sci_PositionU>(length) > size - start) return;
    WordList *words[] = {&keywordsPrimary, &keywordsSecondary, &keywordsTertiary, &keywordsTypes};
    notex_nix_lex(&accessor, words, start, static_cast<size_t>(length), init);
}
void LexerNix::Fold(Sci_PositionU start, Sci_Position length, int init, IDocument *document) {
    Accessor accessor(document, nullptr);
    const auto size = static_cast<Sci_PositionU>(accessor.Length());
    if (length >= 0 && start <= size && static_cast<Sci_PositionU>(length) <= size - start)
        notex_nix_fold(&accessor, start, static_cast<size_t>(length), init, options.fold);
}
"#;
