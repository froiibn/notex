use std::{fs, path::Path};

pub fn prepare_tests(repository: &Path, out: &Path) {
    // The Rust AVE, GAP and Csound lexers call notex_lexer_initial_style; the
    // test compares it with the vendor guards cut from the original lexers.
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
