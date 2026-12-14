//! Lexers with a host of their own (the search results, EDIFACT), the options of the HTML
//! and Python lexers and the inputs at which a lexer once did not return.

use super::*;

/// The editor's search results: where the words that were found are in a line.
#[repr(C)]
struct MarkingLine {
    first: *const (isize, isize),
    last: *const (isize, isize),
    end: *const (isize, isize),
}

#[repr(C)]
struct Markings {
    length: isize,
    lines: *const MarkingLine,
}

/// Styles with the markings at the address that the property names.
fn with_markings(lexer: &Handle, lines: &[Vec<(isize, isize)>], length: isize, pass: bool, style: impl FnOnce()) {
    let lines: Vec<_> = lines
        .iter()
        .map(|line| {
            let range = line.as_ptr_range();
            MarkingLine { first: range.start, last: range.end, end: range.end }
        })
        .collect();
    let markings = Markings { length, lines: lines.as_ptr() };
    if pass {
        lexer.property("@MarkingsStruct", &format!("{:p}", &raw const markings));
    }
    style();
}

#[test]
fn search_results_as_recorded() {
    let mut recorded = Recorded::in_groups("lexer_search_results", 16);
    for sample in 0..24 {
        let ending = ["\r\n", "\n", "\r"][sample % 3];
        let mut text = format!(
            "Search \"x\" (3 hits){ending}  E:\\sample.txt (3 hits){ending}\tLine 1: x x{ending}\tLine {}: 가나다abcd{ending}",
            100 + sample
        );
        if sample & 4 != 0 {
            text.push_str(&format!("{ending}Search \"abc\" (1 hit){ending}  E:\\second.txt{ending}"));
        }
        text.push_str("\tLine 211: xxxxx");
        if sample & 8 != 0 {
            text.push_str(ending);
        }
        for options in 0..128 {
            let lexer = Handle::new("lmSearchResult");
            let mut log = Digest::default();
            lexer.describe(&mut log);
            let mut document = Text::new(text.as_bytes(), true);
            let lines: Vec<Vec<(isize, isize)>> = (0..document.lines())
                .map(|line| {
                    let (start, end) = (document.line_start(line), document.line_end(line));
                    let mut found = Vec::new();
                    if text.as_bytes()[start..end].first() == Some(&b'\t') {
                        let column = text[start..].find(':').unwrap() as isize;
                        let last = (end - start) as isize;
                        if options & 2 != 0 && column + 3 < last {
                            found.push((column + 2, column + 3));
                        }
                        if options & 4 != 0 && last > column + 5 {
                            found.push((last - 1, last + if options & 8 != 0 { 8 } else { 0 }));
                        }
                    }
                    found
                })
                .collect();
            let length = lines.len() as isize - if options & 32 != 0 { 2 } else { 0 };
            lexer.property("fold.compact", if options & 1 != 0 { "0" } else { "1" });
            with_markings(&lexer, &lines, length, options & 16 == 0, || {
                let ranges = if options & 64 != 0 {
                    (0..document.lines()).map(|line| (document.line_start(line), document.line_start(line + 1))).collect()
                } else {
                    vec![(0, document.len())]
                };
                for (start, end) in ranges {
                    lexer.lex(&mut document, start, end, 0);
                    lexer.fold(&mut document, start, end, 0);
                }
            });
            document.digest(&mut log);
            recorded.check(&format!("{sample} {options}"), &log);
        }
    }
    recorded.finish();
}

#[test]
fn search_results_with_malformed_and_long_lines_return() {
    let text = format!(
        "\tNo numbers here\n\tLine 1 without a colon\r\n\t{}\r  file\n\tLine 14: valid\n\t{}",
        "z".repeat(10_000),
        "x".repeat(10_000)
    );
    let lexer = Handle::new("lmSearchResult");
    let mut document = Text::new(text.as_bytes(), true);
    let lines = vec![Vec::new(); document.lines()];
    with_markings(&lexer, &lines, lines.len() as isize, true, || lexer.style(&mut document, 0, text.len()));
    // The header of a file, the number of a line and text.
    assert_eq!(document.styles[document.line_start(3)], 2);
    assert_eq!(document.styles[document.line_start(4) + 6], 3);
    assert_eq!(document.styles[document.line_start(5)], 0);
}

