use std::fs;
use std::path::{Path, PathBuf};

pub fn generate(original: &Path, bridge: &Path, output: &Path) -> PathBuf {
    println!("cargo:rerun-if-changed={}", original.display());
    println!("cargo:rerun-if-changed={}", bridge.display());
    let original = fs::read_to_string(original)
        .expect("read original Python lexer declarations")
        .replace("\r\n", "\n");
    let (includes, options) = original
        .split_once("namespace {")
        .expect("locate Python lexer declarations");
    let (_, options) = options
        .split_once("// Options used for LexerPython")
        .expect("locate Python lexer properties");
    let (metadata, _) = options
        .split_once("\nprivate:\n\tvoid ProcessLineEnd")
        .expect("locate Python lexer class boundary");
    let allowed_literals = metadata
        .split_once("\n\t[[nodiscard]] literalsAllowed AllowedLiterals()")
        .and_then(|(_, tail)| tail.split_once("\n\t}"))
        .map(|(method, _)| {
            format!("\n\t[[nodiscard]] literalsAllowed AllowedLiterals(){method}\n\t}}")
        })
        .expect("locate Python literal properties");
    let metadata = metadata.replace(&allowed_literals, "").replace(
        "std::map<Sci_Position, std::vector<SingleFStringExpState> > ftripleStateAtEol;",
        "void *state = nullptr;",
    );
    assert!(metadata.contains("void *state = nullptr;"));
    let (methods, _) = original
        .split_once("Sci_Position SCI_METHOD LexerPython::PropertySet(")
        .and_then(|(_, source)| source.split_once("void LexerPython::ProcessLineEnd("))
        .expect("locate Python lexer property methods");
    let bridge = fs::read_to_string(bridge).expect("read Python lexer adapter");
    let generated = format!(
        "{includes}\nextern \"C\" void notex_python_state_free(void *state);\n\nnamespace {{\n{metadata}\n\t~LexerPython() override {{ notex_python_state_free(state); }}\n}};\n\nSci_Position SCI_METHOD LexerPython::PropertySet({methods}\n{bridge}"
    );
    let path = output.join("notex_python_lexer.cxx");
    fs::write(&path, generated).expect("write Python lexer adapter with original metadata");
    path
}
