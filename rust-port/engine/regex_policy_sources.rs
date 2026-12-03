use std::{fs, path::Path};

fn replace_body(source: &mut String, signature: &str, replacement: &str) {
    let start = source.find(signature).expect("original regex signature");
    assert!(!source[start + signature.len()..].contains(signature));
    let brace = start + source[start..].find('{').expect("regex method body");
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
    source.replace_range(brace..end.expect("balanced regex body"), replacement);
}

pub fn prepare(repository: &Path, manifest: &Path, output: &Path) -> std::path::PathBuf {
    let original = repository.join("boostregex/BoostRegExSearch.cxx");
    println!("cargo:rerun-if-changed={}", original.display());
    let mut source = fs::read_to_string(original)
        .expect("read Boost search adapter")
        .replace("\r\n", "\n");
    for name in [
        "regex_policy_ffi.h",
        "regex_search_policy.inc",
        "regex_format_ffi.h",
        "regex_format_bridge.h",
    ] {
        let path = manifest.join("engine").join(name);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, output.join(name)).expect("copy regex ABI adapter");
    }
    source.insert_str(0, "#include <exception>\n#include \"regex_policy_ffi.h\"\n#include \"regex_format_bridge.h\"\n");
    let formatter = "_match.format(static_cast<const CharT*>(CharTPtr(text)), boost::format_all)";
    assert_eq!(
        source.matches(formatter).count(),
        1,
        "review original replacement formatter call"
    );
    source = source.replace(
        formatter,
        "NotexRegexFormat(_match, static_cast<const CharT*>(CharTPtr(text)))",
    );
    let direction = "if (startPosition > endPosition\n\t\t\t|| (startPosition == endPosition && _lastDirection < 0))";
    assert_eq!(
        source.matches(direction).count(),
        1,
        "review original regex direction predicate"
    );
    source = source.replace(
        direction,
        "if (notex_regex_direction(startPosition, endPosition, _lastDirection) < 0)",
    );
    let start = source
        .find("\t\tconst int empty_match_style")
        .expect("original empty-match policy");
    let end = start
        + source[start..]
            .find("\t\tsearch._skip_windows_line_end_as_one_character")
            .expect("empty policy end");
    source.replace_range(start..end,
        "\t\tconst unsigned int emptyPolicy = notex_regex_empty_policy(static_cast<unsigned int>(sciSearchFlags),\n\t\t\t_lastMatch.isContinuationSearch(doc, startPosition, search._direction), _lastMatch.isEmpty());\n\t\tsearch._is_allowed_empty = (emptyPolicy & 1) != 0;\n\t\tsearch._is_allowed_empty_at_start_position = (emptyPolicy & 2) != 0;\n");
    replace_body(
        &mut source,
        "bool isContinuationSearch(const Document* document, Sci::Position startPosition, int direction)",
        "{ return notex_regex_is_continuation(document == _document, _documentModified, startPosition, _position, _endPositionForContinuationCheck, direction); }",
    );
    replace_body(
        &mut source,
        "void NotifyModified(Document* modifiedDocument, DocModification mh, void* /*userData*/) override",
        "{ NotexRegexContinuation state{_position, _endPosition, _endPositionForContinuationCheck, _documentModified};\nnotex_regex_modified(&state, modifiedDocument == _document, static_cast<unsigned int>(mh.modificationType), mh.position, mh.length);\n_endPositionForContinuationCheck = state.continuationEnd; _documentModified = state.modified; }",
    );
    let reader = "static_assert(static_cast<unsigned int>(Scintilla::ModificationFlags::InsertText) == 1 && static_cast<unsigned int>(Scintilla::ModificationFlags::DeleteText) == 2 && static_cast<unsigned int>(Scintilla::ModificationFlags::Undo) == 0x20 && static_cast<unsigned int>(Scintilla::ModificationFlags::Redo) == 0x40);\nnamespace {\nunsigned char RegexPolicyByte(void *doc, ptrdiff_t pos) noexcept { return static_cast<unsigned char>(static_cast<Document *>(doc)->CharAt(pos)); }\nptrdiff_t RegexPolicyNext(void *doc, ptrdiff_t pos) noexcept { return static_cast<Document *>(doc)->NextPosition(pos, 1); }\n}\n";
    let at = source
        .find("class BoostRegexSearch :")
        .expect("regex class insertion");
    source.insert_str(at, reader);
    replace_body(
        &mut source,
        "Sci::Position BoostRegexSearch::SearchParameters::nextCharacter(Sci::Position position) const",
        "{ return notex_regex_next_character(position, _skip_windows_line_end_as_one_character, _document, RegexPolicyByte, RegexPolicyNext); }",
    );
    replace_body(
        &mut source,
        "bool BoostRegexSearch::SearchParameters::isLineStart(Sci::Position position) const",
        "{ return notex_regex_line_boundary(position, _document->Length(), false, _document, RegexPolicyByte); }",
    );
    replace_body(
        &mut source,
        "bool BoostRegexSearch::SearchParameters::isLineEnd(Sci::Position position) const",
        "{ return notex_regex_line_boundary(position, _document->Length(), true, _document, RegexPolicyByte); }",
    );
    let declaration = "Match FindTextBackward(SearchParameters& search);";
    assert_eq!(source.matches(declaration).count(), 1);
    source = source.replace(
        declaration,
        &format!(
            "{declaration}\n\t\tMatch FindTextPolicy(SearchParameters& search, bool backward);"
        ),
    );
    replace_body(
        &mut source,
        "BoostRegexSearch::Match BoostRegexSearch::EncodingDependent<CharT, CharacterIterator>::FindTextForward(SearchParameters& search)",
        "{ return FindTextPolicy(search, false); }",
    );
    replace_body(
        &mut source,
        "BoostRegexSearch::Match BoostRegexSearch::EncodingDependent<CharT, CharacterIterator>::FindTextBackward(SearchParameters& search)",
        "{ return FindTextPolicy(search, true); }",
    );
    let policy_marker = "template <class CharT, class CharacterIterator>\nBoostRegexSearch::Match BoostRegexSearch::EncodingDependent<CharT, CharacterIterator>::FindTextForward";
    let at = source.find(policy_marker).expect("policy insertion point");
    source.insert_str(at, "#include \"regex_search_policy.inc\"\n");
    let path = output.join("notex_regex_search.cxx");
    fs::write(&path, source).expect("write regex policy adapter");
    let iterator = repository.join("boostregex/UTF8DocumentIterator.cxx");
    println!("cargo:rerun-if-changed={}", iterator.display());
    println!(
        "cargo:rerun-if-changed={}",
        repository
            .join("boostregex/UTF8DocumentIterator.h")
            .display()
    );
    let text = fs::read_to_string(iterator).expect("read original UTF-16 iterator");
    let start = text
        .find("using namespace Scintilla::Internal;")
        .expect("original iterator implementation");
    fs::write(output.join("regex_iterator_original.inc"), &text[start..])
        .expect("write independent iterator reference");
    path
}