#[test]
fn edifact_as_recorded() {
    let mut recorded = Recorded::in_groups("lexer_edifact", 16);
    let snippets = [
        "UNB+HEAD:0'",
        "UNG+GRP'",
        "UNH+100+DOC:2'",
        "FTX+100?:escaped?'quote?+data'",
        "BGM+中文:xx'",
        "UNT+12+100'",
        "UNE+1'",
        "UNZ+1'",
        "ZZZ+no terminator",
        "junk data with enough padding",
        "CCC+line\nbroken'",
        "  \t",
    ];
    let mut check = |text: &str, sample: usize| {
        for options in 0..16 {
            let lexer = Handle::new("lmEDIFACT");
            let mut log = Digest::default();
            lexer.describe(&mut log);
            for (name, value) in [("fold", options & 1 != 0), ("lexer.edifact.highlight.un.all", options & 2 != 0)] {
                log.add(lexer.property(name, if value { "1" } else { "0" }));
                lexer.describe_property(name, &mut log);
            }
            let mut document = Text::new(text.as_bytes(), true);
            let length = document.len();
            let ranges: Vec<_> = if options & 4 != 0 {
                (0..document.lines() - 1).map(|line| (document.line_start(line), document.line_start(line + 1))).collect()
            } else if options & 8 != 0 {
                [1, 2, 7, 9, 17, 32, 64, 99].into_iter().filter(|&split| split < length).flat_map(|split| [(0, split), (split, length)]).collect()
            } else {
                vec![(0, length)]
            };
            for (start, end) in ranges {
                lexer.lex(&mut document, start, end, 0);
                lexer.fold(&mut document, start, end, 0);
                document.digest(&mut log);
            }
            recorded.check(&format!("{sample} {options}"), &log);
        }
    };
    for sample in 0..64 {
        let ending = ["\r\n", "\n", "\r"][sample % 3];
        let mut text = String::new();
        if sample & 1 != 0 {
            text.push_str("UNA:+.? '");
            text.push_str(ending);
        }
        for part in 0..6 {
            text.push_str(snippets[(sample + part * 7) % snippets.len()]);
            text.push_str(ending);
        }
        check(&text, sample);
    }
    check(" \r\nUNA;,!^ ~\r\nUNG;group~\r\nUNH;1~\nFTX;C^~D;,E^,F~\nUNT;4~\r\nUNE;1~\r\n", 64);
    recorded.finish();
}

#[test]
fn edifact_returns_for_short_texts() {
    for text in ["U", "UN", "UNA", "UNH", "UNA:+", " \r\nUNA:+", "UNH+?", " \r\n"] {
        let lexer = Handle::new("lmEDIFACT");
        lexer.property("fold", "1");
        let mut document = Text::new(text.as_bytes(), false);
        for end in 0..=text.len() {
            lexer.lex(&mut document, 0, end, 0);
            lexer.fold(&mut document, 0, end, 0);
        }
    }
}

#[test]
fn metapost_returns_for_a_long_word_and_any_interface() {
    let text = format!("{}\ntextext\n", "a".repeat(10_000));
    let lexer = Handle::new("lmMETAPOST");
    for interface in ["2147483647", "-2147483648"] {
        lexer.property("lexer.metapost.interface.default", interface);
        let mut document = Text::new(text.as_bytes(), false);
        lexer.style(&mut document, 0, text.len());
        assert_eq!((document.styles[0], document.styles[10_001]), (5, 5));
    }
}

#[test]
fn x12_returns_for_cut_headers() {
    let text = include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/x12/x.x12"));
    let lexer = Handle::new("lmX12");
    lexer.property("fold", "1");
    let mut whole = Text::new(text, false);
    lexer.style(&mut whole, 0, text.len());
    for cut in [0, 1, 3, 104, 105, 108, 109, 110] {
        let mut document = Text::new(&text[..cut], false);
        for end in 0..=cut {
            lexer.style(&mut document, 0, end);
        }
        // SCE_X12_BAD
        assert!(cut == 0 || cut > 108 || document.styles[0] == 1, "{cut}");
    }
    for split in [1, 7, 103, 105, 106, 121, 143].into_iter().filter(|&split| split < text.len()) {
        lexer.style(&mut whole, 0, split);
        lexer.style(&mut whole, split, text.len());
    }
}

