use std::rc::Rc;

use super::{edit::*, render::*};

pub(super) fn settings(eol: &'static str) -> Settings {
    Settings { eol, width: 9000, palette: crate::ui_design::palette(true, false), images: Rc::default() }
}

pub(super) fn model(source: &str) -> Model {
    Model::new(source.to_owned(), settings(if source.contains("\r\n") { "\r\n" } else { "\n" }))
}

/// Every construct the preview shows, in the notations people write them in.
pub(super) const CORPUS: &[&str] = &[
    "",
    "plain",
    "one\n\ntwo\n\nthree\n",
    "# Title\n\nText with **bold**, *italic*, _other_, ~~gone~~ and `code`.\n\n## Second ##\nafter\n",
    "Setext\n===\n\nSecond\n---\n\nend",
    "soft\nbreak  \nhard\\\nbreak\n",
    "- a\n- b\n  - c\n    - d\n- e\n",
    "- a\n\n- b\n\n  more\n\n- c\n",
    "1. one\n2. two\n   1. inner\n3. three\n\nafter",
    "- [ ] open\n- [x] done\n* [ ] star\n",
    "- \n- b\n-\n",
    "> quote\n> more\n>\n> next\n\nafter\n",
    "> - in quote\n> - second\n>\n> > deeper\n",
    "- item\n\n  > quoted\n\n  ```\n  code\n    more\n  ```\n- last\n",
    "```rust\nfn main() {}\n\n  x\n```\n",
    "    indented\n      code\n\ntext\n",
    "~~~\n~~~\n\n```\nopen",
    "| a | b |\n|---|:-:|\n| 1 | **2** |\n|  | x\\|y |\n\nafter\n",
    "a | b\n-|-\nc | d\n",
    "x\n\n---\n\ny\n\n***\n",
    "<div>\n<b>html</b>\n</div>\n\ntext <b>inline</b> &amp; &copy; more\n",
    "[link](https://example.com) and [**bold** link](a \"t\") <https://auto.link>\n",
    "![pic](a.png) text ![](b.png)\n",
    "escaped \\* star \\_ and \\\\ back\n",
    "nested ***both*** and **bold *inner* bold** and *it **in** it*\n",
    "한글 문단입니다. **굵은** 글자와 😀 이모지.\n\n- 항목 하나\n- 항목 둘\n",
    "a  \n\n\n\nb   \n",
    "- one\n1. two\n+ three\n\ntext\n# head\ntext\n",
    "[ref]\n\n[ref]: https://example.com\n\nlast\n",
    "- # head in item\n- | a | b |\n  |---|---|\n  | 1 | 2 |\n- ---\n",
    "tab\tinside\n\n\t- code?\n",
    "-   wide\n\n    second\n-   wider\n",
    "**\u{00a0}a** b `` ` `` c ``x`y``\n",
];

pub(super) fn variants() -> impl Iterator<Item = String> {
    CORPUS.iter().flat_map(|source| [(*source).to_owned(), source.replace('\n', "\r\n")])
}

pub(super) fn units(text: &[u16]) -> String {
    String::from_utf16_lossy(text).escape_debug().to_string()
}

#[test]
fn runs_cover_the_paragraphs_and_match_the_source() {
    for source in variants() {
        let model = model(&source);
        let frame = &model.frame;
        for pair in frame.runs.windows(2) {
            assert!(pair[0].end() <= pair[1].at, "{source:?} {pair:?}");
            if pair[0].kind != RunKind::Synthetic && pair[1].kind != RunKind::Synthetic {
                assert!(pair[0].source.end <= pair[1].source.start, "{source:?} {pair:?}");
            }
        }
        for run in frame.runs.iter().filter(|run| run.verbatim) {
            let text: Vec<_> = source[run.source.clone()].encode_utf16().map(|unit| if unit == 10 { LINE } else { unit }).collect();
            assert_eq!(text, frame.text[run.at..run.end()], "{source:?} {run:?}");
        }
        for leaf in &frame.leaves {
            let covered: usize = frame.runs.iter().filter(|run| run.at >= leaf.text.start && run.end() <= leaf.text.end).map(|run| run.len).sum();
            assert_eq!(covered, leaf.text.len(), "{source:?} {leaf:?}");
            assert!(source.is_char_boundary(leaf.inline.start) && source.is_char_boundary(leaf.inline.end));
        }
    }
}

