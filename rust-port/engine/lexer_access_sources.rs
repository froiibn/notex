use std::{fs, path::Path};

// Generate ABI-identical declarations without changing the reference headers.
// Fail on upstream signature drift instead of silently keeping an old algorithm.
fn declare(source: &mut String, signature: &str) {
    let start = source
        .find(signature)
        .expect("original lexer method signature");
    assert!(!source[start + signature.len()..].contains(signature));
    let brace = start
        + source[start..]
            .find('{')
            .expect("original lexer method body");
    let mut depth = 0;
    let mut end = None;
    for (offset, byte) in source.as_bytes()[brace..].iter().enumerate() {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    end = Some(brace + offset + 1);
                    break;
                }
            }
            _ => {}
        }
    }
    source.replace_range(
        start..end.expect("balanced lexer method body"),
        &format!("{signature};"),
    );
}

pub fn prepare(repository: &Path, output: &Path) -> std::path::PathBuf {
    let directory = output.join("lexilla-port");
    fs::create_dir_all(&directory).expect("create generated lexer headers");
    for (name, methods) in [
        (
            "LexAccessor.h",
            &[
                "void Fill(Sci_Position position)",
                "explicit LexAccessor(Scintilla::IDocument *pAccess_)",
                "bool Match(Sci_Position pos, const char *s)",
                "void ColourTo(Sci_PositionU pos, int chAttr)",
            ][..],
        ),
        (
            "StyleContext.h",
            &[
                "void GetNextChar()",
                "void Complete()",
                "void Forward()",
                "void Forward(Sci_Position nb)",
                "void ForwardBytes(Sci_Position nb)",
                "void SetState(int state_)",
                "void ForwardSetState(int state_)",
                "int GetRelativeCharacter(Sci_Position n)",
                "bool Match(const char *s)",
            ][..],
        ),
    ] {
        let path = repository.join("lexilla/lexlib").join(name);
        println!("cargo:rerun-if-changed={}", path.display());
        let mut source = fs::read_to_string(path).expect("read original lexer header");
        for method in methods {
            declare(&mut source, method);
        }
        fs::write(directory.join(name), source).expect("write lexer ABI declarations");
    }
    directory
}
