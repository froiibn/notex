//! The lexers that were ported one by one: upstream's examples and texts that were written
//! for the port, with random bytes and every way of styling a part of a text.

use super::*;
use std::cell::RefCell;

#[derive(Clone, Copy, Debug)]
enum Lexer {
    Diff,
    Make,
    Props,
    Yaml,
    Json,
    Toml,
    PowerShell,
    Registry,
    Cmake,
    Forth,
    R,
    Batch,
    Smalltalk,
    Inno,
    Kix,
    Null,
    Indent,
    Asn1,
    Sorcus,
    Maxima,
    Conf,
    Rust,
    Po,
    Spice,
    Crontab,
    Lot,
    Mmixal,
    Csound,
    EScript,
    Plm,
    Lout,
    Lisp,
    Eiffel,
    EiffelKeywords,
    BibTex,
    Bullant,
    Stata,
    Ave,
    Gap,
    Asy,
    Apdl,
    Sas,
    Avs,
    Gui4Cli,
    Dmis,
    Specman,
    Dmap,
    Pov,
    Opal,
    Sml,
    Sinex,
    Caml,
    Metapost,
    Rebol,
    Tal,
    Tacl,
    Sttxt,
    Vb,
    VbScript,
    Mssql,
    Cil,
    Ada,
    Scriptol,
    X12,
    Flagship,
    Tcl,
    A68k,
    Ps,
    Cpp,
    CppNoCase,
    Html,
    Xml,
    PhpScript,
    Python,
}

impl Lexer {
    /// The name that Lexilla's catalogue has for it.
    fn symbol(self) -> &'static str {
        match self {
            Self::Diff => "lmDiff",
            Self::Make => "lmMake",
            Self::Props => "lmProps",
            Self::Yaml => "lmYAML",
            Self::Json => "lmJSON",
            Self::Toml => "lmTOML",
            Self::PowerShell => "lmPowerShell",
            Self::Registry => "lmRegistry",
            Self::Cmake => "lmCmake",
            Self::Forth => "lmForth",
            Self::R => "lmR",
            Self::Batch => "lmBatch",
            Self::Smalltalk => "lmSmalltalk",
            Self::Inno => "lmInno",
            Self::Kix => "lmKix",
            Self::Null => "lmNull",
            Self::Indent => "lmIndent",
            Self::Asn1 => "lmAsn1",
            Self::Sorcus => "lmSorc",
            Self::Maxima => "lmMaxima",
            Self::Conf => "lmConf",
            Self::Rust => "lmRust",
            Self::Po => "lmPO",
            Self::Spice => "lmSpice",
            Self::Crontab => "lmNncrontab",
            Self::Lot => "lmLot",
            Self::Mmixal => "lmMMIXAL",
            Self::Csound => "lmCsound",
            Self::EScript => "lmESCRIPT",
            Self::Plm => "lmPLM",
            Self::Lout => "lmLout",
            Self::Lisp => "lmLISP",
            Self::Eiffel => "lmEiffel",
            Self::EiffelKeywords => "lmEiffelkw",
            Self::BibTex => "lmBibTeX",
            Self::Bullant => "lmBullant",
            Self::Stata => "lmStata",
            Self::Ave => "lmAVE",
            Self::Gap => "lmGAP",
            Self::Asy => "lmASY",
            Self::Apdl => "lmAPDL",
            Self::Sas => "lmSAS",
            Self::Avs => "lmAVS",
            Self::Gui4Cli => "lmGui4Cli",
            Self::Dmis => "lmDMIS",
            Self::Specman => "lmSpecman",
            Self::Dmap => "lmDMAP",
            Self::Pov => "lmPOV",
            Self::Opal => "lmOpal",
            Self::Sml => "lmSML",
            Self::Sinex => "lmSINEX",
            Self::Caml => "lmCaml",
            Self::Metapost => "lmMETAPOST",
            Self::Rebol => "lmREBOL",
            Self::Tal => "lmTAL",
            Self::Tacl => "lmTACL",
            Self::Sttxt => "lmSTTXT",
            Self::Vb => "lmVB",
            Self::VbScript => "lmVBScript",
            Self::Mssql => "lmMSSQL",
            Self::Cil => "lmCIL",
            Self::Ada => "lmAda",
            Self::Scriptol => "lmScriptol",
            Self::X12 => "lmX12",
            Self::Flagship => "lmFlagShip",
            Self::Tcl => "lmTCL",
            Self::A68k => "lmA68k",
            Self::Ps => "lmPS",
            Self::Cpp => "lmCPP",
            Self::CppNoCase => "lmCPPNoCase",
            Self::Html => "lmHTML",
            Self::Xml => "lmXML",
            Self::PhpScript => "lmPHPSCRIPT",
            Self::Python => "lmPython",
        }
    }

    /// Those that also set the fold level of the line after the last one.
    fn sets_following_line(self) -> bool {
        matches!(
            self,
            Self::Registry | Self::Avs | Self::Gui4Cli | Self::Dmap | Self::Pov | Self::Sinex | Self::Metapost | Self::Rebol
                | Self::Tal | Self::Tacl | Self::Sttxt | Self::Mssql | Self::Cil
        )
    }
}

/// Keywords and properties by lexer and option number: lines with the numbers and, below
/// them, `w` slot words, `p` property value and `s` base identifiers of a sub-style.
fn configure(handle: &Handle, lexer: Lexer, options: i32, log: &mut Digest) {
    let name = format!("{lexer:?}");
    let options = options.to_string();
    let mut found = false;
    for line in include_str!("setups.txt").lines() {
        if let Some(header) = line.strip_prefix('@') {
            if found {
                return;
            }
            let mut words = header.split(' ');
            found = words.next() == Some(&*name) && words.any(|word| word == options);
        } else if found {
            let mut fields = line.split('\t');
            let (kind, first, second) = (fields.next().unwrap(), fields.next().unwrap(), fields.next().unwrap());
            match kind {
                "w" => log.add(handle.words(first.parse().unwrap(), second)),
                "p" => {
                    log.add(handle.property(first, second));
                    handle.describe_property(first, log);
                }
                _ => log.add(handle.sub_style(first.parse().unwrap(), second)),
            }
        }
    }
    assert!(found, "{name} has no options {options}");
}

thread_local! {
    static RECORDED: RefCell<Option<Recorded>> = const { RefCell::new(None) };
}

/// Runs a test with its expectations.
fn recorded(name: &'static str, test: impl FnOnce()) {
    RECORDED.set(Some(Recorded::in_groups(name, 20)));
    test();
    RECORDED.take().unwrap().finish();
}

fn check(key: &str, log: &Digest) {
    RECORDED.with_borrow_mut(|recorded| {
        let recorded = recorded.as_mut().unwrap();
        recorded.check(&format!("{:05} {key}", recorded.scripts()), log);
    });
}

fn compare(lexer: Lexer, name: &str, text: &[u8], mode: Mode, options: i32) {
    let handle = Handle::new(lexer.symbol());
    let mut log = Digest::default();
    handle.describe(&mut log);
    configure(&handle, lexer, options, &mut log);
    let mut document = Text::new(text, lexer.sets_following_line());
    if matches!(lexer, Lexer::Null | Lexer::Indent) {
        document.styles[..text.len()].fill(9);
    }
    // Two cuts at which the original did not return, so that it gave no answer.
    let skip = |cut: usize| match (lexer, text.get(cut)) {
        (Lexer::Toml, Some(quote @ (b'\'' | b'"'))) => text.get(cut + 1) == Some(quote),
        (Lexer::PowerShell, Some(b' ' | b'\t')) => matches!(mode, Mode::Partial),
        _ => false,
    };
    const DEFINITION: &[u8] = b"#define EDITABLE ";
    let definition = matches!(lexer, Lexer::Cpp | Lexer::CppNoCase)
        .then(|| text.windows(DEFINITION.len()).position(|part| part == DEFINITION).map(|at| at + DEFINITION.len()))
        .flatten();
    run(&handle, &mut document, mode, &[1, 2, 7, 64, 4095, 4096, 4097], definition.or_else(|| editable(text)), &skip, &mut log);
    check(&format!("{lexer:?} {name} {mode:?} {options}"), &log);
}