#[test]
fn caml_and_sml_return_at_the_end_of_the_text() {
    let caml = Handle::new("lmCaml");
    for words in ["", "andalso"] {
        caml.words(0, words);
        for text in ["0", "0w", "0x", "++", "#", "'x", "(* (* "] {
            caml.lex(&mut Text::new(text.as_bytes(), false), 0, text.len(), 0);
        }
    }
    for text in [
        "!",
        "++",
        "#",
        "0",
        "[]",
        "(* unfinished\r\n(* one (* two (* three (* four *) three *) two *) one *)\r\nval _ = map (fn x => x + 1) []\r\n# no 1 x @ [] () [ ] ( )",
    ] {
        Handle::new("lmSML").lex(&mut Text::new(text.as_bytes(), false), 0, text.len(), 0);
    }
}

/// Parts at whose end the original did not return.
#[test]
fn toml_and_powershell_return_for_cut_ranges() {
    for (symbol, text, start, style) in [("lmTOML", "k = \"\"\"a\"\"\"\"\"\n", 8, 12), ("lmPowerShell", "<#\n    hi\n#>\n", 3, 13)] {
        let mut document = Text::new(text.as_bytes(), false);
        Handle::new(symbol).lex(&mut document, start, start + 1, i32::from(style));
        assert_eq!(document.styles[start..start + 2], [style, 0], "{symbol}");
    }
}

/// The original read before the text when its first line was empty.
#[test]
fn indent_folds_after_an_empty_first_line() {
    let text = "\r\nroot\n  child\nend\n";
    let lexer = Handle::new("lmIndent");
    lexer.property("fold", "1");
    let mut document = Text::new(text.as_bytes(), false);
    lexer.style(&mut document, 0, text.len());
    const WHITE: i32 = 0x1000;
    const HEADER: i32 = 0x2000;
    assert_eq!(document.levels[..4], [FOLD_LEVEL_BASE | WHITE, FOLD_LEVEL_BASE | HEADER, FOLD_LEVEL_BASE + 2, FOLD_LEVEL_BASE]);
}

const EMBEDDED: &str = concat!(
    "<!DOCTYPE html>\r\n<html attr=9><body id='x' special='Y'>\r\n",
    "<custom-element data-built='1'><CUSTOM/><div SPECIAL=7> &amp; &invalid<foo/>\r\n",
    "<script type=\"module\">\r\n",
    "let Client = /a[bc]/g; const v = `head ${2 + 1} tail`;\r\n",
    "/* fold this\r\n comment */\r\nfunction fun() { return 42; }\r\n</script>\r\n",
    "<script language='VBScript'>\r\nDim customVB\r\nREM comment\r\n</script>\r\n",
    "<script language='python'>\r\nclass Cat:\r\n  def cat():\r\n    return CustomPython\r\n</script>\r\n",
    "<script runat='server'>function Server() { return 'x'; }</script>\r\n",
    "<?php echo \"Welcome $name\"; customPHP(); ?>\r\n",
    "<?= 0xff + .5 + 1.5e-2 + 0o70 + 0b1010 + 0777 ?>\r\n",
    "<% function Server() { return 1; } %>\r\n</body></html>",
);
const XML: &str = concat!(
    "<?xml version='1.0'?>\r\n<!DOCTYPE r [\r\n",
    "<!ELEMENT r (#PCDATA)>\r\n",
    "<!ENTITY name 'a'>\r\n]>\r\n",
    "<r id=\"x\"><![CDATA[ <x> &foo </x> ]]></r>\r\n",
);
const PHP: &str = concat!(
    "<?php\nfunction next($a) {\n",
    " echo \"hello $name {$a[0]} \\$literal\";\n",
    " $x = <<<NOW\n  interpolates $name\nNOW;\n",
    " $y = <<<'RAW'\n  literal $name\nRAW;\n",
    " $z = <<<\"VALID\"\r\n  text\r\nVALID;\r\n",
    " $malformed = <<<'NO-WAY'\nNO-WAY;\n",
    " $open = <<<RAW-SHAPE\n  $var\nRAW-SHAPE;\n",
    " return 08 + 1__2 + 3_141 + 2e + 0x_1 + 0o8 + 2. + 1e+3;\n}\n?>",
);
const TEMPLATES: &str = concat!(
    "{% if var %}<b>{{ count }}</b>{% endif %}\n",
    "<%def name='one()'>\n${thing}\n</%def>\n## my comment\n",
);
const SHIFT_JIS: &[u8] = b"<div title='ascii \x81\x5c test'>  \x81\x7b text</div>\r\n<script>const k = 'one \x81\x5c two';</script>\n";

