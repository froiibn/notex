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
    // The AVE, GAP and Csound adapters moved to Rust; their entry points call
    // notex_lexer_initial_style, so the test retains only the actual vendor guards.
    let header = super::port_dir().join("engine/lexer_initial_style_ffi.h");
    println!("cargo:rerun-if-changed={}", header.display());
    fs::copy(header, out.join("notex_lexer_initial_style_ffi.h")).unwrap();
    let mut profiles = String::new();
    for (name, language) in [("Ave", "AVE"), ("Gap", "GAP"), ("Csound", "CSOUND")] {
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