fn compare_fixtures(lexer: Lexer, fixtures: &[(&str, &[u8])]) {
    for &(name, fixture) in fixtures {
        // The vendored JSON SciTE.properties disables escapes for *_0.json.
        let options = match lexer {
            Lexer::Json if name.ends_with("_0.json") => 2,
            Lexer::PowerShell => 2,
            Lexer::Batch
            | Lexer::Smalltalk
            | Lexer::Inno
            | Lexer::Kix
            | Lexer::Asn1
            | Lexer::Sorcus
            | Lexer::Maxima
            | Lexer::Conf
            | Lexer::Rust => 0,
            Lexer::R if name == "102Backticks.r" => 2,
            Lexer::Cmake if name == "Bug77_1.cmake" => 16,
            Lexer::Cmake => 0,
            Lexer::Sinex if name.contains("no_comment_fold") => 0,
            _ => 3,
        };
        for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
            compare(lexer, name, fixture, mode, options);
        }
        if matches!(
            lexer,
            Lexer::Cpp
                | Lexer::CppNoCase
                | Lexer::Html
                | Lexer::Xml
                | Lexer::PhpScript
                | Lexer::Python
        ) {
            compare(lexer, name, fixture, Mode::Edited, options);
        }
        let mut crlf = Vec::new();
        for &byte in fixture {
            if byte == b'\n' && crlf.last() != Some(&b'\r') {
                crlf.push(b'\r');
            }
            crlf.push(byte);
        }
        if crlf != fixture {
            for mode in [Mode::Whole, Mode::Lines] {
                compare(lexer, &format!("{name} with CRLF"), &crlf, mode, options);
            }
        }
    }

    let mixed: &[u8] = match lexer {
        Lexer::Ps => b"%%Title: fixture\r\n/Name { (some\n text) 16#FF <~xyz~> }\n",
        Lexer::A68k => b"label: move.l #123,d0 ; TODO \r\n  ext #$AB,%0101 << 3\n",
        Lexer::Tcl => include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/tcl/x.tcl")),
        Lexer::Flagship => b"PROCEDURE main\r\n local x := .t. .and. nil\n x := { ^2020-01-02 }\r\
             /* @param test */\n# include <stdio.h>\n# pragma begindump\n int c = 1;\n# pragma enddump\nreturn\n",
        Lexer::X12 => include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/x12/x.x12")),
        Lexer::Scriptol => b"class Demo\r\n  foo.bar = 1.5\n  x = 'quoted'\r\
            \"\"\"line\r\n  text\"\"\"\n  // comment\n  if x\n    print 12\n",
        Lexer::Ada => b"procedure Demo is\r\nbegin\n <<Again>>\r\
            Value := 16#ff#; bad := 2#2#; y := 1_000.1e-3;\r\n\
            letter := 'a'; z := \x27\x27\x27; a := Vec'Length; p := all'Access;\n\
            text := \"bad\n -- comment\n invalid__name \xff\0\n end Demo;\n",
        Lexer::Cil => b".assembly hello {}\r\n.method public static void main() cil managed {\n\
            IL_0000: ldstr \"quote\\\" value\"\r\n  Foo::member\n /* block\r comment */ ret\n}\n",
        Lexer::Mssql => b"begin\r\n select @@rowcount, @v int, [col] nvarchar, \"id\"\"2\"\n\
            /* outer\n /* inner */ after */\r exec sp_help N'quote''test';\nEND\n",
        Lexer::Vb | Lexer::VbScript => b"#If TEST Then\r\nDim key2$ As String\rPut #1, x\n\
            d = #2020-01-01# : s = \"x\"\"y\"C\n Rem comment\n",
        Lexer::Sttxt => b"FUNCTION_BLOCK sample\r\nVAR_INPUT\nvalue : INT := #16_AF;\rEND_VAR\n\
            IF value >= 1 THEN\n local := SIN(1.2e3); FB1(local);\r\nEND_IF\n\
            (* multi\r\n line *) // comment\n// grouped\n// comment\n{one}\r{two}\n\
            #1d2h3m4s invalid #abcdefgh\n a := 'abc$'end'; b := \"unterminated\r\n \xff\0\n",
        Lexer::Tal | Lexer::Tacl => b"?section one\r\nBEGIN BLOCK\nasm move r0, #1; end;\r\
            !* documentation ! -- comment\n{* block-like }== line\n\
            #builtin |label ^name $function nonreserved field.field @tag\n",
        Lexer::Rebol => b"A preface\r\nReBoL [Title: \"Demo\"]\n print [12x22 1.2.3 12-May-2020 12:22]\r\
            comment {one\r\n {nested} end} print \n {a {braced}\r\n string}\n\
            16#{00AA\r\nFF} \"quote^\" escape\" #\"q\" <xml> %file.r\r\
            f2 f3 f4 f5 f6 f7 f8 http://a a@b.com \xff\0\n",
        Lexer::Sinex => b"%=SNX 2.02\r\n+SOLUTION/ESTIMATE\r * comment\n* continued\r\n\
             12:345:56789 12:345:5678 -1.D+8 .2d-3 2e+ . -0. 0XFF\n\
             -SOLUTION/ESTIMATE\n%=ENDSNX",
        Lexer::Metapost => b"beginfig(1);\ndraw textext(\"example\");\nendfig;\n",
        Lexer::Sml | Lexer::Caml => b"val _ = map (fn x => x + 1) []\r\n\
            (*@rc outer\r (* nested\n *) after *)\r\n #123 #\"a\" #\"ab\"\n\
            datatype t = int\n val n = 0x42 + 1_2 + 1.0e-10\n val q = \"ab\\\"de\"\n",
        Lexer::Opal => b"FUN sample : Bool\r\n DEF sample == IF true THEN 42 ELSE false FI\n\
            /* block\r\n still block ***/\r -- line comment\n--not comment\r\n\
            {\t ( Nat ) [ String ] }\n DEF x = \"escaped \\\" quote\"; \"unterminated\r\n new\" \xff\0",
        Lexer::Pov => b"#declare A = sphere {\r\n texture { pigment { color rgb <1,2,3> } }\n}\n\
            # include \"scene.inc\"\r #wrong\n /* outer\r\n /* nested\n texture */\r still outer */\n\
            //{ start\n //} end\n First Second Third clock sin(.25e-2)\r\n \"unclosed\r\n\xff\0",
        Lexer::Dmap => b"IF a THEN\r\n c = sqrt(.23) + CUSTOM(-2.3e4)\nELSE IF b THEN\r\
            x = 'it''s'\nENDIF\nDO WHILE c > 0\n x = \"a\"\"b\"; y = matrix%value\r\n\
            $ line comment\nENDDO\r\n\xff\0",
        Lexer::Specman => b"header\r\n<'\r\nstruct packet {\n keep value == 0x12;\r\
            sequence body() is {\n Custom @event; //{ begin\r\n //} end\n --! note\r\
            path = 'top.signal'; n = $15;\n #  define FOO\r\n text = \"continued\\\ntext\";\n};\n'>\r\n\xff\0",
        Lexer::Dmis => b"IF(x>2)\r\n  FEAT(label)=POINT,CART,1,-2.3e+4\r  $$ comment\nENDIF\n\
            DO/label\r\n UNSUPPORTED/EXPERIMENTAL\n text='FEAT(abc)'\r\n FEAT(other)\nENDDO\n\xff\0",
        Lexer::Gui4Cli => b"GLOBAL demo\r\nXONLOAD\n TEXT \"some \\\" text\"; SAY 'done'\r\n\
            IF a >= b; SHOW foo\nENDIF\r XBUTTON action\n LABEL foo/*comment\r\n\
            more*/; SAY next\n // note\r\n SAY \xed\x95\x9c\n\xff\0",
        Lexer::Avs => b"function Custom(clip c) {\r\n /* outer\r  /* nested\n crop */\r\n still outer */\n\
            [* alternate\n [* inner *]\r\n *] # inline\n \"\"\"triple\r\n  text\"\"\"\n\
            return Trim(c,2,7).width;\r}\n a = FFVideoSource(\"file.avi\");\r\n\xff\0",
        Lexer::Sas => b"%MACRO m;\r\n  %do i=1 %to 3;\r data sample;\n  set sashelp.class;\r\n\
            x = .5a; y = %substr(s,1,2);\r\n* comment;\r /* block\n end */\r\n\
            // comment;\n  %end; run;\n%mend;\r\nlabel = \"a\nline\";\n\xff\0",
        Lexer::Apdl => b"/PREP7\r\n/TITLE,Sample\n!! comment\r\n*IF,a,eq,1e+3,then\n\
            *DO,i,1,10\nn,1,.5,sqrt(4)\n/Title,'example'\r\n*ENDDO\n*ENDIF\n\
            finish\n  ! last comment\r\n\0",
        Lexer::Asy => b"draw((0,0)--(1,1));\r\n  label(\"a\", (1,1));\r pair p = (0,0);\n\
            if (ok) {\r\n  currentpicture.drawline();\n} else {\n/* comment\r\n  tail */\n}\n\
            # \r\n @macro(2); // comment\n char = 'x';\n broken = \"unterminated\r\n\xff\0",
        Lexer::Gap => b"function(a)\r\n  local x; # comment\n  if true then\r\n\
            Print(\"a\\\"b\", 'c', 0\\\r\n12, 3x, 4\\r, a\\-b, $x, ~y);\r\n\
            fi;\r  return fail;\nend;\n  broken = \"unterminated\r\n\xff\0",
        Lexer::Ave => b"If av.Then\r\n  project = {list, View}\r  enum = #SOME_TYPE\n\
            ' comment\r\n  value = .25f + 0.125\n  text = \"quote\"\r\n\
            elseif x.Then\n  theme = theTheme\nend\n  broken = \"unterminated\r\n\xff\0",
        Lexer::Stata => b"* line note\r\nprogram run\r  double _rate = .25\n\
            display \"escaped \\$ value\"\r\nif x > 1 {\n  y = 3*2 // tail\r\n} else {\n\
            /* block\r\n   note */ byte \xea\xb0\x80\xec\x82\xac\n}\nend\n\xff\0",
        Lexer::Bullant => b"CLASS className\r\n  method run()\r  if x1 >= 10.5 \n\
            # note\r\n  @off multi\r\nline @on\n  text = \"a \\\" quote\"\r\n\
            character = '\\''\n  unclosed = \"oops\n end if end case\nEND;\n\xff\0",
        Lexer::BibTex => b"% lead\r\n@BOOK{key,\n  title = {{nested}\r word},\n  year = 2026,\n\
            note = \"a \\\" quote\",\r\n}\n\\@escaped\n@STRING(journal = \"\")\n\
            @odd{, raw = \xc5\x81 plain}\n\xc5\x80BOOK{test, year=2}\n\xff\0",
        Lexer::Eiffel | Lexer::EiffelKeywords => b"deferred class SAMPLE\r\nfeature\n\
            \t action\r\t do\n\t\t if count >= 2 then\n\t\t\t text := \"quote %\" escaped\"\r\
            \t\t\t char := '%'' -- escaped\n\t\t\t char := 'bad\r\n\t\t end\n\t end\nend\n\xff\0",
        Lexer::Lisp => b"(defun example (name)\r\n  (let ((x #x2A) (y #b101) (z #o17)))\r\
            #| multi\r\ncomment |#\n  (format t \"a\\\" b\" :tag #\\Space #\\() ; end\r\n\
            'symbol #+optional #'function *special* +value+ #16rF)\n\xff\0",
        Lexer::Lout => b"@Doc @Begin\r\n  def @Custom\r  { @Text {a} // b }\n\
            x def .25 a12 @Other \"a \\\"b\" # comment\r\n  \"broken\n@End\r\n\xff\0",
        Lexer::Plm => b"main: PROCEDURE;\r\n  Do while value <= 12A$F;\r  declare x$N byte;\n\
            /* comment on\r\n two lines */\n$control abc\n x := 'don''t';\r\n  end;\nEND;\n\xff\0",
        Lexer::EScript => b"Program main\r\n  var value := .7\rPrint(\"a \\\"b\")\n\
            if value > 0 \\\r\n  /* block\r\ncomment */ else if a.b\n\
            //{\r\n}//\n//# token\r\nendif\nendprogram\n\xff\0",
        Lexer::Csound => b"; setup\r\nsr = 44100\rksmps = 32\ninstr 1\n\
            \t aSignal oscili .25, 440 \\\r\n; continued\r\n\
            \t kGain = p4\nCustom @event $param\r\nendin\r\n\xff\0",
        Lexer::Mmixal => b"@i sample\r\n% comment\rMain ADD $1,$2,3\n\
            \tGET $0,rA\r\n LOC :Data_Segment\n BYTE \"quote\",'a',#FA12\r\n\
            1F 2ADDU (32)-5F\n\xff\0\n",
        Lexer::Lot => b"+ channel\r\n:limit\r\n  01 open\r\n\r\n*short\r\n\
            summary PASSED FAILED\r\nstandalone ABORTED\n\xff\0\r\n",
        Lexer::Crontab => b"#(task\r\nTime: 00 * * * *\nAction:\r\tBEEP\n\\ note\r\n\
            DELAY 150\r\nONCE OnceADay ALL\n\"word %PATH% value\"\r\n\
            <%TASK> <JScript> # tail\n)#\n\xff\0\n",
        Lexer::Spice => b"* startup\r\n.tran 1.2E+6 12e-4\n.param TEMP=23\r\
            Vin a 0 PULSE(0 1 2ns 3ns 4ns)\n\t*~ comment\r\n\
            ALL all sin EXP #20 11..30 2.\n&x |* inside\r\n\xff\0",
        Lexer::Po => b"# translator\r\n#, format, fuzzy\r#. extracted\n#: main.rs:8\n\
            msgctxt \"context\"\r\nmsgid \"original\"\nmsgid_plural \"originals\"\r\
            msgstr[0] \"unicode \xf0\x9f\x8c\xb1\"\n\"continue\"\r\nmsgstr[1] \"unterminated\r\n\
            \t  \r\n\x0bmsgid_extra \"escaped \\\"quoted\\\" text\"\n\xff\0",
        Lexer::Rust => b"#!/bin/rust\r\nfn main() {\n    let raw = r###\"hi\r\nworld\"###;\n}\n\
            r#type r#self r#crate r#Self 0x12u128 0b__2 1e-2f64 2..3 1.method()\r\n\
            /// documentation\n/* outer\n/*! nested */ end */\r//{\n} else {\n//}\n\
            b\"latin\\xff\" cr##\"c\"\n\"## c\"\\u{1F980}\" b'\xff' '\\x07' '\\u{1234567}' 'a '\xc3\xa9' \"\\q\"\xff\0",
        Lexer::Conf => b"# comment\r\nListen 127.0.0.1:9001\rDocumentRoot /www\n\
            Options On followSymlinks\r\nServerName example.com.\n\
            dir \"c:\\files\\\"x\"\r\nnext=.ext_$*/foo\nunclosed \"text\r\ncontinued \xff\0",
        Lexer::Maxima => b"/* comment\r\nplus */ if q then foo(x)$\n\
            1e-6 2f+7 3g-1 4b+9 25. alpha\n\"x\\\"y\\\\z\" 'f(x)\r\n\
            \xce\xb2(\xce\xb8) alpha\t\x0b(x) 39\x0c99\xff\0",
        Lexer::Sorcus => b"MODE=10\r\nCHANNEL M7 17\rON; ignored\n\
            on OFF READ SAME\r\nMODE=\"closed\"PARAMETER\n\
            \"unclosed\r\nnext = 23\n\"x\"'comment\nM17 34 m7 M_7 \xff\0",
        Lexer::Asn1 => b"Example DEFINITIONS ::= BEGIN\r\n-- comment\rDESCRIPTION \"multi\nline\"\
            \x20 identifier\nsample OBJECT IDENTIFIER ::= { parent 6 01 leaf(2) }\n\
            trap ::= 12\r\nSYNTAX INTEGER { current(1), obsolete(2) }\n\
            digits -12 +3 word2 hyphen-name \xff\0\r\nEND",
        Lexer::Kix => b"; line comment\r\nIF Exist($name)\r/* block\ncomment */\n\
            $r\xffaw = &12 + .45 - 69\r\n@USERID @unknown @DATE\n\
            $name = 'single' + \"double\"\r\nSELECT @ERROR\nCASE Len($abc)\0\nENDSELECT",
        Lexer::Inno => b"  ; comment\r\n #DeFiNe test\r\n[Setup]\nAppName    = abc{app}\n\
            [Files]\rSource: a; DestDir : b\n[Messages]\r\nMyMsg=\"none\" {cm:a}\n\
            [CustomMessages]\n[Code]\r\nfunction Run(): Boolean;\n{ multiline\r\n comment }\rbegin\n\
            (* round\r\ncomment *)\n// slash\r\nend;\n[Registry]\n[Setup]\ncustomword: MyValue \xff\0",
        Lexer::Smalltalk => b"\"comment\r\nbody\"\n'quoted ''string\rand newline'\r\n\
            self super nil true false OtherName do: isNil ifTrue: SomeGlobal:\r\n\
            #() #<+> #foo:bar: #'quoted ''symbol' ^16r-AB.5 36rZ.d2 1.23s4 -1.2d-3 2q+8\n\
            2147483648rXYZ 9223372036854775808rABC 18446744073709551616rXYZ\r\n\
            $a $\xf0\x9f\x8c\xb1 $ \xff\0",
        Lexer::Batch => b":: heading\r\n :label \tcomment\rE:\\\r\n@echo:here|more\n\
            set x=1 ^\r\n goto example\ncall :target\rif exist Path\\file.exe sample.cmd\n\
            echo ^| !path! %1x %* %%a %~dp0 %~notvalid %%~fx %%~ %% %%/ %PATH%and %!% !bang!x\r\n\
            start /min sample.cmd\n.\\sample.exe\r\n  \xff\0",
        Lexer::Json => b"{\r\n  \"@context\": \"https://example.test\",\r  \"escape\": \"\\u00DF\\q\",\n\
            \x20 \"text\": \"\xf0\x9f\x98\x80\0\xff\xe2\x82\", // comment\r\n\r  \"array\": [true, null, 3.14],\n\
            \x20 \"long\": \"",
        Lexer::Toml => b"# comment\r[table]\n[[items]]\r\nk = \"\"\"a\"\"\"\"\"\n\
            quoted = '''example'''''\nnumber = 1987-07-05T17:45:00.123-07:00\n\
            values = [true, nan, 0o755, { inline = \"\xff\xe2\x82\" }]\r\nlong = \"",
        Lexer::PowerShell => b"#region heading\r\nif ($x -eq 1E-2) { Write-Host \"text\" }\n\
            else { cat 7z }\r#endregion\n<#\r\n .Synopsis doc\n .Unknown not-doc\n#>\r\n\
            @\"\n here literal\r\n\"@\n Write-Host \"\xff\xe2\x82\"\r\n<#\n  ",
        Lexer::Registry => b"Windows Registry Editor Version 5.00\r\n\r\n[HKEY_CURRENT_USER\\Software\\notex]\r\n\
            \"Name\"=\"test \\\"quoted\\\"\"\n\"Hex\"=hex(2):01,02,\\\r\n  03,04\n\
            @=dword:00000001\r\n; note\r[HKEY_CLASSES_ROOT\\CLSID\\{12345678-1234-1234-1234-123456789abc}]\n",
        Lexer::Cmake => b"cmake_minimum_required(VERSION 3.22)\r\nproject(Example)\rset(PATH \x24{ONE_TWO})\n\
            IF(APPLE)\n  set(X 1)\nELSEIF(MSVC90)\r\n  message(\"b\")\nELSE()\n  set(X 2)\nENDIF()\n\
            if(C)\nelse()\nendif()\nmessage(\"\xff\xe2\x82",
        Lexer::R => b"if (x) {\r\n  abbreviate(\"\\u{1234}\\377\")\n} else {\r  acme(0xFFp-2i)\n}\n\
            y <- r\"---(raw\r\nbody)---\"\nR'--[literal\rbody]--'\n\x60backtick\x60 %in% 2\n\
            broken %infix\nraw <- r\"---(\xff\xe2\x82",
        Lexer::Yaml => {
            b"---\r\n# title\r# next\nroot:\n  enabled: true # note\n\
            \x20 quoted: \"a: # b\"\n  alias: *link\n  count: -1.2, 3\n  block: >+ # comment\n\
            \x20   body\r\n\n    continued\n  bad: |2\n\tbad indent\n...\nraw: v\0new\nlong: "
        }
        _ => {
            b"  ; comment\r\n[a]\r[b]\nifdef X\r\ninclude x\nx := $(v)\n\
            \t@echo $(x) # shell\r\n@@ hunk\n--- 12\0/path\r\n+++ new\n+- patched\n\xff\xfe:value"
        }
    };
    let mut long = vec![b' '; 4095];
    long.extend_from_slice(b"\r\n");
    long.extend_from_slice(mixed);
    long.extend(std::iter::repeat_n(b'k', 12_311));
    long.extend_from_slice(match lexer {
        Lexer::Json => b"\",\r\n  \"end\": false\r\n}\n",
        Lexer::Toml => b"\"\r\n",
        Lexer::PowerShell => b"\r\n#>\r\n",
        Lexer::Cmake => b"\")\r\n",
        Lexer::Registry => b"\n",
        Lexer::R => b"\n)---\"\r\n",
        _ => b"=$(a$(b))\r\n",
    });
    let options: &[i32] = match lexer {
        Lexer::Json => &[0, 1, 2, 3, 4, 8, 11],
        Lexer::PowerShell => &[0, 1, 2, 3, 4, 8, 16, 17, 18, 19],
        Lexer::Cmake => &[0, 4, 8, 16, 24],
        Lexer::Forth => &[0, 4, 8],
        Lexer::R => &[0, 1, 2, 3, 4, 8, 16, 17, 18, 19],
        _ => &[0, 1, 2, 3, 4],
    };
    for &options in options {
        compare(lexer, "empty", b"", Mode::Whole, options);
        compare(
            lexer,
            "mixed EOL and raw bytes",
            mixed,
            Mode::Lines,
            options,
        );
        compare(
            lexer,
            "long line and split CRLF",
            &long,
            Mode::Partial,
            options,
        );
    }

    // Repeatable coverage of partial styling and odd input bytes.
    let mut random = 0x22_ad99_u32;
    let mut next = || {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (random >> 16) as usize
    };
    let alphabet: &[u8] = if matches!(lexer, Lexer::Apdl) {
        b"\n\r \t\x0b#;![]@:=+-()$xY0"
    } else {
        b"\n\r \t\x0b#;![]@:=+-()$xY0\xff"
    };
    for case in 0..128 {
        let input: Vec<u8> = (0..next() % 600)
            .map(|_| {
                if next() % 4 == 0 {
                    let byte = next() as u8;
                    // The original APDL fold table is indexed by a signed
                    // char. Keep its reference comparison in the ASCII range.
                    if matches!(lexer, Lexer::Apdl) {
                        byte & 0x7f
                    } else {
                        byte
                    }
                } else {
                    alphabet[next() % alphabet.len()]
                }
            })
            .collect();
        compare(
            lexer,
            &format!("random case {case}"),
            &input,
            Mode::Partial,
            case % 5,
        );
    }
}