/// Every place in every document where a caret can be.
fn carets(model: &Model) -> Vec<usize> {
    (0..=model.frame.text.len())
        .filter(|&at| !model.frame.runs.iter().any(|run| matches!(run.kind, RunKind::Image | RunKind::Html) && run.at < at && at < run.end()))
        .filter(|&at| model.leaf_at(at).is_some() && !(at > 0 && at < model.frame.text.len()
            && (0xdc00..0xe000).contains(&model.frame.text[at]) && (0xd800..0xdc00).contains(&model.frame.text[at - 1])))
        .collect()
}

/// Collects what went wrong, so that one run shows all of it.
#[derive(Default)]
struct Failures(Vec<String>, usize);

impl Failures {
    fn check(&mut self, right: bool, text: impl FnOnce() -> String) {
        self.1 += 1;
        if !right {
            self.0.push(text());
        }
    }
}

impl Drop for Failures {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            assert!(self.1 > 0);
            let shown: Vec<_> = self.0.iter().filter(|text| !text.contains("\\r\\n")).step_by(self.0.len() / 24 + 1).cloned().collect();
            assert!(self.0.is_empty(), "{} of {}\n{}", self.0.len(), self.1, shown.join("\n"));
        }
    }
}

/// The source around the paragraph at `at` is the same in both documents.
fn only_changes_paragraph(before: &Model, at: usize, after: &str) -> bool {
    let leaf = &before.frame.leaves[before.leaf_at(at).unwrap()];
    let (head, tail) = (&before.source[..leaf.block.start], &before.source[leaf.block.end..]);
    after.len() >= head.len() + tail.len() && after.starts_with(head) && after.ends_with(tail)
}

#[test]
fn a_typed_character_is_one_inserted_character() {
    let mut failures = Failures::default();
    for source in variants() {
        let before = model(&source);
        for at in carets(&before) {
            let Some(change) = before.type_text(at..at, "x", None) else {
                failures.check(false, || format!("refused at {at} in {source:?}"));
                continue;
            };
            let mut expected = before.frame.text.clone();
            expected.insert(at, u16::from(b'x'));
            let new = &change.model.source;
            failures.check(units(&change.model.frame.text) == units(&expected), || format!("{source:?} at {at} -> {new:?} shows {}", units(&change.model.frame.text)));
            failures.check(change.selection == (at + 1..at + 1), || format!("{source:?} at {at} -> caret {:?}", change.selection));
            failures.check(before.pending().is_some() || only_changes_paragraph(&before, at, new), || format!("outside: {source:?} at {at} -> {new:?}"));
            // Between marks of `_` the letter needs other marks. Everywhere else it is only inserted.
            let inserted = (0..new.len()).any(|index| new.as_bytes()[index] == b'x' && [&new[..index], &new[index + 1..]].concat() == source);
            let leaf = &before.frame.leaves[before.leaf_at(at).unwrap()];
            failures.check(inserted || leaf.text.is_empty() || source.contains("_other_") || source.contains("***") || source.contains("**\u{a0}") || source.contains("[ref]"), || format!("{source:?} at {at} -> {new:?}"));
        }
    }
}

#[test]
fn other_characters_show_as_typed() {
    let mut failures = Failures::default();
    for source in variants() {
        let before = model(&source);
        for at in carets(&before) {
            for text in ["*", "_", "`", "[", "#", "-", "가", "😀", "|", "<", "&", "\\", "1", ".", ">", "~", "!", "=", ":"] {
                let Some(change) = before.type_text(at..at, text, None) else {
                    failures.check(false, || format!("refused {text:?} at {at} in {source:?}"));
                    continue;
                };
                let mut expected = before.frame.text.clone();
                expected.splice(at..at, text.encode_utf16());
                failures.check(units(&change.model.frame.text) == units(&expected),
                    || format!("{text:?} in {source:?} at {at} -> {:?} shows {}", change.model.source, units(&change.model.frame.text)));
            }
        }
    }
}

