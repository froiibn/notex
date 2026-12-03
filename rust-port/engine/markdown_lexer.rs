//! Immutable Markdown metadata and ILexer5 ABI around the Rust state machine.
use std::{
    fs,
    path::{Path, PathBuf},
};
pub fn generate(original: &Path, output: &Path) -> PathBuf {
    let source = fs::read_to_string(original)
        .expect("read Markdown lexer metadata")
        .replace("\r\n", "\n");
    let includes = &source[..source.find("namespace {").expect("Markdown namespace")];
    let metadata_start = source
        .find("struct OptionsMarkdown")
        .expect("Markdown options");
    let property_start = source
        .find("Sci_Position SCI_METHOD LexerMarkdown::PropertySet(")
        .expect("Markdown property implementation");
    let lex_start = source
        .find("void SCI_METHOD LexerMarkdown::Lex(")
        .expect("Markdown lexer body");
    let metadata = source[metadata_start..property_start]
        .replace(
            "FrontMatter frontMatter = FrontMatter::None;",
            "void *rustState = notex_markdown_create();",
        )
        .replace(
            "~LexerMarkdown() override = default;",
            "~LexerMarkdown() override { notex_markdown_destroy(rustState); }",
        );
    let property = &source[property_start..lex_start];
    let generated = output.join("notex_markdown_lexer.cxx");
    fs::write(&generated, format!("{includes}\nextern \"C\" {{\nvoid *notex_markdown_create();\nvoid notex_markdown_destroy(void *);\nvoid notex_markdown_lex(void *, void *, size_t, size_t, int, bool);\n}}\nnamespace {{\n{metadata}\n{property}\n{LEX}\n}}\nextern const LexerModule lmMarkdown(SCLEX_MARKDOWN, LexerMarkdown::LexerFactoryMarkdown, \"markdown\");\n")).expect("write Markdown ABI adapter");
    generated
}
const LEX: &str = r#"
void SCI_METHOD LexerMarkdown::Lex(Sci_PositionU start, Sci_Position length, int init, IDocument *document) {
    Accessor source(document, nullptr);
    const auto size = static_cast<Sci_PositionU>(source.Length());
    if (length >= 0 && start <= size && static_cast<Sci_PositionU>(length) <= size - start)
        notex_markdown_lex(rustState, &source, start, static_cast<size_t>(length), init, options.headerEOLFill);
}
"#;