#[test]
fn diff_as_recorded() {
    recorded("lexer_diff", || {
        compare_fixtures(
            Lexer::Diff,
            &[
                (
                    "AllStyles.diff",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/diff/AllStyles.diff")),
                ),
                (
                    "LongLine.diff",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/diff/LongLine.diff")),
                ),
            ],
        );
    });
}

#[test]
fn make_as_recorded() {
    recorded("lexer_make", || {
        compare_fixtures(
            Lexer::Make,
            &[
                (
                    "x.mak",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/makefile/x.mak")),
                ),
                (
                    "40Comment.mak",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/makefile/40Comment.mak")),
                ),
                (
                    "longline.mak",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/makefile/longline.mak")),
                ),
            ],
        );
    });
}

#[test]
fn json_as_recorded() {
    recorded("lexer_json", || {
        compare_fixtures(
            Lexer::Json,
            &[
                (
                    "AllStyles.json",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/json/AllStyles.json")),
                ),
                (
                    "embedded_0.json",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/json/embedded_0.json")),
                ),
                (
                    "embedded_1.json",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/json/embedded_1.json")),
                ),
                (
                    "processed_0.json",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/json/processed_0.json")),
                ),
                (
                    "processed_esc_0.json",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/json/processed_esc_0.json")),
                ),
                (
                    "processed_esc_1.json",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/json/processed_esc_1.json")),
                ),
            ],
        );
    });
}