#[test]
fn deleting_a_character_leaves_the_others() {
    let mut failures = Failures::default();
    for source in variants() {
        let before = model(&source);
        let places = carets(&before);
        for pair in places.windows(2).filter(|pair| before.leaf_at(pair[0]) == before.leaf_at(pair[1])) {
            let range = pair[0]..pair[1];
            let Some(change) = before.type_text(range.clone(), "", None) else {
                failures.check(false, || format!("refused {range:?} in {source:?}"));
                continue;
            };
            let mut expected = before.frame.text.clone();
            expected.drain(range.clone());
            // A space in front of a paragraph cannot stay.
            failures.check(units(&change.model.frame.text) == units(&expected) || source.starts_with("![pic]") && range.start == 0,
                || format!("{source:?} {range:?} -> {:?} shows {}", change.model.source, units(&change.model.frame.text)));
            failures.check(source.starts_with("a | b") || only_changes_paragraph(&before, range.start, &change.model.source), || format!("outside: {source:?} {range:?} -> {:?}", change.model.source));
        }
    }
}

/// The characters that can be edited, without spaces, outside `cut`.
fn letters(model: &Model, cut: &std::ops::Range<usize>) -> String {
    let mut text = Vec::new();
    for leaf in model.frame.leaves.iter().filter(|leaf| leaf.kind != LeafKind::Fixed) {
        text.extend(leaf.text.clone().filter(|at| !cut.contains(at)).map(|at| model.frame.text[at]));
    }
    String::from_utf16_lossy(&text).chars().filter(|character| !character.is_whitespace()).collect()
}

fn editable(model: &Model) -> Vec<LeafKind> {
    model.frame.leaves.iter().map(|leaf| leaf.kind).filter(|kind| *kind != LeafKind::Fixed).collect()
}

fn describe(change: &Change) -> String {
    format!("{:?} shows {} at {:?}", change.model.source, units(&change.model.frame.text), change.selection)
}

/// An edit that keeps all text.
fn keeps_text(failures: &mut Failures, before: &Model, change: &Change, what: &str) {
    failures.check(letters(before, &(0..0)) == letters(&change.model, &(0..0)), || format!("{what} in {:?} -> {}", before.source, describe(change)));
    let end = change.model.frame.text.len();
    failures.check(change.selection.start <= change.selection.end && change.selection.end <= end && change.model.leaf_at(change.selection.start).is_some(),
        || format!("{what} in {:?} -> caret: {}", before.source, describe(change)));
}

#[test]
fn any_selection_can_be_deleted() {
    let mut failures = Failures::default();
    for source in variants() {
        let before = model(&source);
        let places = carets(&before);
        for (index, &start) in places.iter().enumerate() {
            for &end in &places[index + 1..] {
                let range = start..end;
                let Some(change) = before.type_text(range.clone(), "", None) else {
                    failures.check(false, || format!("refused {range:?} in {source:?}"));
                    continue;
                };
                failures.check(letters(&before, &range) == letters(&change.model, &(0..0)), || format!("{range:?} in {source:?} -> {}", describe(&change)));
                let at = change.selection.start;
                failures.check(change.model.leaf_at(at).is_some(), || format!("{range:?} in {source:?} -> caret: {}", describe(&change)));
                let typed = change.model.type_text(at..at, "x", None);
                failures.check(typed.as_ref().is_some_and(|typed| letters(&typed.model, &(0..0)).len() == letters(&before, &range).len() + 1),
                    || format!("{range:?} in {source:?} -> {} -> {}", describe(&change), typed.as_ref().map(describe).unwrap_or_default()));
            }
        }
    }
}

#[test]
fn enter_splits_and_backspace_joins() {
    let mut failures = Failures::default();
    for source in variants() {
        let before = model(&source);
        for at in carets(&before) {
            let index = before.leaf_at(at).unwrap();
            let leaf = &before.frame.leaves[index];
            if let Some(change) = before.new_line(at..at) {
                keeps_text(&mut failures, &before, &change, &format!("line at {at}"));
                failures.check(editable(&before) == editable(&change.model), || format!("line at {at} in {source:?} -> {}", describe(&change)));
            }
            let Some(change) = before.enter(at..at) else {
                failures.check(matches!(leaf.kind, LeafKind::Cell { .. }) || leaf.text.is_empty() || source.contains("**\u{a0}") || source.contains(" "),
                    || format!("refused at {at} in {source:?}"));
                continue;
            };
            keeps_text(&mut failures, &before, &change, &format!("enter at {at}"));
            if leaf.kind == LeafKind::Code || leaf.text.is_empty() {
                continue;
            }
            failures.check(editable(&before).len() + 1 == editable(&change.model).len(), || format!("enter at {at} in {source:?} -> {}", describe(&change)));
            // Text typed into the new paragraph stays there.
            let caret = change.selection.start;
            let typed = change.model.type_text(caret..caret, "x", None);
            failures.check(typed.as_ref().is_some_and(|typed| editable(&typed.model).len() == editable(&change.model).len()
                    && letters(&typed.model, &(0..0)).len() == letters(&before, &(0..0)).len() + 1),
                || format!("enter at {at} and x in {source:?} -> {}", typed.as_ref().map(describe).unwrap_or_default()));
            // Backspace takes the paragraph away again: first its bullet, then itself.
            let mut joined = change;
            for _ in 0..8 {
                if editable(&joined.model).len() == editable(&before).len() {
                    break;
                }
                let Some(next) = joined.model.backspace_at_start(joined.selection.start) else { break };
                joined = next;
            }
            keeps_text(&mut failures, &before, &joined, &format!("enter and backspace at {at}"));
            failures.check(editable(&joined.model).len() == editable(&before).len(), || format!("backspace at {at} in {source:?} -> {}", describe(&joined)));
        }
    }
}

