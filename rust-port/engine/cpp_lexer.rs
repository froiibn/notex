use std::fs;
use std::path::{Path, PathBuf};

pub fn generate(original: &Path, bridge: &Path, output: &Path) -> PathBuf {
    println!("cargo:rerun-if-changed={}", original.display());
    println!("cargo:rerun-if-changed={}", bridge.display());
    let source = fs::read_to_string(original)
        .expect("read C++ lexer metadata")
        .replace("\r\n", "\n");
    // Reuse only immutable metadata and ABI methods. Lexing, folding and
    // persistent lexical state are implemented in Rust.
    let metadata = &source[source
        .find("enum class BackQuotedString")
        .expect("C++ quoting options")
        ..source
            .find("class LexerCPP : public ILexer5")
            .expect("C++ lexer class")];
    let (quoting, _) = metadata
        .split_once("// string interpolating state")
        .expect("C++ quoting values");
    let options = &metadata[metadata
        .find("struct OptionsCPP")
        .expect("C++ option metadata")..];
    let original_class = &source[source
        .find("class LexerCPP : public ILexer5")
        .expect("C++ class")..];
    let (_, abi) = original_class
        .split_once("\tvoid SCI_METHOD Release()")
        .expect("C++ release ABI");
    let (abi, _) = abi
        .split_once("\tvoid EvaluateTokens")
        .expect("C++ lexer ABI boundary");
    let bridge = fs::read_to_string(bridge).expect("read the C++ lexer adapter");
    let generated = output.join("notex_cpp_lexer.cxx");
    fs::write(
        &generated,
        bridge
            .replace("// ORIGINAL_METADATA", &format!("{quoting}{options}"))
            .replace(
                "// ORIGINAL_ILexer5_METHODS",
                &format!("\tvoid SCI_METHOD Release(){abi}"),
            ),
    )
    .expect("write the C++ lexer adapter");
    generated
}