#[test]
fn properties_as_recorded() {
    recorded("lexer_properties", || {
        compare_fixtures(
            Lexer::Props,
            &[
                (
                    "Issue96Folding.props",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/props/Issue96Folding.props")),
                ),
                (
                    "example.session",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/props/example.session")),
                ),
            ],
        );
    });
}

#[test]
fn yaml_as_recorded() {
    recorded("lexer_yaml", || {
        compare_fixtures(
            Lexer::Yaml,
            &[
                (
                    "x.yaml",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/yaml/x.yaml")),
                ),
                (
                    "longline.yaml",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/yaml/longline.yaml")),
                ),
                (
                    "326-textOverEmpty.yaml",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/yaml/326-textOverEmpty.yaml")),
                ),
            ],
        );
    });
}

#[test]
fn toml_as_recorded() {
    recorded("lexer_toml", || {
        compare_fixtures(
            Lexer::Toml,
            &[(
                "AllStyles.toml",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/toml/AllStyles.toml")),
            )],
        );
    });
}

#[test]
fn powershell_as_recorded() {
    recorded("lexer_powershell", || {
        compare_fixtures(
            Lexer::PowerShell,
            &[
                (
                    "AllStyles.ps1",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/powershell/AllStyles.ps1")),
                ),
                (
                    "CharacterTruncation.ps1",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/powershell/CharacterTruncation.ps1")),
                ),
                (
                    "NumericLiterals.ps1",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/powershell/NumericLiterals.ps1")),
                ),
                (
                    "Pull92.ps1",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/powershell/Pull92.ps1")),
                ),
                (
                    "Pull99Comment.ps1",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/powershell/Pull99Comment.ps1")),
                ),
            ],
        );
    });
}

