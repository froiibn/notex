//! Registration and original-reference builds for the remaining Rust lexer ports.

use std::{fmt::Write, fs, path::Path};

struct Port {
    original: &'static str,
    module: &'static str,
    lexers: &'static [(&'static str, &'static str)],
}

const PORTS: &[Port] = &[
    Port {
        original: "LexAU3.cxx",
        module: "au3_lexer",
        lexers: &[("au3", "lmAU3")],
    },
    Port {
        original: "LexAbaqus.cxx",
        module: "abaqus_lexer",
        lexers: &[("abaqus", "lmAbaqus")],
    },
    Port {
        original: "LexAsciidoc.cxx",
        module: "asciidoc_lexer",
        lexers: &[("asciidoc", "lmAsciidoc")],
    },
    Port {
        original: "LexAsm.cxx",
        module: "asm_lexer",
        lexers: &[("asm", "lmAsm"), ("as", "lmAs")],
    },
    Port {
        original: "LexBaan.cxx",
        module: "baan_lexer",
        lexers: &[("baan", "lmBaan")],
    },
    Port {
        original: "LexBash.cxx",
        module: "bash_lexer",
        lexers: &[("bash", "lmBash")],
    },
    Port {
        original: "LexBasic.cxx",
        module: "basic_lexer",
        lexers: &[
            ("blitzbasic", "lmBlitzBasic"),
            ("purebasic", "lmPureBasic"),
            ("freebasic", "lmFreeBasic"),
        ],
    },
    Port {
        original: "LexCLW.cxx",
        module: "clw_lexer",
        lexers: &[("clarion", "lmClw"), ("clarionnocase", "lmClwNoCase")],
    },
    Port {
        original: "LexCOBOL.cxx",
        module: "cobol_lexer",
        lexers: &[("COBOL", "lmCOBOL")],
    },
    Port {
        original: "LexCSS.cxx",
        module: "css_lexer",
        lexers: &[("css", "lmCss")],
    },
    Port {
        original: "LexCoffeeScript.cxx",
        module: "coffeescript_lexer",
        lexers: &[("coffeescript", "lmCoffeeScript")],
    },
    Port {
        original: "LexD.cxx",
        module: "d_lexer",
        lexers: &[("d", "lmD")],
    },
    Port {
        original: "LexDart.cxx",
        module: "dart_lexer",
        lexers: &[("dart", "lmDart")],
    },
    Port {
        original: "LexDataflex.cxx",
        module: "dataflex_lexer",
        lexers: &[("dataflex", "lmDataflex")],
    },
    Port {
        original: "LexECL.cxx",
        module: "ecl_lexer",
        lexers: &[("ecl", "lmECL")],
    },
    Port {
        original: "LexErlang.cxx",
        module: "erlang_lexer",
        lexers: &[("erlang", "lmErlang")],
    },
    Port {
        original: "LexErrorList.cxx",
        module: "errorlist_lexer",
        lexers: &[("errorlist", "lmErrorList")],
    },
    Port {
        original: "LexEscSeq.cxx",
        module: "escseq_lexer",
        lexers: &[("escseq", "lmEscSeq")],
    },
    Port {
        original: "LexFSharp.cxx",
        module: "fsharp_lexer",
        lexers: &[("fsharp", "lmFSharp")],
    },
    Port {
        original: "LexFortran.cxx",
        module: "fortran_lexer",
        lexers: &[("fortran", "lmFortran"), ("f77", "lmF77")],
    },
    Port {
        original: "LexGDScript.cxx",
        module: "gdscript_lexer",
        lexers: &[("gdscript", "lmGDScript")],
    },
    Port {
        original: "LexHaskell.cxx",
        module: "haskell_lexer",
        lexers: &[
            ("haskell", "lmHaskell"),
            ("literatehaskell", "lmLiterateHaskell"),
        ],
    },
    Port {
        original: "LexHex.cxx",
        module: "hex_lexer",
        lexers: &[("srec", "lmSrec"), ("ihex", "lmIHex"), ("tehex", "lmTEHex")],
    },
    Port {
        original: "LexHollywood.cxx",
        module: "hollywood_lexer",
        lexers: &[("hollywood", "lmHollywood")],
    },
    Port {
        original: "LexJulia.cxx",
        module: "julia_lexer",
        lexers: &[("julia", "lmJulia")],
    },
    Port {
        original: "LexKVIrc.cxx",
        module: "kvirc_lexer",
        lexers: &[("kvirc", "lmKVIrc")],
    },
    Port {
        original: "LexLaTeX.cxx",
        module: "latex_lexer",
        lexers: &[("latex", "lmLatex")],
    },
    Port {
        original: "LexLua.cxx",
        module: "lua_lexer",
        lexers: &[("lua", "lmLua")],
    },
    Port {
        original: "LexMagik.cxx",
        module: "magik_lexer",
        lexers: &[("magiksf", "lmMagikSF")],
    },
    Port {
        original: "LexMarkdown.cxx",
        module: "markdown_lexer",
        lexers: &[("markdown", "lmMarkdown")],
    },
    Port {
        original: "LexMatlab.cxx",
        module: "matlab_lexer",
        lexers: &[("matlab", "lmMatlab"), ("octave", "lmOctave")],
    },
    Port {
        original: "LexModula.cxx",
        module: "modula_lexer",
        lexers: &[("modula", "lmModula")],
    },
    Port {
        original: "LexMySQL.cxx",
        module: "mysql_lexer",
        lexers: &[("mysql", "lmMySQL")],
    },
    Port {
        original: "LexNim.cxx",
        module: "nim_lexer",
        lexers: &[("nim", "lmNim")],
    },
    Port {
        original: "LexNimrod.cxx",
        module: "nimrod_lexer",
        lexers: &[("nimrod", "lmNimrod")],
    },
    Port {
        original: "LexNix.cxx",
        module: "nix_lexer",
        lexers: &[("nix", "lmNix")],
    },
    Port {
        original: "LexNsis.cxx",
        module: "nsis_lexer",
        lexers: &[("nsis", "lmNsis")],
    },
    Port {
        original: "LexOScript.cxx",
        module: "oscript_lexer",
        lexers: &[("oscript", "lmOScript")],
    },
    Port {
        original: "LexObjC.cxx",
        module: "objc_lexer",
        lexers: &[("objc", "lmObjC")],
    },
    Port {
        original: "LexPB.cxx",
        module: "pb_lexer",
        lexers: &[("powerbasic", "lmPB")],
    },
    Port {
        original: "LexPascal.cxx",
        module: "pascal_lexer",
        lexers: &[("pascal", "lmPascal")],
    },
    Port {
        original: "LexPerl.cxx",
        module: "perl_lexer",
        lexers: &[("perl", "lmPerl")],
    },
    Port {
        original: "LexPowerPro.cxx",
        module: "powerpro_lexer",
        lexers: &[("powerpro", "lmPowerPro")],
    },
    Port {
        original: "LexProgress.cxx",
        module: "progress_lexer",
        lexers: &[("abl", "lmProgress")],
    },
    Port {
        original: "LexRaku.cxx",
        module: "raku_lexer",
        lexers: &[("raku", "lmRaku")],
    },
    Port {
        original: "LexRuby.cxx",
        module: "ruby_lexer",
        lexers: &[("ruby", "lmRuby")],
    },
    Port {
        original: "LexSQL.cxx",
        module: "sql_lexer",
        lexers: &[("sql", "lmSQL")],
    },
    Port {
        original: "LexTADS3.cxx",
        module: "tads3_lexer",
        lexers: &[("tads3", "lmTADS3")],
    },
    Port {
        original: "LexTCMD.cxx",
        module: "tcmd_lexer",
        lexers: &[("tcmd", "lmTCMD")],
    },
    Port {
        original: "LexTeX.cxx",
        module: "tex_lexer",
        lexers: &[("tex", "lmTeX")],
    },
    Port {
        original: "LexTroff.cxx",
        module: "troff_lexer",
        lexers: &[("troff", "lmTroff")],
    },
    Port {
        original: "LexTxt2tags.cxx",
        module: "txt2tags_lexer",
        lexers: &[("txt2tags", "lmTxt2tags")],
    },
    Port {
        original: "LexUser.cxx",
        module: "user_lexer",
        lexers: &[("user", "lmUserDefine")],
    },
    Port {
        original: "LexVHDL.cxx",
        module: "vhdl_lexer",
        lexers: &[("vhdl", "lmVHDL")],
    },
    Port {
        original: "LexVerilog.cxx",
        module: "verilog_lexer",
        lexers: &[("verilog", "lmVerilog")],
    },
    Port {
        original: "LexVisualProlog.cxx",
        module: "visualprolog_lexer",
        lexers: &[("visualprolog", "lmVisualProlog")],
    },
    Port {
        original: "LexZig.cxx",
        module: "zig_lexer",
        lexers: &[("zig", "lmZig")],
    },
];