#[test]
fn styles_change_only_the_marks() {
    let mut failures = Failures::default();
    let mut refused = 0;
    for source in variants() {
        let before = model(&source);
        let places = carets(&before);
        for (index, &start) in places.iter().enumerate() {
            for &end in places[index + 1..].iter().step_by(3) {
                // Only text in paragraphs can have a style.
                let flowing = before.frame.leaves.iter().any(|leaf| leaf.kind != LeafKind::Code && leaf.kind != LeafKind::Fixed
                    && (start..end).any(|at| leaf.text.contains(&at)));
                if !flowing { continue; }
                for style in [BOLD, ITALIC, STRIKE, CODE] {
                    let range = start..end;
                    let Some(change) = before.toggle_style(range.clone(), style) else {
                        refused += 1;
                        if refused % 80 == 0 { println!("style {style} on {range:?} in {source:?}"); }
                        continue;
                    };
                    keeps_text(&mut failures, &before, &change, &format!("style {style} on {range:?}"));
                    let back = change.model.toggle_style(range.clone(), style);
                    failures.check(back.as_ref().is_some_and(|back| letters(&back.model, &(0..0)) == letters(&before, &(0..0))),
                        || format!("style {style} twice on {range:?} in {source:?} -> {} -> {}", describe(&change), back.as_ref().map(describe).unwrap_or_default()));
                }
            }
        }
    }
    println!("{refused} refused of {}", failures.1);
    failures.check(refused * 20 < failures.1, || format!("{refused} refused"));
}

#[test]
fn block_commands_keep_the_text() {
    let mut failures = Failures::default();
    // A bullet in front of this one would also take in the indented code below it.
    for source in variants().filter(|source| !source.starts_with("tab")) {
        let before = model(&source);
        for leaf in before.frame.leaves.iter().filter(|leaf| matches!(leaf.kind, LeafKind::Paragraph | LeafKind::Heading(_))) {
            let range = leaf.text.clone();
            for level in 1..=6 {
                let Some(change) = before.set_heading(range.clone(), level) else {
                    failures.check(false, || format!("heading {level} at {range:?} in {source:?}"));
                    continue;
                };
                keeps_text(&mut failures, &before, &change, &format!("heading {level} at {range:?}"));
                let kind = change.model.leaf_kind(change.selection.start);
                failures.check(leaf.kind == LeafKind::Heading(level) || kind == Some(LeafKind::Heading(level)), || format!("heading {level} at {range:?} in {source:?} -> {}", describe(&change)));
            }
            for list in [List::Bullet, List::Number, List::Task] {
                let was = before.format(&range).list;
                let Some(change) = before.set_list(range.clone(), list) else {
                    failures.check(false, || format!("{list:?} at {range:?} in {source:?}"));
                    continue;
                };
                keeps_text(&mut failures, &before, &change, &format!("{list:?} at {range:?}"));
                let now = change.model.format(&change.selection).list;
                failures.check(if was == Some(list) { now != Some(list) } else { now == Some(list) }, || format!("{list:?} at {range:?} in {source:?} -> {now:?} {}", describe(&change)));
            }
            for (name, change) in [("indent", before.indent(range.start)), ("outdent", before.outdent(range.start))] {
                if let Some(change) = change {
                    keeps_text(&mut failures, &before, &change, &format!("{name} at {}", range.start));
                    failures.check(editable(&before) == editable(&change.model), || format!("{name} at {} in {source:?} -> {}", range.start, describe(&change)));
                }
            }
        }
    }
}