#[test]
fn registry_as_recorded() {
    recorded("lexer_registry", || {
        compare_fixtures(
            Lexer::Registry,
            &[
                (
                    "registry sections and continued values",
                    b"Windows Registry Editor Version 5.00\r\n\r\n[HKEY_CURRENT_USER\\Software\\notex]\n\
                      \"Name\"=\"test %1 %*\"\r\n\"Hex\"=hex(2):01,02,\\\r\n  03,04\n@=dword:00000001\r\n",
                ),
                (
                    "removed and malformed registry entries",
                    b"[-HKEY_CURRENT_USER\\Software\\notex]\n\"Removed\"=-\r\"bad\"=\"\xe2\x82\xff\"",
                ),
            ],
        );
    });
}

#[test]
fn cmake_as_recorded() {
    recorded("lexer_cmake", || {
        compare_fixtures(
            Lexer::Cmake,
            &[
                (
                    "Bug77_0.cmake",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/cmake/Bug77_0.cmake")),
                ),
                (
                    "Bug77_1.cmake",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/cmake/Bug77_1.cmake")),
                ),
                (
                    "388_overread.cmake",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/cmake/388_overread.cmake")),
                ),
            ],
        );
    });
}

#[test]
fn forth_as_recorded() {
    recorded("lexer_forth", || {
        compare_fixtures(
            Lexer::Forth,
            &[
                (
                    "AllStyles.forth",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/forth/AllStyles.forth")),
                ),
                (
                    "Issue351.forth",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/forth/Issue351.forth")),
                ),
            ],
        );
    });
}

#[test]
fn r_as_recorded() {
    recorded("lexer_r", || {
        compare_fixtures(
            Lexer::R,
            &[
                (
                    "AllStyles.r",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/r/AllStyles.r")),
                ),
                (
                    "102Backticks.r",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/r/102Backticks.r")),
                ),
            ],
        );
    });
}

#[test]
fn batch_as_recorded() {
    recorded("lexer_batch", || {
        compare_fixtures(
            Lexer::Batch,
            &[
                (
                    "x.bat",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/batch/x.bat")),
                ),
                (
                    "Issue115.bat",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/batch/Issue115.bat")),
                ),
                (
                    "Issue222.bat",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/batch/Issue222.bat")),
                ),
            ],
        );
    });
}

#[test]
fn smalltalk_as_recorded() {
    recorded("lexer_smalltalk", || {
        compare_fixtures(
            Lexer::Smalltalk,
            &[(
                "ClassificationTable.st",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/smalltalk/ClassificationTable.st")),
            )],
        );
    });
}

#[test]
fn inno_as_recorded() {
    recorded("lexer_inno", || {
        compare_fixtures(
            Lexer::Inno,
            &[(
                "x.iss",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/inno/x.iss")),
            )],
        );
    });
}

#[test]
fn kix_as_recorded() {
    recorded("lexer_kix", || {
        compare_fixtures(
            Lexer::Kix,
            &[(
                "login.kix",
                b"; login script\nIF Len(@USERID) > 0\n\
                    \x20 $path = 'home' + @USERID\n\
                    \x20 /* comment over\n\
                    \x20 multiple lines */\n\
                    \x20 IF Exist($path)\n\
                    \x20   $stamp = @DATE\n\
                    \x20 ENDIF\nENDIF\n",
            )],
        );
    });
}

#[test]
fn plain_lexers_as_recorded() {
    recorded("lexer_plain_lexers", || {
        let fixture = b"root\r\n\tchild\r\n\t  nested\n \t\nline\rfollowing\xff\0\r  end";
        for lexer in [Lexer::Null, Lexer::Indent] {
            for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
                for options in [0, 4] {
                    compare(lexer, "plain document", fixture, mode, options);
                }
            }
        }
        compare(Lexer::Null, "empty document", b"", Mode::Whole, 0);
    });
}

#[test]
fn asn1_as_recorded() {
    recorded("lexer_asn1", || {
        compare_fixtures(
            Lexer::Asn1,
            &[(
                "sample.mib",
                b"SAMPLE-MIB DEFINITIONS ::= BEGIN\n\
                    IMPORTS OBJECT IDENTIFIER FROM SNMPv2-SMI;\n\
                    sample OBJECT IDENTIFIER ::= { enterprises 9000 }\n\
                    child OBJECT-TYPE\n\
                    \x20 SYNTAX INTEGER\n\
                    \x20 STATUS current\n\
                    \x20 DESCRIPTION \"An example\"\n\
                    \x20 ::= { sample 1 }\nEND\n",
            )],
        );
    });
}

#[test]
fn sorcus_as_recorded() {
    recorded("lexer_sorcus", || {
        compare_fixtures(
            Lexer::Sorcus,
            &[(
                "installation",
                b"; hardware setup\nMODE=ON\nCHANNEL=M7\nREAD=32\n",
            )],
        );
    });
}

#[test]
fn maxima_as_recorded() {
    recorded("lexer_maxima", || {
        compare_fixtures(
            Lexer::Maxima,
            &[(
                "example.mac",
                b"/* setup */\nfor i thru 4 do print(i)$\nplot2d(sin(x), [x,0,2*%pi]);\n",
            )],
        );
    });
}

#[test]
fn conf_as_recorded() {
    recorded("lexer_conf", || {
        compare_fixtures(Lexer::Conf, &[("httpd.conf", b"ServerName example.local\nListen 127.0.0.1:8080\nDocumentRoot \"C:/serve\"\nOptions FollowSymlinks\n")]);
    });
}

#[test]
fn rust_source_lexer_as_recorded() {
    recorded("lexer_rust_source_lexer", || {
        compare_fixtures(Lexer::Rust, &[("example.rs", b"#![allow(dead_code)]\nfn main() {\n    let value = 0xffusize;\n    let text = r##\"embedded #\"##;\n    println!(\"{text} {value}\");\n}\n")]);
    });
}

#[test]
fn gettext_po_as_recorded() {
    recorded("lexer_gettext_po", || {
        compare_fixtures(
            Lexer::Po,
            &[(
                "messages.po",
                b"# translator comment\n# a second comment\n#, fuzzy, c-format\n\
                    msgctxt \"message\"\nmsgid \"one result\"\nmsgid_plural \"many results\"\n\
                    msgstr[0] \"one translation\"\nmsgstr[1] \"many translations\"\n\n\
                    \x20\x20msgid \"\"\n\"wrapped \"\n\"original text\"\nmsgstr \"\"\n\
                    \"wrapped translation\"\n",
            )],
        );
    });
}

#[test]
fn spice_as_recorded() {
    recorded("lexer_spice", || {
        compare_fixtures(
            Lexer::Spice,
            &[
                (
                    "netlist.cir",
                    b"* RC filter\nVin in 0 SIN(0 1 2k)\nR1 in out 4.7k\n\
                        C1 out 0 50n\n.tran 10u 5m\n.param temp=20\n.end\n",
                ),
                (
                    "mixed line endings and punctuation",
                    b".AC DEC 1e-3 2E+6 1..2\r\n  * inline *~ ignore\rALL + COS(x)\n\
                        .PARAM \xc3\xa9=1\x0b#abc/2\n.end",
                ),
            ],
        );
    });
}

#[test]
fn crontab_as_recorded() {
    recorded("lexer_crontab", || {
        compare_fixtures(
            Lexer::Crontab,
            &[(
                "schedule.tab",
                b"#(morning\nTime: 0 6 * * *\nAction:\n\tBEEP\n\
                    \tDELAY 12\n\t\"home is %USERPROFILE%\"\nOnceADay\n)#\n",
            )],
        );
    });
}

