//! Registration and original-reference builds for the remaining Rust lexer ports.

use std::{
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

#[path = "asm_lexer.rs"]
mod asm_lexer;
#[path = "baan_lexer.rs"]
mod baan_lexer;
#[path = "errorlist_lexer.rs"]
mod errorlist_lexer;
#[path = "escseq_lexer.rs"]
mod escseq_lexer;
#[path = "hollywood_lexer.rs"]
mod hollywood_lexer;
#[path = "markdown_lexer.rs"]
mod markdown_lexer;
#[path = "nix_lexer.rs"]
mod nix_lexer;
#[path = "progress_lexer.rs"]
mod progress_lexer;
#[path = "zig_lexer.rs"]
mod zig_lexer;

struct Port {
    original: &'static str,
    module: &'static str,
    adapter: Option<&'static str>,
    lexers: &'static [(&'static str, &'static str)],
}

const PORTS: &[Port] = &[
    Port {
        original: "LexAU3.cxx",
        module: "au3_lexer",
        adapter: Some("au3_lexer.cxx"),
        lexers: &[("au3", "lmAU3")],
    },
    Port {
        original: "LexAbaqus.cxx",
        module: "abaqus_lexer",
        adapter: Some("abaqus_lexer.cxx"),
        lexers: &[("abaqus", "lmAbaqus")],
    },
    Port {
        original: "LexAsciidoc.cxx",
        module: "asciidoc_lexer",
        adapter: Some("asciidoc_lexer.cxx"),
        lexers: &[("asciidoc", "lmAsciidoc")],
    },
    Port {
        original: "LexAsm.cxx",
        module: "asm_lexer",
        adapter: None,
        lexers: &[("asm", "lmAsm"), ("as", "lmAs")],
    },
    Port {
        original: "LexBaan.cxx",
        module: "baan_lexer",
        adapter: None,
        lexers: &[("baan", "lmBaan")],
    },
    Port {
        original: "LexBash.cxx",
        module: "bash_lexer",
        adapter: Some("bash_lexer.cxx"),
        lexers: &[("bash", "lmBash")],
    },
    Port {
        original: "LexBasic.cxx",
        module: "basic_lexer",
        adapter: Some("basic_lexer.cxx"),
        lexers: &[
            ("blitzbasic", "lmBlitzBasic"),
            ("purebasic", "lmPureBasic"),
            ("freebasic", "lmFreeBasic"),
        ],
    },
    Port {
        original: "LexCLW.cxx",
        module: "clw_lexer",
        adapter: Some("clw_lexer.cxx"),
        lexers: &[("clarion", "lmClw"), ("clarionnocase", "lmClwNoCase")],
    },
    Port {
        original: "LexCOBOL.cxx",
        module: "cobol_lexer",
        adapter: Some("cobol_lexer.cxx"),
        lexers: &[("COBOL", "lmCOBOL")],
    },
    Port {
        original: "LexCSS.cxx",
        module: "css_lexer",
        adapter: Some("css_lexer.cxx"),
        lexers: &[("css", "lmCss")],
    },
    Port {
        original: "LexCoffeeScript.cxx",
        module: "coffeescript_lexer",
        adapter: Some("coffeescript_lexer.cxx"),
        lexers: &[("coffeescript", "lmCoffeeScript")],
    },
    Port {
        original: "LexD.cxx",
        module: "d_lexer",
        adapter: Some("d_lexer.cxx"),
        lexers: &[("d", "lmD")],
    },
    Port {
        original: "LexDart.cxx",
        module: "dart_lexer",
        adapter: Some("dart_lexer.cxx"),
        lexers: &[("dart", "lmDart")],
    },
    Port {
        original: "LexDataflex.cxx",
        module: "dataflex_lexer",
        adapter: Some("dataflex_lexer.cxx"),
        lexers: &[("dataflex", "lmDataflex")],
    },
    Port {
        original: "LexECL.cxx",
        module: "ecl_lexer",
        adapter: Some("ecl_lexer.cxx"),
        lexers: &[("ecl", "lmECL")],
    },
    Port {
        original: "LexErlang.cxx",
        module: "erlang_lexer",
        adapter: Some("erlang_lexer.cxx"),
        lexers: &[("erlang", "lmErlang")],
    },
    Port {
        original: "LexErrorList.cxx",
        module: "errorlist_lexer",
        adapter: None,
        lexers: &[("errorlist", "lmErrorList")],
    },
    Port {
        original: "LexEscSeq.cxx",
        module: "escseq_lexer",
        adapter: None,
        lexers: &[("escseq", "lmEscSeq")],
    },
    Port {
        original: "LexFSharp.cxx",
        module: "fsharp_lexer",
        adapter: Some("fsharp_lexer.cxx"),
        lexers: &[("fsharp", "lmFSharp")],
    },
    Port {
        original: "LexFortran.cxx",
        module: "fortran_lexer",
        adapter: Some("fortran_lexer.cxx"),
        lexers: &[("fortran", "lmFortran"), ("f77", "lmF77")],
    },
    Port {
        original: "LexGDScript.cxx",
        module: "gdscript_lexer",
        adapter: Some("gdscript_lexer.cxx"),
        lexers: &[("gdscript", "lmGDScript")],
    },
    Port {
        original: "LexHaskell.cxx",
        module: "haskell_lexer",
        adapter: Some("haskell_lexer.cxx"),
        lexers: &[
            ("haskell", "lmHaskell"),
            ("literatehaskell", "lmLiterateHaskell"),
        ],
    },
    Port {
        original: "LexHex.cxx",
        module: "hex_lexer",
        adapter: Some("hex_lexer.cxx"),
        lexers: &[("srec", "lmSrec"), ("ihex", "lmIHex"), ("tehex", "lmTEHex")],
    },
    Port {
        original: "LexHollywood.cxx",
        module: "hollywood_lexer",
        adapter: None,
        lexers: &[("hollywood", "lmHollywood")],
    },
    Port {
        original: "LexJulia.cxx",
        module: "julia_lexer",
        adapter: Some("julia_lexer.cxx"),
        lexers: &[("julia", "lmJulia")],
    },
    Port {
        original: "LexKVIrc.cxx",
        module: "kvirc_lexer",
        adapter: Some("kvirc_lexer.cxx"),
        lexers: &[("kvirc", "lmKVIrc")],
    },
    Port {
        original: "LexLaTeX.cxx",
        module: "latex_lexer",
        adapter: Some("latex_lexer.cxx"),
        lexers: &[("latex", "lmLatex")],
    },
    Port {
        original: "LexLua.cxx",
        module: "lua_lexer",
        adapter: Some("lua_lexer.cxx"),
        lexers: &[("lua", "lmLua")],
    },
    Port {
        original: "LexMagik.cxx",
        module: "magik_lexer",
        adapter: Some("magik_lexer.cxx"),
        lexers: &[("magiksf", "lmMagikSF")],
    },
    Port {
        original: "LexMarkdown.cxx",
        module: "markdown_lexer",
        adapter: None,
        lexers: &[("markdown", "lmMarkdown")],
    },
    Port {
        original: "LexMatlab.cxx",
        module: "matlab_lexer",
        adapter: Some("matlab_lexer.cxx"),
        lexers: &[("matlab", "lmMatlab"), ("octave", "lmOctave")],
    },
    Port {
        original: "LexModula.cxx",
        module: "modula_lexer",
        adapter: Some("modula_lexer.cxx"),
        lexers: &[("modula", "lmModula")],
    },
    Port {
        original: "LexMySQL.cxx",
        module: "mysql_lexer",
        adapter: Some("mysql_lexer.cxx"),
        lexers: &[("mysql", "lmMySQL")],
    },
    Port {
        original: "LexNim.cxx",
        module: "nim_lexer",
        adapter: Some("nim_lexer.cxx"),
        lexers: &[("nim", "lmNim")],
    },
    Port {
        original: "LexNimrod.cxx",
        module: "nimrod_lexer",
        adapter: Some("nimrod_lexer.cxx"),
        lexers: &[("nimrod", "lmNimrod")],
    },
    Port {
        original: "LexNix.cxx",
        module: "nix_lexer",
        adapter: None,
        lexers: &[("nix", "lmNix")],
    },
    Port {
        original: "LexNsis.cxx",
        module: "nsis_lexer",
        adapter: Some("nsis_lexer.cxx"),
        lexers: &[("nsis", "lmNsis")],
    },
    Port {
        original: "LexOScript.cxx",
        module: "oscript_lexer",
        adapter: Some("oscript_lexer.cxx"),
        lexers: &[("oscript", "lmOScript")],
    },
    Port {
        original: "LexObjC.cxx",
        module: "objc_lexer",
        adapter: Some("objc_lexer.cxx"),
        lexers: &[("objc", "lmObjC")],
    },
    Port {
        original: "LexPB.cxx",
        module: "pb_lexer",
        adapter: Some("pb_lexer.cxx"),
        lexers: &[("powerbasic", "lmPB")],
    },
    Port {
        original: "LexPascal.cxx",
        module: "pascal_lexer",
        adapter: Some("pascal_lexer.cxx"),
        lexers: &[("pascal", "lmPascal")],
    },
    Port {
        original: "LexPerl.cxx",
        module: "perl_lexer",
        adapter: Some("perl_lexer.cxx"),
        lexers: &[("perl", "lmPerl")],
    },
    Port {
        original: "LexPowerPro.cxx",
        module: "powerpro_lexer",
        adapter: Some("powerpro_lexer.cxx"),
        lexers: &[("powerpro", "lmPowerPro")],
    },
    Port {
        original: "LexProgress.cxx",
        module: "progress_lexer",
        adapter: None,
        lexers: &[("abl", "lmProgress")],
    },
    Port {
        original: "LexRaku.cxx",
        module: "raku_lexer",
        adapter: Some("raku_lexer.cxx"),
        lexers: &[("raku", "lmRaku")],
    },
    Port {
        original: "LexRuby.cxx",
        module: "ruby_lexer",
        adapter: Some("ruby_lexer.cxx"),
        lexers: &[("ruby", "lmRuby")],
    },
    Port {
        original: "LexSQL.cxx",
        module: "sql_lexer",
        adapter: Some("sql_lexer.cxx"),
        lexers: &[("sql", "lmSQL")],
    },
    Port {
        original: "LexTADS3.cxx",
        module: "tads3_lexer",
        adapter: Some("tads3_lexer.cxx"),
        lexers: &[("tads3", "lmTADS3")],
    },
    Port {
        original: "LexTCMD.cxx",
        module: "tcmd_lexer",
        adapter: Some("tcmd_lexer.cxx"),
        lexers: &[("tcmd", "lmTCMD")],
    },
    Port {
        original: "LexTeX.cxx",
        module: "tex_lexer",
        adapter: Some("tex_lexer.cxx"),
        lexers: &[("tex", "lmTeX")],
    },
    Port {
        original: "LexTroff.cxx",
        module: "troff_lexer",
        adapter: Some("troff_lexer.cxx"),
        lexers: &[("troff", "lmTroff")],
    },
    Port {
        original: "LexTxt2tags.cxx",
        module: "txt2tags_lexer",
        adapter: Some("txt2tags_lexer.cxx"),
        lexers: &[("txt2tags", "lmTxt2tags")],
    },
    Port {
        original: "LexUser.cxx",
        module: "user_lexer",
        adapter: Some("user_lexer.cxx"),
        lexers: &[("user", "lmUserDefine")],
    },
    Port {
        original: "LexVHDL.cxx",
        module: "vhdl_lexer",
        adapter: Some("vhdl_lexer.cxx"),
        lexers: &[("vhdl", "lmVHDL")],
    },
    Port {
        original: "LexVerilog.cxx",
        module: "verilog_lexer",
        adapter: Some("verilog_lexer.cxx"),
        lexers: &[("verilog", "lmVerilog")],
    },
    Port {
        original: "LexVisualProlog.cxx",
        module: "visualprolog_lexer",
        adapter: Some("visualprolog_lexer.cxx"),
        lexers: &[("visualprolog", "lmVisualProlog")],
    },
    Port {
        original: "LexZig.cxx",
        module: "zig_lexer",
        adapter: None,
        lexers: &[("zig", "lmZig")],
    },
];

pub fn contains(original: &Path) -> bool {
    PORTS.iter().any(|port| {
        original
            .file_name()
            .is_some_and(|name| name == port.original)
    })
}

pub fn sources(repository: &Path, manifest: &Path, output: &Path) -> Vec<PathBuf> {
    let mut modules = String::new();
    let mut names = String::from("const MIGRATED_LEXER_NAMES: &[&str] = &[");
    let mut references =
        String::from("// Generated from the Rust lexer registration table.\n#pragma once\n");
    let mut lookup = String::from(
        "inline const Lexilla::LexerModule *NotexPortedReference(std::string_view name) {\n",
    );
    let mut sources = Vec::new();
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
        let converted = port.lexers.iter().filter(|(_, symbol)| in_rust(symbol)).count();
        assert!(
            converted == 0 || converted == port.lexers.len(),
            "move every module of {} to Rust together",
            port.original
        );
        let source = if converted != 0 {
            None
        } else if let Some(adapter) = port.adapter {
            let adapter = manifest.join("engine").join(adapter);
            println!("cargo:rerun-if-changed={}", adapter.display());
            Some(adapter)
        } else {
            Some(match port.module {
                "asm_lexer" => asm_lexer::generate(&original, output),
                "baan_lexer" => baan_lexer::generate(&original, output),
                "escseq_lexer" => escseq_lexer::generate(&original, output),
                "hollywood_lexer" => hollywood_lexer::generate(&original, output),
                "nix_lexer" => nix_lexer::generate(&original, output),
                "progress_lexer" => progress_lexer::generate(&original, output),
                "zig_lexer" => zig_lexer::generate(&original, output),
                "errorlist_lexer" => errorlist_lexer::generate(&original, output),
                "markdown_lexer" => markdown_lexer::generate(&original, output),
                _ => panic!("Missing ABI generator for {}", port.module),
            })
        };
        sources.extend(source);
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
    if !PORTS.is_empty() {
        let support = manifest.join("engine/lexer_support.cxx");
        println!("cargo:rerun-if-changed={}", support.display());
        sources.push(support);
    }
    sources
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