fn markup(symbol: &str, variant: usize) -> Handle {
    let lexer = Handle::new(symbol);
    let on = |variants: &[usize]| if variants.contains(&variant) { "1" } else { "0" };
    for option in ["fold", "fold.html", "fold.hypertext.comment", "fold.hypertext.heredoc"] {
        lexer.property(option, "1");
    }
    lexer.property("html.tags.case.sensitive", on(&[1]));
    lexer.property("lexer.html.mako", on(&[2, 7]));
    lexer.property("lexer.html.django", on(&[3, 7]));
    lexer.property("asp.default.language", match variant { 3 => "2", 6 => "3", _ => "1" });
    lexer.property("fold.xml.at.tag.open", on(&[4]));
    if variant == 5 {
        for option in ["lexer.html.allow.php", "lexer.xml.allow.php", "lexer.html.allow.asp", "lexer.xml.allow.asp", "lexer.xml.allow.scripts"] {
            lexer.property(option, "0");
        }
    }
    if variant == 6 {
        for (option, value) in [("lexer.html.allow.php", "1"), ("lexer.xml.allow.php", "1"), ("fold.html.preprocessor", "0"), ("fold.compact", "0")] {
            lexer.property(option, value);
        }
    }
    for (slot, words) in [
        "html head body div h1 span script style br input src href type language runat id title class",
        "let const var function return if for new class async await",
        "rem dim as sub if then end",
        "class def pass return if else for import",
        "php echo class function return if true false foreach",
        "DOCTYPE ELEMENT ATTLIST ENTITY NOTATION",
    ]
    .into_iter()
    .enumerate()
    {
        lexer.words(slot as i32, words);
    }
    for (base, identifiers) in
        [(1, "Custom"), (3, "data-built div.special"), (46, "Client"), (61, "Server"), (74, "customVB"), (96, "CustomPython"), (121, "customPHP")]
    {
        lexer.sub_style(base, identifiers);
    }
    lexer
}

#[test]
fn markup_options_as_recorded() {
    let mut recorded = Recorded::new("lexer_markup_options");
    for symbol in ["lmHTML", "lmXML", "lmPHPSCRIPT"] {
        let texts = [("embedded", EMBEDDED.as_bytes()), ("xml", XML.as_bytes()), ("php", PHP.as_bytes()), ("templates", TEMPLATES.as_bytes())];
        let scripts = (0..8).flat_map(|variant| texts.map(|text| (variant, text, false))).chain([(0, ("Shift-JIS", SHIFT_JIS), true)]);
        for (variant, (label, bytes), double_byte) in scripts {
            for partial in [false, true] {
                let lexer = markup(symbol, variant);
                let mut log = Digest::default();
                let mut text = Text::new(bytes, false);
                text.double_byte = double_byte;
                let length = text.len();
                let mut ranges = vec![(0, length)];
                if partial {
                    let starts: Vec<_> = (0..text.lines()).map(|line| text.line_start(line)).filter(|&start| start < length).collect();
                    ranges = starts.iter().enumerate().map(|(line, &start)| (start, starts.get(line + 1).copied().unwrap_or(length))).collect();
                    ranges.extend(starts.iter().rev().map(|&start| (start, length)));
                }
                for (start, end) in ranges {
                    lexer.style(&mut text, start, end);
                    text.digest(&mut log);
                }
                recorded.check(&format!("{symbol} {label} {variant} {partial}"), &log);
            }
        }
    }
    recorded.finish();
}