#[test]
fn mpt_lot_as_recorded() {
    recorded("lexer_mpt_lot", || {
        compare_fixtures(
            Lexer::Lot,
            &[(
                "results.lot",
                b"+ pins\r\n: test range\r\n  pin1 result\r\n* fail pin2\r\n\
                    | group\r\n---\r\nABORTED\r\n  \r\nFAILED",
            )],
        );
    });
}

#[test]
fn mmixal_as_recorded() {
    recorded("lexer_mmixal", || {
        compare_fixtures(
            Lexer::Mmixal,
            &[(
                "sample.mms",
                b"@i sample\n% comment\nMain ADD $1,$2,3\n GET $0,rA\n LOC Data_Segment\n\
                    Test TRAP 0,Fputs,0\n BYTE \"unfinished\n BYTE 'unterminated",
            )],
        );
    });
}

#[test]
fn csound_as_recorded() {
    recorded("lexer_csound", || {
        compare_fixtures(
            Lexer::Csound,
            &[(
                "instrument.orc",
                b"; orchestra\nsr = 44100\ninstr 1\n aSignal oscili 0.2, 440\n\
                    kGain = p4\n out aSignal\nendin\n",
            )],
        );
    });
}

#[test]
fn escript_as_recorded() {
    recorded("lexer_escript", || {
        compare_fixtures(
            Lexer::EScript,
            &[(
                "example.src",
                b"Program Example()\n  var myValue := 1.5;\n  print(\"text\"); // comment\n\
                    endprogram\n",
            )],
        );
    });
}

#[test]
fn plm_as_recorded() {
    recorded("lexer_plm", || {
        compare_fixtures(
            Lexer::Plm,
            &[
                (
                    "example.plm",
                    b"INIT: PROCEDURE;\n DECLARE X BYTE;\n DO;\n X = 'A''B';\n END;\n END;\n",
                ),
                (
                    "directives.plm",
                    b"$TITLE('Fixture')\r\n/* note */\r\nvalue := 2$3AF;\n",
                ),
            ],
        );
    });
}

#[test]
fn lout_as_recorded() {
    recorded("lexer_lout", || {
        compare_fixtures(
            Lexer::Lout,
            &[(
                "document.lt",
                b"@Include {doc}\n@Doc @Begin\n  def @Custom\n  @Text { value | 1.4 }\n@End\n",
            )],
        );
    });
}

#[test]
fn lisp_as_recorded() {
    recorded("lexer_lisp", || {
        compare_fixtures(
            Lexer::Lisp,
            &[(
                "document.lsp",
                b"(defun hello (name)\n  (format t \"hi ~A\" name)\n  (loop for n collect n))\n",
            )],
        );
    });
}

#[test]
fn eiffel_variants_as_recorded() {
    recorded("lexer_eiffel_variants", || {
        let input = b"class SAMPLE\nfeature\n    run\n    do\n        -- note\n        if True then\n            x := .25\n        end\n    end\nend\n";
        compare_fixtures(Lexer::Eiffel, &[("sample.e", input)]);
        compare_fixtures(Lexer::EiffelKeywords, &[("sample.e", input)]);
    });
}

#[test]
fn bibtex_as_recorded() {
    recorded("lexer_bibtex", || {
        compare_fixtures(
            Lexer::BibTex,
            &[("refs.bib", b"@article{label,\n  title = {A {Title}},\n  year = 2025\n}\n\n@string{journal = \"Example\"}\n")],
        );
    });
}

#[test]
fn bullant_as_recorded() {
    recorded("lexer_bullant", || {
        compare_fixtures(
            Lexer::Bullant,
            &[(
                "sample.ant",
                b"class Item;\n  method run;\n  # note\n  value = 1.2\n  end method;\nend class;\n",
            )],
        );
    });
}

#[test]
fn stata_as_recorded() {
    recorded("lexer_stata", || {
        compare_fixtures(
            Lexer::Stata,
            &[(
                "sample.do",
                b"* note\nprogram sample\n  double value = .25\n  display \"test\"\nend\n",
            )],
        );
    });
}

#[test]
fn avenue_as_recorded() {
    recorded("lexer_avenue", || {
        compare_fixtures(
            Lexer::Ave,
            &[(
                "sample.ave",
                b"if test then\n  av = Project.FindDoc(\"Main\")\n  types = #ACTIVE_VIEW\nend\n",
            )],
        );
    });
}

#[test]
fn gap_as_recorded() {
    recorded("lexer_gap", || {
        compare_fixtures(
            Lexer::Gap,
            &[(
                "sample.g",
                b"x := function(a)\n  if a then\n    return Print(a);\n  fi;\nend;\n",
            )],
        );
    });
}

#[test]
fn asymptote_as_recorded() {
    recorded("lexer_asymptote", || {
        compare_fixtures(
            Lexer::Asy,
            &[(
                "sample.asy",
                b"import graph;\ndraw((0,0)--(2,3));\n  label(\"p\", (1,2));\npair q;\n",
            )],
        );
    });
}

#[test]
fn apdl_as_recorded() {
    recorded("lexer_apdl", || {
        compare_fixtures(
            Lexer::Apdl,
            &[(
                "sample.mac",
                b"/prep7\n*do,i,1,9\n  n,i,sqrt(9),all\n*enddo\nfinish\n",
            )],
        );
    });
}

#[test]
fn sas_as_recorded() {
    recorded("lexer_sas", || {
        compare_fixtures(
            Lexer::Sas,
            &[(
                "sample.sas",
                b"data sample;\n  set sashelp.class;\n  value = %eval(3 + 4);\nrun;\n",
            )],
        );
    });
}

#[test]
fn avisynth_as_recorded() {
    recorded("lexer_avisynth", || {
        compare_fixtures(
            Lexer::Avs,
            &[(
                "sample.avs",
                b"function Custom(clip c) {\n  return Trim(c,2,7).width;\n}\n",
            )],
        );
    });
}

#[test]
fn gui4cli_as_recorded() {
    recorded("lexer_gui4cli", || {
        compare_fixtures(
            Lexer::Gui4Cli,
            &[(
                "sample.gui",
                b"GLOBAL demo\nXONLOAD\n  TEXT 'hello'; SAY 'ok'\n  IF x >= y\n  ENDIF\n",
            )],
        );
    });
}

#[test]
fn dmis_as_recorded() {
    recorded("lexer_dmis", || {
        compare_fixtures(
            Lexer::Dmis,
            &[(
                "sample.dmi",
                b"IF(x>2)\n  FEAT(label)=POINT,CART,1,-2.3e+4\nENDIF\n",
            )],
        );
    });
}

#[test]
fn specman_as_recorded() {
    recorded("lexer_specman", || {
        compare_fixtures(
            Lexer::Specman,
            &[(
                "sample.e",
                b"<'\nstruct packet {\n  keep value == 0x12;\n};\n'>\n",
            )],
        );
    });
}

#[test]
fn dmap_as_recorded() {
    recorded("lexer_dmap", || {
        compare_fixtures(
            Lexer::Dmap,
            &[(
                "sample.dmap",
                b"IF a THEN\n  c = sqrt(.23)\nELSE IF b THEN\n  c = 2\nENDIF\n",
            )],
        );
    });
}

#[test]
fn pov_ray_as_recorded() {
    recorded("lexer_pov_ray", || {
        let mut long_string = vec![b'"'];
        long_string.extend([b'a'; 257]);
        long_string.extend_from_slice(b"overflow\"\r\n");
        compare_fixtures(
            Lexer::Pov,
            &[
                (
                    "scene.pov",
                    b"#declare A = sphere {\n  pigment { color rgb <1,0,0> }\n}\n",
                ),
                ("long.pov", &long_string),
            ],
        );
    });
}

#[test]
fn opal_as_recorded() {
    recorded("lexer_opal", || {
        compare_fixtures(
            Lexer::Opal,
            &[(
                "sample.opal",
                b"FUN sample : Bool\nDEF sample == IF true THEN 42 ELSE false FI\n",
            )],
        );
    });
}

#[test]
fn sml_as_recorded() {
    recorded("lexer_sml", || {
        compare_fixtures(
            Lexer::Sml,
            &[(
                "example.sml",
                b"val _ = map (fn x => x + 1) []\n(*@rc outer (* nested *) after *)\n",
            )],
        );
    });
}