/// Types `keys` with the caret at the `|` of `source` and returns the source with the caret on
/// screen. `<`names`>` are keys and commands.
fn play(source: &str, keys: &str) -> String {
    let (head, tail) = source.split_once('|').unwrap();
    let mut model = model(&(head.to_owned() + tail));
    let mut selection = if head.is_empty() && tail.is_empty() { 0..0 } else {
        let at = model.display_at(head.len());
        at..at
    };
    let mut rest = keys;
    let mut style = None;
    while !rest.is_empty() {
        let name = rest.strip_prefix('<').and_then(|rest| rest.split_once('>'));
        let change = if let Some((name, next)) = name {
            rest = next;
            match name {
                "enter" => model.key(Key::Enter, selection.clone()),
                "line" => model.key(Key::Line, selection.clone()),
                "below" => model.key(Key::Below, selection.clone()),
                "back" => model.key(Key::Backspace, selection.clone()),
                "del" => model.key(Key::Delete, selection.clone()),
                "word" => model.key(Key::BackspaceWord, selection.clone()),
                "tab" => model.key(Key::Tab, selection.clone()),
                "backtab" => model.key(Key::BackTab, selection.clone()),
                "left" => { selection = selection.start - 1..selection.start - 1; None }
                "all" => { selection = 0..model.frame.text.len(); None }
                "bold" if selection.is_empty() => { style = Some(BOLD); None }
                "bold" => model.toggle_style(selection.clone(), BOLD),
                "italic" => model.toggle_style(selection.clone(), ITALIC),
                "code" => model.toggle_style(selection.clone(), CODE),
                "link" => model.set_link(selection.clone(), Some("https://a.b")),
                "unlink" => model.set_link(selection.clone(), None),
                "bullet" => model.set_list(selection.clone(), List::Bullet),
                "number" => model.set_list(selection.clone(), List::Number),
                "task" => model.set_list(selection.clone(), List::Task),
                "h2" => model.set_heading(selection.clone(), 2),
                "text" => model.set_heading(selection.clone(), 0),
                name => {
                    let count: usize = name.strip_prefix("select").unwrap_or_else(|| panic!("{name}")).parse().unwrap();
                    selection = selection.start..selection.start + count;
                    None
                }
            }
        } else {
            let length = rest.chars().next().unwrap().len_utf8();
            let (typed, next) = rest.split_at(length);
            rest = next;
            model.input(selection.clone(), typed, style.take())
        };
        if let Some(change) = change {
            (model, selection) = (change.model, change.selection);
        }
    }
    model.source
}