const PYTHON: &str = concat!(
    "# Empty line and CRLF\r\n",
    "@custom.decorator\r\n",
    "class Example:\r\n",
    "\t    def fn(x):\r\n",
    " \t  ## comment\r\n",
    " \t  pass\r\n",
    " \t  return a.open() + .12e+10 + 0xfeed-1 + 0b1 + 0o60\r\n",
    "x = u'abc' + ur'abc' + b'abc' + rf'{{{1!a}}}' + t'{open}'\r\n",
    "cdef foo(thing):\r\n",
    "cpdef void foo(thing):\r\n",
    "x = obj.classified; y = additional; x = 'unfinished\r\n",
    "f'''before {\r\n",
    "x[0] + f\"{y}\"\r\n",
    "} after'''\r\n",
    "x = e\u{301}\u{301} + 사용자\r\n",
    "# end without newline",
);

fn python(options: usize) -> Handle {
    let lexer = Handle::new("lmPython");
    lexer.words(0, "and as async await case cdef cimport class cpdef def else elif for from if import in match not pass print return with yield");
    lexer.words(1, "hilight open print myAttr");
    // SCE_P_IDENTIFIER
    assert_eq!(lexer.sub_style(11, "additional classified subtle"), 128);
    lexer.property("fold", "1");
    for (name, bit, set, clear) in [
        ("fold.compact", 1, "1", "0"),
        ("fold.quotes.python", 2, "1", "0"),
        ("lexer.python.strings.f.pep.701", 4, "0", "1"),
        ("lexer.python.literals.binary", 8, "0", "1"),
        ("lexer.python.strings.over.newline", 16, "1", "0"),
        ("lexer.python.keywords2.no.sub.identifiers", 32, "1", "0"),
        ("lexer.python.identifier.attributes", 32, "2", "1"),
        ("lexer.python.decorator.attributes", 32, "1", "2"),
        ("lexer.python.unicode.identifiers", 64, "0", "1"),
        ("lexer.python.strings.u", 128, "0", "1"),
        ("lexer.python.strings.b", 128, "0", "1"),
        ("lexer.python.strings.f", 128, "0", "1"),
        ("lexer.python.strings.t", 128, "0", "1"),
    ] {
        lexer.property(name, if options & bit != 0 { set } else { clear });
    }
    lexer.property("tab.timmy.whinge.level", &(options % 5).to_string());
    lexer
}

#[test]
fn python_options_as_recorded() {
    let mut recorded = Recorded::in_groups("lexer_python_options", 16);
    let texts: [(&str, &[u8]); 9] = [
        ("properties and indicators", PYTHON.as_bytes()),
        ("empty", b""),
        ("last token", b"name"),
        ("AllStyles.py", include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/python/AllStyles.py"))),
        ("f-strings.py", include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/python/f-strings.py"))),
        ("matchcase.py", include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/python/matchcase.py"))),
        ("strings.py", include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/python/strings.py"))),
        ("t-strings.py", include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/python/t-strings.py"))),
        ("x.py", include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/python/x.py"))),
    ];
    for (label, bytes) in texts {
        for options in 0..256 {
            let lexer = python(options);
            let mut text = Text::new(bytes, false);
            let mut ranges = Vec::new();
            for line in 0..text.lines() {
                let (start, end) = (text.line_start(line), text.line_start(line + 1));
                if options % 3 == 2 {
                    for (split, &byte) in bytes.iter().enumerate().take(end.min(start + 8)).skip(start + 1) {
                        if byte & 0xC0 != 0x80 {
                            ranges.extend([(start, split), (split, end)]);
                        }
                    }
                }
                ranges.push((start, end));
            }
            if options % 3 == 0 {
                ranges = vec![(0, text.len())];
            }
            let mut log = Digest::default();
            for (start, end) in ranges {
                let initial = if start > 0 { i32::from(text.styles[start - 1]) } else { 0 };
                lexer.lex(&mut text, start, end, initial);
                lexer.fold(&mut text, start, end, 0);
                text.digest(&mut log);
            }
            recorded.check(&format!("{label} {options}"), &log);
        }
    }
    recorded.finish();
}
