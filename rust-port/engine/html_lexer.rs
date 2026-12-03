use std::{fs, path::Path};

pub fn generate_html_lexer(original: &Path, bridge: &Path, output: &Path) -> std::path::PathBuf {
    for path in [original, bridge] {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    let source = fs::read_to_string(original)
        .expect("read the original HTML lexer registration")
        .replace("\r\n", "\n");
    let (headers, rest) = source
        .split_once("namespace {")
        .expect("locate original HTML lexer definitions");
    let (_, definitions) = rest
        .split_once("// Options used for LexerHTML")
        .expect("locate HTML lexer properties");
    let (metadata, methods) = definitions
        .split_once("const char * const tagsThatDoNotFold[]")
        .expect("locate HTML lexer option and style metadata");
    let (_, methods) = methods
        .split_once("class LexerHTML : public DefaultLexer")
        .expect("locate HTML lexer interface");
    let (methods, implementation) = methods
        .split_once("void SCI_METHOD LexerHTML::Lex(")
        .expect("locate HTML lexer entry point");
    let (_, factories) = implementation
        .split_once("extern const LexerModule lmHTML(")
        .expect("locate HTML lexer factory exports");
    let methods = methods
        .replace("\tstd::set<std::string> nonFoldingTags;\n\tstd::map<Sci_Position, std::vector<InterpolatingState>> interpolatingAtEol;", "\tvoid *rustState = nullptr;")
        .replace("osHTML(isPHPScript_),\n\t\tnonFoldingTags(std::begin(tagsThatDoNotFold), std::end(tagsThatDoNotFold))", "osHTML(isPHPScript_)")
        .replace("~LexerHTML() override = default;", "~LexerHTML() override { notex_html_release(rustState); }");
    assert!(methods.contains("void *rustState = nullptr;"));
    assert!(!methods.contains("nonFoldingTags"));
    let adapter = fs::read_to_string(bridge).expect("read the HTML lexer bridge");
    let (abi, entry) = adapter
        .split_once("// HTML lexer entry point.")
        .expect("locate HTML lexer adapter entry point");
    let path = output.join("notex_html_lexer.cxx");
    fs::write(
        &path,
        format!(
            "{headers}\nnamespace {{\n\
            enum : int {{ eScriptJS = 1 }};\n\
            enum class AllowPHP : int {{ None, PHP, Question }};\n\
            {metadata}\n}}\n{abi}\nclass LexerHTML : public DefaultLexer{methods}\n{entry}\n\
            extern const LexerModule lmHTML({factories}"
        ),
    )
    .expect("write the HTML lexer registration and Rust adapter");
    path
}
