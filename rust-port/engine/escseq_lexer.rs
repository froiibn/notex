//! Retains the native EscSeq metadata and property ABI around Rust lexing.
use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn generate(original: &Path, output: &Path) -> PathBuf {
    println!("cargo:rerun-if-changed={}", original.display());
    let original = fs::read_to_string(original)
        .expect("read escape-sequence lexer metadata")
        .replace("\r\n", "\n");
    let boundary = original
        .find("constexpr bool Is0To9")
        .expect("escape-sequence algorithm boundary");
    let prefix = &original[..boundary];
    let generated = output.join("notex_escseq_lexer.cxx");
    fs::write(&generated, format!("{prefix}\n{WRAPPER}\n}}\nextern const LexerModule lmEscSeq(SCLEX_ESCSEQ, LexerEscSeq::LexerFactoryEscSeq, \"escseq\", emptyWordListDesc);\n")).expect("write escape-sequence Rust adapter");
    generated
}

const WRAPPER: &str = r#"
extern "C" void notex_escseq_lex(void *, size_t, size_t, bool);
void LexerEscSeq::Lex(Sci_PositionU start, Sci_Position length, int, IDocument *document) {
    Accessor accessor(document, nullptr);
    const auto size = static_cast<Sci_PositionU>(accessor.Length());
    if (length >= 0 && start <= size && static_cast<Sci_PositionU>(length) <= size - start)
        notex_escseq_lex(&accessor, start, static_cast<size_t>(length), options.colourText);
}
"#;