#[test]
fn typing_writes_plain_markdown() {
    let cases = [
        // Paragraphs
        ("|", "Hello world", "Hello world"),
        ("|", "one<enter>two<enter><enter>three", "one\n\ntwo\n\nthree"),
        ("one|\n\ntwo\n", "<enter>new", "one\n\nnew\n\ntwo\n"),
        ("one|\n\ntwo\n", "<enter>", "one\n\ntwo\n"),
        ("on|e\n", "<enter>", "on\n\ne\n"),
        ("on|e\n", "<enter><back>", "one\n"),
        ("one|", "<line>two", "one\\\ntwo"),
        ("one\n\n|two\n", "<back>", "onetwo\n"),
        ("one|\n\ntwo\n", "<del>", "onetwo\n"),
        ("one two|\n", "<word>", "one \n"),
        ("|one\n", "<all><back>new", "new\n"),
        ("한글|\n", " 입력", "한글 입력\n"),
        // What would mean something is escaped
        ("|", "1 * 2 * 3", "1 * 2 * 3"),
        ("a|", " <b", "a <b"),
        // Lists
        ("|", "- one<enter>two<enter><enter>text", "- one\n- two\n\ntext"),
        ("- one\n- two|\n", "<enter>three", "- one\n- two\n- three\n"),
        ("- one\n- two|\n", "<enter><tab>three", "- one\n- two\n  - three\n"),
        ("- one\n- |two\n", "<tab>", "- one\n  - two\n"),
        ("- one\n  - |two\n", "<backtab>", "- one\n- two\n"),
        ("1. one|\n", "<enter>two<enter>three", "1. one\n2. two\n3. three\n"),
        ("- [x] done|\n", "<enter>next", "- [x] done\n- [ ] next\n"),
        ("- one\n- |two\n", "<back>", "- one\n\ntwo\n"),
        ("> one|\n", "<enter>two", "> one\n>\n> two\n"),
        ("|", "[] task", "- [ ] task"),
        ("|", "1. first", "1. first"),
        ("one\n\ntwo|\n", "<all><bullet>", "- one\n\n- two\n"),
        ("|one\n", "<number>", "1. one\n"),
        ("- |one\n- two\n", "<task>", "- [ ] one\n- two\n"),
        ("- |one\n- two\n", "<bullet>", "one\n\n- two\n"),
        // Headings
        ("|", "## Title<enter>text", "## Title\n\ntext"),
        ("|Title\ntext\n", "<h2>", "## Title text\n"),
        ("## |Title\n", "<text>", "Title\n"),
        ("Title|\n===\n", " two", "Title two\n===\n"),
        ("## |Title\n", "<back>", "Title\n"),
        // Styles
        ("a |word b\n", "<select4><bold>", "a **word** b\n"),
        ("a |word b\n", "<select5><bold>", "a **word** b\n"),
        ("a **|word** b\n", "<select4><bold>", "a word b\n"),
        ("a |word b\n", "<select4><bold><italic>", "a ***word*** b\n"),
        ("a |word b\n", "<select4><code>", "a `word` b\n"),
        ("a |word b\n", "<select4><link>", "a [word](https://a.b) b\n"),
        ("a [|word](x) b\n", "<select4><unlink>", "a word b\n"),
        ("|", "a <bold>word", "a **word**"),
        ("|", "a **word** b", "a **word** b"),
        ("|", "a *word* b", "a *word* b"),
        ("|", "a `word` b", "a `word` b"),
        ("|", "a [word](x) b", "a [word](x) b"),
        ("a **word|** b\n", "s", "a **words** b\n"),
        ("a `word|` b\n", "s", "a `word`s b\n"),
        ("|\"말\"은\n", "<select3><bold>", "\"**말**\"은\n"),
        // Code and tables
        ("|", "```code<enter>  more", "```\ncode\n  more\n```"),
        ("```\ncode|\n```\n", "<below>text", "```\ncode\n```\n\ntext\n"),
    ];
    let mut failures = Failures::default();
    for (source, keys, expected) in cases {
        for windows in [false, true] {
            let end = |text: &str| if windows { text.replace('\n', "\r\n") } else { text.to_owned() };
            let got = play(&end(source), keys);
            // A text without a line end does not say which kind it uses.
            let expected = if windows && source.contains('\n') { end(expected) } else { expected.to_owned() };
            failures.check(got == expected, || format!("{source:?} + {keys} -> {got:?}, not {expected:?}"));
        }
    }
}

#[test]
fn tables_and_pasted_text() {
    let table = "| a | b |\n|---|---|\n| 1 | 2 |\n\nend\n";
    let before = model(table);
    let at = before.display_at(table.find('1').unwrap());
    let next = before.key(Key::Tab, at..at).unwrap();
    assert_eq!(next.selection.start, before.display_at(table.find('2').unwrap()));
    let typed = next.model.input(next.selection, "|", None).unwrap();
    assert_eq!(typed.model.source, table.replace("| 2 |", "| \\|2 |"));
    let below = before.key(Key::Enter, at..at).unwrap();
    let typed = below.model.input(below.selection, "x", None).unwrap();
    assert_eq!(typed.model.source, table.replace("\n\nend", "\n\nx\n\nend"));
    let pasted = before.paste(at..at, "x\ny|").unwrap();
    assert_eq!(pasted.model.source, table.replace("| 1 |", "| x y\\|1 |"));

    let list = model("- one\n- two\n");
    let end = list.display_at(5);
    let pasted = list.paste(end..end, " **more**\nline").unwrap();
    assert_eq!(pasted.model.source, "- one **more**\n  line\n- two\n");

    let tasks = model("- [ ] one\n- [x] two\n");
    let first = tasks.toggle_task(2).unwrap().model;
    assert_eq!(first.source, "- [x] one\n- [x] two\n");
    assert_eq!(first.toggle_task(2).unwrap().model.source, tasks.source);
}
