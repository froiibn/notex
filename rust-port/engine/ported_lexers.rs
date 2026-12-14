//! The modules of the lexers that were ported together.

use std::{fmt::Write, fs, path::Path};

struct Port {
    original: &'static str,
    module: &'static str,
    lexers: &'static [&'static str],
}

const PORTS: &[Port] = &[
    Port {
        original: "LexAU3.cxx",
        module: "au3_lexer",
        lexers: &["lmAU3"],
    },
    Port {
        original: "LexAbaqus.cxx",
        module: "abaqus_lexer",
        lexers: &["lmAbaqus"],
    },
    Port {
        original: "LexAsciidoc.cxx",
        module: "asciidoc_lexer",
        lexers: &["lmAsciidoc"],
    },
    Port {
        original: "LexAsm.cxx",
        module: "asm_lexer",
        lexers: &["lmAsm", "lmAs"],
    },
    Port {
        original: "LexBaan.cxx",
        module: "baan_lexer",
        lexers: &["lmBaan"],
    },
    Port {
        original: "LexBash.cxx",
        module: "bash_lexer",
        lexers: &["lmBash"],
    },
    Port {
        original: "LexBasic.cxx",
        module: "basic_lexer",
        lexers: &[
            "lmBlitzBasic",
            "lmPureBasic",
            "lmFreeBasic",
        ],
    },
    Port {
        original: "LexCLW.cxx",
        module: "clw_lexer",
        lexers: &["lmClw", "lmClwNoCase"],
    },
    Port {
        original: "LexCOBOL.cxx",
        module: "cobol_lexer",
        lexers: &["lmCOBOL"],
    },
    Port {
        original: "LexCSS.cxx",
        module: "css_lexer",
        lexers: &["lmCss"],
    },
    Port {
        original: "LexCoffeeScript.cxx",
        module: "coffeescript_lexer",
        lexers: &["lmCoffeeScript"],
    },
    Port {
        original: "LexD.cxx",
        module: "d_lexer",
        lexers: &["lmD"],
    },
    Port {
        original: "LexDart.cxx",
        module: "dart_lexer",
        lexers: &["lmDart"],
    },
    Port {
        original: "LexDataflex.cxx",
        module: "dataflex_lexer",
        lexers: &["lmDataflex"],
    },
    Port {
        original: "LexECL.cxx",
        module: "ecl_lexer",
        lexers: &["lmECL"],
    },
    Port {
        original: "LexErlang.cxx",
        module: "erlang_lexer",
        lexers: &["lmErlang"],
    },
    Port {
        original: "LexErrorList.cxx",
        module: "errorlist_lexer",
        lexers: &["lmErrorList"],
    },
    Port {
        original: "LexEscSeq.cxx",
        module: "escseq_lexer",
        lexers: &["lmEscSeq"],
    },
    Port {
        original: "LexFSharp.cxx",
        module: "fsharp_lexer",
        lexers: &["lmFSharp"],
    },
    Port {
        original: "LexFortran.cxx",
        module: "fortran_lexer",
        lexers: &["lmFortran", "lmF77"],
    },
    Port {
        original: "LexGDScript.cxx",
        module: "gdscript_lexer",
        lexers: &["lmGDScript"],
    },
    Port {
        original: "LexHaskell.cxx",
        module: "haskell_lexer",
        lexers: &[
            "lmHaskell",
            "lmLiterateHaskell",
        ],
    },
    Port {
        original: "LexHex.cxx",
        module: "hex_lexer",
        lexers: &["lmSrec", "lmIHex", "lmTEHex"],
    },
    Port {
        original: "LexHollywood.cxx",
        module: "hollywood_lexer",
        lexers: &["lmHollywood"],
    },
    Port {
        original: "LexJulia.cxx",
        module: "julia_lexer",
        lexers: &["lmJulia"],
    },
    Port {
        original: "LexKVIrc.cxx",
        module: "kvirc_lexer",
        lexers: &["lmKVIrc"],
    },
    Port {
        original: "LexLaTeX.cxx",
        module: "latex_lexer",
        lexers: &["lmLatex"],
    },
    Port {
        original: "LexLua.cxx",
        module: "lua_lexer",
        lexers: &["lmLua"],
    },
    Port {
        original: "LexMagik.cxx",
        module: "magik_lexer",
        lexers: &["lmMagikSF"],
    },
    Port {
        original: "LexMarkdown.cxx",
        module: "markdown_lexer",
        lexers: &["lmMarkdown"],
    },
    Port {
        original: "LexMatlab.cxx",
        module: "matlab_lexer",
        lexers: &["lmMatlab", "lmOctave"],
    },
    Port {
        original: "LexModula.cxx",
        module: "modula_lexer",
        lexers: &["lmModula"],
    },
    Port {
        original: "LexMySQL.cxx",
        module: "mysql_lexer",
        lexers: &["lmMySQL"],
    },
    Port {
        original: "LexNim.cxx",
        module: "nim_lexer",
        lexers: &["lmNim"],
    },
    Port {
        original: "LexNimrod.cxx",
        module: "nimrod_lexer",
        lexers: &["lmNimrod"],
    },
    Port {
        original: "LexNix.cxx",
        module: "nix_lexer",
        lexers: &["lmNix"],
    },
    Port {
        original: "LexNsis.cxx",
        module: "nsis_lexer",
        lexers: &["lmNsis"],
    },
    Port {
        original: "LexOScript.cxx",
        module: "oscript_lexer",
        lexers: &["lmOScript"],
    },
    Port {
        original: "LexObjC.cxx",
        module: "objc_lexer",
        lexers: &["lmObjC"],
    },
    Port {
        original: "LexPB.cxx",
        module: "pb_lexer",
        lexers: &["lmPB"],
    },
    Port {
        original: "LexPascal.cxx",
        module: "pascal_lexer",
        lexers: &["lmPascal"],
    },
    Port {
        original: "LexPerl.cxx",
        module: "perl_lexer",
        lexers: &["lmPerl"],
    },
    Port {
        original: "LexPowerPro.cxx",
        module: "powerpro_lexer",
        lexers: &["lmPowerPro"],
    },
    Port {
        original: "LexProgress.cxx",
        module: "progress_lexer",
        lexers: &["lmProgress"],
    },
    Port {
        original: "LexRaku.cxx",
        module: "raku_lexer",
        lexers: &["lmRaku"],
    },
    Port {
        original: "LexRuby.cxx",
        module: "ruby_lexer",
        lexers: &["lmRuby"],
    },
    Port {
        original: "LexSQL.cxx",
        module: "sql_lexer",
        lexers: &["lmSQL"],
    },
    Port {
        original: "LexTADS3.cxx",
        module: "tads3_lexer",
        lexers: &["lmTADS3"],
    },
    Port {
        original: "LexTCMD.cxx",
        module: "tcmd_lexer",
        lexers: &["lmTCMD"],
    },
    Port {
        original: "LexTeX.cxx",
        module: "tex_lexer",
        lexers: &["lmTeX"],
    },
    Port {
        original: "LexTroff.cxx",
        module: "troff_lexer",
        lexers: &["lmTroff"],
    },
    Port {
        original: "LexTxt2tags.cxx",
        module: "txt2tags_lexer",
        lexers: &["lmTxt2tags"],
    },
    Port {
        original: "LexUser.cxx",
        module: "user_lexer",
        lexers: &["lmUserDefine"],
    },
    Port {
        original: "LexVHDL.cxx",
        module: "vhdl_lexer",
        lexers: &["lmVHDL"],
    },
    Port {
        original: "LexVerilog.cxx",
        module: "verilog_lexer",
        lexers: &["lmVerilog"],
    },
    Port {
        original: "LexVisualProlog.cxx",
        module: "visualprolog_lexer",
        lexers: &["lmVisualProlog"],
    },
    Port {
        original: "LexZig.cxx",
        module: "zig_lexer",
        lexers: &["lmZig"],
    },
];

pub fn generate(repository: &Path, manifest: &Path, output: &Path) {
    let mut modules = String::new();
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
            port.lexers.iter().all(|symbol| in_rust(symbol)),
            "{} has a catalogue module that is not in Rust",
            port.original
        );
    }
    fs::write(output.join("notex_ported_lexers.rs"), modules)
        .expect("write Rust lexer registrations");
}
