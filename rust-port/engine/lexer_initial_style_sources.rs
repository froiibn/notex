use std::{fs, path::{Path, PathBuf}};

fn transform(source: &str) -> String {
    let mut source = source.to_owned();
    for (language, kind) in [("AVE", 0), ("GAP", 1)] {
        source = source.replace(
            &format!("style == SCE_{language}_STRINGEOL ? SCE_{language}_DEFAULT : style"),
            &format!("notex_lexer_initial_style({kind},style)"),
        );
    }
    source = source.replace(
        "if (style == SCE_CSOUND_STRINGEOL)\n\t\tstyle = SCE_CSOUND_DEFAULT;",
        "style = notex_lexer_initial_style(2,style);",
    );
    source
}

pub fn generate(input: &Path, manifest: &Path, out: &Path) -> PathBuf {
    let source = fs::read_to_string(input).unwrap().replace("\r\n", "\n");
    let port = transform(&source);
    if source == port { return input.to_path_buf(); }
    let header = manifest.join("engine/lexer_initial_style_ffi.h");
    println!("cargo:rerun-if-changed={}", header.display());
    fs::copy(header, out.join("notex_lexer_initial_style_ffi.h")).unwrap();
    let output = out.join(format!("notex_initial_{}", input.file_name().unwrap().to_string_lossy()));
    fs::write(&output, format!("#include \"notex_lexer_initial_style_ffi.h\"\n{port}")).unwrap();
    output
}

pub fn prepare_tests(repository: &Path, out: &Path) {
    let mut profiles = String::new();
    for (file, name, language) in [("ave", "Ave", "AVE"), ("gap", "Gap", "GAP"), ("csound", "Csound", "CSOUND")] {
        let path = repository.join(format!("rust-port/engine/{file}_lexer.cxx"));
        println!("cargo:rerun-if-changed={}", path.display());
        let source = fs::read_to_string(path).unwrap().replace("\r\n", "\n");
        let start = source.find(&format!("void Lex{name}(")).unwrap();
        let open = start + source[start..].find('{').unwrap();
        let mut depth = 1;
        let mut end = open + 1;
        while depth != 0 {
            match source.as_bytes()[end] { b'{' => depth += 1, b'}' => depth -= 1, _ => {} }
            end += 1;
        }
        let original = &source[start..end];
        assert!(original.contains(&format!("style == SCE_{language}_STRINGEOL")));
        profiles.push_str(&original.replace(&format!("Lex{name}("), &format!("Original{name}(")));
        profiles.push('\n');
        profiles.push_str(&transform(original).replace(&format!("Lex{name}("), &format!("Port{name}(")));
        profiles.push('\n');
        // Independently retain the actual vendor guard, rather than duplicating Rust constants.
        let vendor_name = if language == "CSOUND" { "Csound" } else { language };
        let vendor_path = repository.join(format!("lexilla/lexers/Lex{vendor_name}.cxx"));
        println!("cargo:rerun-if-changed={}", vendor_path.display());
        let vendor = fs::read_to_string(vendor_path).unwrap().replace("\r\n", "\n");
        let guard_start = vendor.find(&format!("if (initStyle == SCE_{language}_STRINGEOL)")).unwrap();
        let guard_end = guard_start + vendor[guard_start..].find("StyleContext sc(").unwrap();
        profiles.push_str(&format!("int Vendor{name}(int initStyle){{{} return initStyle;}}\n", &vendor[guard_start..guard_end]));
    }
    fs::write(out.join("notex_lexer_initial_style_profiles.inc"), profiles).unwrap();
}