#[test]
fn sinex_as_recorded() {
    recorded("lexer_sinex", || {
        compare_fixtures(
            Lexer::Sinex,
            &[
                (
                    "AllStyles_no_comment_fold.snx",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/sinex/AllStyles_no_comment_fold.snx")),
                ),
                (
                    "AllStyles_comment_fold.snx",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/sinex/AllStyles_comment_fold.snx")),
                ),
            ],
        );
    });
}

#[test]
fn caml_as_recorded() {
    recorded("lexer_caml", || {
        let vendor = include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/caml/AllStyles.ml"));
        let dialects = b"let number = 0b101 + 0o77 + 0xFF\nlet c = 'q'\n\
            val word = 0wxAB + 1.2e~5\nval c = #\"a\\ \r\n \\b\"\n\
            (*@rc outer (* nested *) after *)\n";
        for options in 0..8 {
            for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
                compare(Lexer::Caml, "AllStyles.ml", vendor, mode, options);
                compare(Lexer::Caml, "OCaml and SML", dialects, mode, options);
            }
        }
    });
}

#[test]
fn metapost_as_recorded() {
    recorded("lexer_metapost", || {
        let headers = [
            "",
            "% interface=none",
            "% interface=mp",
            "% interface=metafun",
            "%D \\module",
        ];
        for header in headers {
            for ending in ["\r\n", "\n", "\r"] {
                let mut text = [
                    header,
                    "beginfig(1); draw textext(\"sample\");",
                    "if known x: draw btex $xyz$ etex else: x := 1 fi;",
                    "% draw known x: meta % textext",
                    "def starts_underscore(expr t) = enddef;",
                    "endfig;",
                ]
                .join(ending);
                text.push_str(ending);
                for options in 0..16 {
                    for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
                        compare(
                            Lexer::Metapost,
                            "MetaPost interface",
                            text.as_bytes(),
                            mode,
                            options,
                        );
                    }
                }
            }
        }
    });
}

#[test]
fn rebol_as_recorded() {
    recorded("lexer_rebol", || {
        compare_fixtures(
            Lexer::Rebol,
            &[(
                "sample.r",
                b"Rebol []\nprint [\n  comment { a { b }\n   c }\n 16#{AABB} f8 \n]\n",
            )],
        );
    });
}

#[test]
fn tal_and_tacl_as_recorded() {
    recorded("lexer_tal_and_tacl", || {
        let lines = [
            "?section one",
            "BEGIN BLOCK",
            "asm move r0, #1; end;",
            "!* documentation ! -- comment",
            "{* block-like }== line",
            "COMMENT annotation",
            "[ #builtin |label ^name $function nonreserved field.field @tag",
            "?command {$ region}\\",
            "command \"string\" 20.2",
            "END BLOCK ]",
        ];
        for lexer in [Lexer::Tal, Lexer::Tacl] {
            for ending in ["\r\n", "\n", "\r"] {
                let text = lines.join(ending);
                for options in 0..8 {
                    for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
                        compare(
                            lexer,
                            "TAL/TACL mixed syntax",
                            text.as_bytes(),
                            mode,
                            options,
                        );
                    }
                }
            }
        }
    });
}

#[test]
fn structured_text_as_recorded() {
    recorded("lexer_structured_text", || {
        compare_fixtures(
            Lexer::Sttxt,
            &[("sample.st", b"FUNCTION_BLOCK demo\nVAR_INPUT\n x : INT;\nEND_VAR\nIF x >= 1 THEN\n x := SIN(x);\nEND_IF\nEND_FUNCTION_BLOCK\n")],
        );
    });
}

#[test]
fn vb_and_vbscript_as_recorded() {
    recorded("lexer_vb_and_vbscript", || {
        for (lexer, name, text) in [
            (
                Lexer::Vb,
                "AllStyles.vb",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/vb/AllStyles.vb")).as_slice(),
            ),
            (
                Lexer::VbScript,
                "AllStyles.vbs",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/vb/AllStyles.vbs")).as_slice(),
            ),
            (
                Lexer::Vb,
                "x.vb",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/vb/x.vb")).as_slice(),
            ),
        ] {
            for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
                for options in 0..4 {
                    compare(lexer, name, text, mode, options);
                }
            }
        }
    });
}

#[test]
fn mssql_as_recorded() {
    recorded("lexer_mssql", || {
        let fixtures: &[(&str, &[u8])] = &[
            (
                "AllStyles.tsql",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/mssql/AllStyles.tsql")),
            ),
            (
                "Issue87.tsql",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/mssql/Issue87.tsql")),
            ),
            (
                "Issue90.tsql",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/mssql/Issue90.tsql")),
            ),
            (
                "Various.tsql",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/mssql/Various.tsql")),
            ),
        ];
        for &(name, text) in fixtures {
            for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
                for options in 0..8 {
                    compare(Lexer::Mssql, name, text, mode, options);
                }
            }
        }
    });
}

#[test]
fn cil_as_recorded() {
    recorded("lexer_cil", || {
        let lines = [
            ".assembly hello {}",
            ".method public static void main() cil managed {",
            " IL_0000: ldstr \"hello\"",
            " 1bad: ldarg.0",
            " call void [mscorlib]System.Console::WriteLine(string)",
            " /* block",
            " comment */ ret",
            " \"first\\",
            " continued\"",
            " \"unfinished",
            "}",
        ];
        for ending in ["\r\n", "\n", "\r"] {
            let text = lines.join(ending);
            for options in 0..16 {
                for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
                    compare(
                        Lexer::Cil,
                        "CIL styles and folds",
                        text.as_bytes(),
                        mode,
                        options,
                    );
                }
            }
        }
    });
}

#[test]
fn ada_as_recorded() {
    recorded("lexer_ada", || {
        compare_fixtures(
            Lexer::Ada,
            &[(
                "example.adb",
                b"procedure Demo is\nbegin\n <<Again>>\n V := 16#ff#;\n A := Vec'Length;\nend Demo;\n",
            )],
        );
    });
}

#[test]
fn cpp_family_as_recorded() {
    recorded("lexer_cpp_family", || {
        let fixtures: &[(&str, &[u8])] = &[
            (
                "C++ styles",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/cpp/AllStyles.cxx")),
            ),
            (
                "C++ continuation",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/cpp/55Continuation.cxx")),
            ),
            (
                "C++ preprocessor and folding",
                b"#define VALUE 5\n#if defined(VALUE) && VALUE*2==10\n#pragma region first\nclass A {\n/** outer\n @see A */ int x;\n};\n#pragma endregion\n#elif 0\nvoid y() {}\n#else\nint z;\n#endif\n",
            ),
        ];
        for lexer in [Lexer::Cpp, Lexer::CppNoCase] {
            compare_fixtures(lexer, fixtures);
                for flags in [0, 1, 2, 3, 7, 11, 19, 27] {
                for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
                    compare(
                        lexer,
                        "fold options and explicit markers",
                        b"#if FEATURE\n//{\nint x; /* block\ncomment */\n//}\n// OPEN\n#else\n{ }\n#endif\n// CLOSE\n",
                        mode,
                        flags,
                    );
                }
            }
        }
    });
}

#[test]
fn cpp_macro_history_as_recorded() {
    recorded("lexer_cpp_macro_history", || {
        let lines = [
            "#define FUNCTION(a,b) ((a)+(b))",
            "#define EDITABLE \\",
            "  2 /* retained across a continuation */",
            "#if (FUNCTION(EDITABLE,3)==5) && defined(HAVE_COLOUR)",
            "int enabled;",
            "#elif defined(EDITABLE) && (FEATURE == 2)",
            "int alternative;",
            "#else",
            "int disabled;",
            "#endif",
            "#undef EDITABLE",
            "#define VALUE 9",
            "#ifdef VALUE",
            "#define LATER VALUE",
            "#if LATER != 9",
            "int hidden;",
            "#else",
            "int visible;",
            "#endif",
            "#endif",
            "#undef LATER",
            "#ifndef LATER",
            "const char *raw = R\"tag(one",
            "#if literal)tag\";",
            "#endif",
            "",
        ];
        for lexer in [Lexer::Cpp, Lexer::CppNoCase] {
            for ending in ["\n", "\r\n"] {
                let text = lines.join(ending);
                for options in [3, 35, 67, 131, 259, 387] {
                    for mode in [Mode::Whole, Mode::Lines, Mode::Partial, Mode::Edited] {
                        compare(
                            lexer,
                            "macro history and rescans",
                            text.as_bytes(),
                            mode,
                            options,
                        );
                    }
                }
            }
        }
    });
}