pub fn generate(repository: &Path, manifest: &Path, output: &Path) {
    let mut modules = String::new();
    let mut names = String::from("const MIGRATED_LEXER_NAMES: &[&str] = &[");
    let mut references =
        String::from("// Generated from the Rust lexer registration table.\n#pragma once\n");
    let mut lookup = String::from(
        "inline const Lexilla::LexerModule *NotexPortedReference(std::string_view name) {\n",
    );
    let rust_list = manifest.join("engine/rust_lexer_modules.txt");
    let rust_modules = fs::read_to_string(&rust_list).expect("read Rust lexer module list");
    let in_rust = |symbol: &str| {
        rust_modules
            .lines()
            .any(|line| line.split_whitespace().next() == Some(symbol))
    };
    for port in PORTS {
        let original = repository.join("lexilla/lexers").join(port.original);
        let rust = manifest.join("src").join(format!("{}.rs", port.module));
        println!("cargo:rerun-if-changed={}", original.display());
        writeln!(
            modules,
            "#[path = {:?}]\nmod {};",
            rust.to_string_lossy(),
            port.module
        )
        .unwrap();
        assert!(
            port.lexers.iter().all(|(_, symbol)| in_rust(symbol)),
            "{} has a catalogue module that is not in Rust",
            port.original
        );
        for &(name, symbol) in port.lexers {
            writeln!(
                references,
                "extern const Lexilla::LexerModule {symbol}Original;"
            )
            .unwrap();
            writeln!(
                lookup,
                "    if (name == {name:?}) return &{symbol}Original;"
            )
            .unwrap();
            write!(names, "{name:?},").unwrap();
        }
    }
    lookup.push_str("    return nullptr;\n}\n");
    references.push_str(&lookup);
    names.push_str("];\n");
    fs::write(output.join("notex_ported_lexers.rs"), modules)
        .expect("write Rust lexer registrations");
    fs::write(output.join("notex_ported_lexer_names.rs"), names)
        .expect("write reference lexer names");
    fs::write(output.join("notex_ported_lexer_references.h"), references)
        .expect("write reference lexer declarations");
}

pub fn build_references(repository: &Path, native: &cc::Build) {
    for port in PORTS {
        let mut reference = native.clone();
        for &(_, symbol) in port.lexers {
            reference.define(symbol, format!("{symbol}Original").as_str());
        }
        let path = repository.join("lexilla/lexers").join(port.original);
        let text = fs::read_to_string(&path).expect("read original lexer declarations");
        for declaration in text.split("class ").skip(1) {
            let class: String = declaration
                .chars()
                .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
                .collect();
            if class.starts_with("Lexer") {
                reference.define(&class, format!("{class}Original").as_str());
            }
        }
        reference
            .file(path)
            .compile(&format!("notex_original_{}", port.module));
    }
}
