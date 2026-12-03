use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let method = source
        .find("\nvoid Editor::ChangeCaseOfSelection(")
        .expect("original Scintilla selection case conversion");
    let first = method
        + source[method..]
            .find("\n\t\t\t\tsize_t firstDifference = 0;")
            .expect("original Scintilla case edit trimming");
    let last = first
        + source[first..]
            .find("\n\t\t\t\tconst Sci::Position insertPos")
            .expect("end of Scintilla case edit trimming");
    fs::write(
        output.join("notex_reference_editor_case_edit.inc"),
        &source[first..last],
    )
    .expect("write original Scintilla case edit fixture");
    fs::write(output.join("notex_editor_case_edit_bridge.inc"), BRIDGE)
        .expect("write migrated Scintilla case edit bridge fixture");
    fs::write(output.join("notex_editor_case_edit_trim.inc"), TRIM)
        .expect("write migrated Scintilla case edit trimming fixture");
    source.replace_range(first..last, TRIM);
    source.insert_str(method, BRIDGE);
}

const BRIDGE: &str = r#"
namespace {

struct NotexCaseEditTrim {
	size_t prefix;
	size_t suffix;
};

extern "C" NotexCaseEditTrim notex_editor_case_trim(const char *, size_t, const char *, size_t) noexcept;

}
"#;

const TRIM: &str = r#"
				const auto trim = notex_editor_case_trim(text.data(), text.size(), mapped.data(), mapped.size());
				const size_t firstDifference = trim.prefix;
				text.remove_prefix(trim.prefix);
				text.remove_suffix(trim.suffix);
				mapped.remove_prefix(trim.prefix);
				mapped.remove_suffix(trim.suffix);
"#;