#[test]
fn html_family_as_recorded() {
    recorded("lexer_html_family", || {
        let html: &[(&str, &[u8])] = &[
            (
                "HTML tags and attributes",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/hypertext/x.html")),
            ),
            (
                "embedded JavaScript",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/hypertext/Issue273JavaScript.html")),
            ),
            (
                "embedded language transitions",
                include_bytes!("../../fixtures/html-embedded.html"),
            ),
            (
                "mixed HTML and PHP",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/hypertext/x.php")),
            ),
        ];
        compare_fixtures(Lexer::Html, html);
        compare_fixtures(
            Lexer::Xml,
            &[
                (
                    "XML CDATA",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/hypertext/Issue365CDATA.xml")),
                ),
                (
                    "XML SGML",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/hypertext/Issue272SGML.xml")),
                ),
            ],
        );
        compare_fixtures(
            Lexer::PhpScript,
            &[
                (
                    "PHP numbers",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/hypertext/Issue20Numbers.php")),
                ),
                (
                    "PHP strings",
                    b"<?php\n$v = 'text';\necho \"hello $v\";\n?>\n",
                ),
            ],
        );
    });
}

#[test]
fn html_family_boundaries_as_recorded() {
    recorded("lexer_html_family_boundaries", || {
        let content = concat!(
            "<?xml version='1.0'?>\n",
            "<!DOCTYPE node [<!ENTITY item '>'> <!ELEMENT node (#PCDATA)>]>\n",
            "<node valid='a' invalid=\"b\">\n",
            "  <![CDATA[<script>not a script</script> & item]]>\n",
            "  <!-- <ignored> --> &item; &#x20; &unfinished<other/>\n",
            "  <script>let sample = `text ${`nested ${1}`}`;\n",
            "    var re = /[a\\/]+/gi; /* comment */ </script>\n",
            "  <script language='vbscript'>Dim x\nREM comment\n</script>\n",
            "  <script language='python'>def sample():\n  return '''word'''\n</script>\n",
            "  <% if serve() { response = '%>'; } %>\n",
            "  {% if ready %}{{ user }}{% endif %}\n",
            "  <?php\n  $value = <<<TAG\n    {$item}\n  TAG;\n  echo $value;\n  ?>\n",
            "</node>\n",
        );
        let crlf = content.replace('\n', "\r\n");
        for lexer in [Lexer::Html, Lexer::Xml, Lexer::PhpScript] {
            for input in [content, &crlf] {
                for options in [3, 11, 19, 35, 67, 131, 259, 419] {
                    for mode in [Mode::Whole, Mode::Lines, Mode::Partial, Mode::Edited] {
                        compare(
                            lexer,
                            "markup and embedded boundaries",
                            input.as_bytes(),
                            mode,
                            options,
                        );
                    }
                }
            }
        }
    });
}

#[test]
fn python_as_recorded() {
    recorded("lexer_python", || {
        compare_fixtures(
            Lexer::Python,
            &[
                (
                    "Python styles",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/python/AllStyles.py")),
                ),
                (
                    "Python formatted strings",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/python/f-strings.py")),
                ),
                (
                    "Python template strings",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/python/t-strings.py")),
                ),
                (
                    "Python soft keywords",
                    include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/python/matchcase.py")),
                ),
            ],
        );
        let text =
            b"def sample():\n\t a = f'{v # annotation\n}'\n    classified = 1\n\treturn classified\n";
        for options in [0, 9, 16, 25] {
            for mode in [Mode::Whole, Mode::Lines, Mode::Partial, Mode::Edited] {
                compare(
                    Lexer::Python,
                    "Python indentation and format options",
                    text,
                    mode,
                    options,
                );
            }
        }
    });
}

#[test]
fn scriptol_as_recorded() {
    recorded("lexer_scriptol", || {
        let lines = [
            "class Demo",
            "  foo.bar = 1.5",
            "  x = 'quoted'",
            "  \"\"\"line",
            "  text\"\"\"",
            "  // comment",
            "  /* block",
            " comment */",
            "  if x",
            "    print 12",
        ];
        for ending in ["\r\n", "\n", "\r"] {
            let text = lines.join(ending);
            for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
                for options in 0..2 {
                    compare(
                        Lexer::Scriptol,
                        "Scriptol styles and folds",
                        text.as_bytes(),
                        mode,
                        options,
                    );
                }
            }
        }
    });
}

#[test]
fn x12_as_recorded() {
    recorded("lexer_x12", || {
        let fixtures: &[(&str, &[u8])] = &[
            (
                "x.x12",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/x12/x.x12")),
            ),
            (
                "empty.x12",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/x12/empty.x12")),
            ),
        ];
        for &(name, text) in fixtures {
            for mode in [Mode::Whole, Mode::Lines] {
                for options in 0..2 {
                    compare(Lexer::X12, name, text, mode, options);
                }
            }
        }
    });
}

#[test]
fn flagship_as_recorded() {
    recorded("lexer_flagship", || {
        let lines = [
            "PROCEDURE Main",
            "  local x := .t. .and. nil .or. .f.",
            "  x := { ^2020-01-02 }",
            "  /* @param ready */",
            "  // @return",
            "  # include <stdio.h>",
            "  # pragma begindump",
            "  int n = 1;",
            "  # pragma enddump",
            "  # pragma __cstream",
            "  char *s = \"x\";",
            "  # pragma __endtext",
            "  return",
        ];
        for ending in ["\r\n", "\n", "\r"] {
            let text = lines.join(ending);
            for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
                for options in 0..4 {
                    compare(
                        Lexer::Flagship,
                        "FlagShip and Harbour",
                        text.as_bytes(),
                        mode,
                        options,
                    );
                }
            }
        }
    });
}

#[test]
fn tcl_as_recorded() {
    recorded("lexer_tcl", || {
        let fixtures: &[(&str, &[u8])] = &[
            ("x.tcl", include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/tcl/x.tcl"))),
            ("substitutions.tcl", b"## box\r\n # box\r\nproc foo {a} {\n    ::set x ${value}\r\n    puts \"text [set y] $name\"\n    set y $array($i,2)\r    set x -flag\n    #~ note\n}\n"),
        ];
        for &(name, text) in fixtures {
            for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
                for options in 0..4 {
                    compare(Lexer::Tcl, name, text, mode, options);
                }
            }
        }
    });
}

#[test]
fn a68k_as_recorded() {
    recorded("lexer_a68k", || {
        let lines = [
            r"macroName macro \1 \12, D1",
            r"label: ADD d0,d1 ; TODO FIXME todo",
            r"\local: ext a0 ; \brief words \param[x] last",
            r"\\@local: include 'quotes' ; \unknown",
            "  Move.L #123,%0101,$AB19 << 3 >> 2",
            "  dc.b \"doubled\"\"\" '\\'' ##$%4",
            r"  trap _symbol@z:foo. \9 ; FIXME\param after",
            r"  a0 EXT add + - * / # ( ) ~ & | , < > >",
            r"\\",
            "  dc.b \"é 한\" ; éTODO 🐈",
        ];
        let mixed = lines
            .iter()
            .enumerate()
            .fold(String::new(), |mut text, (index, line)| {
                text.push_str(line);
                text.push_str(["\r\n", "\n", "\r"][index % 3]);
                text
            });
        for text in [mixed.as_str(), "  dc.b 'unterminated", "", r"\\@"] {
            for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
                for options in 0..2 {
                    compare(Lexer::A68k, "A68k assembly", text.as_bytes(), mode, options);
                }
            }
        }
    });
}

#[test]
fn postscript_as_recorded() {
    recorded("lexer_postscript", || {
        let lines = [
            "%!PS-Adobe-3.0",
            "%%Title: fixture",
            "%%+ continuation",
            "/Name { moveto 1.2E-3 -0.5 16#FF 2#10 36#Z 2#2 0#0 }",
            "<< /key (text (nested)",
            r"continues) (escaped \( paren) >>",
            "<af56X> <~abv%~> [ //operator ] > )",
            "level1 level2 level3 rip user",
            "{ { 5 add",
            "} { 1 exch",
            "}",
            "}",
        ];
        let mixed = lines
            .iter()
            .enumerate()
            .fold(String::new(), |mut text, (index, line)| {
                text.push_str(line);
                text.push_str(["\r\n", "\n", "\r"][index % 3]);
                text
            });
        for text in [mixed.as_str(), "(unterminated\nstring", "<~truncated", ""] {
            for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
                for options in 0..32 {
                    compare(
                        Lexer::Ps,
                        "PostScript operators and text",
                        text.as_bytes(),
                        mode,
                        options,
                    );
                }
            }
        }
    });
}
