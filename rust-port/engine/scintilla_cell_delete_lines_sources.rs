use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let method = source
        .find("\nvoid CellBuffer::BasicDeleteChars(")
        .expect("original Scintilla text deletion");
    let start = method
        + source[method..]
            .find("\n\t\tunsigned char ch = chNext;")
            .expect("original Scintilla deletion line scan");
    let end = start
        + source[start..]
            .find("\n\t\t// May have to fix up end")
            .expect("end of original Scintilla deletion line scan");
    fs::write(
        output.join("notex_reference_cell_delete_lines.inc"),
        &source[start..end],
    )
    .expect("write original Scintilla deletion line scan fixture");
    for (name, snippet) in [
        ("notex_cell_delete_lines_declarations.inc", DECLARATIONS),
        ("notex_cell_delete_lines_adapter.inc", REPLACEMENT),
    ] {
        fs::write(output.join(name), snippet).expect("write migrated Scintilla deletion scan");
    }
    source.replace_range(start..end, REPLACEMENT);
    source.insert_str(method, DECLARATIONS);
}

const DECLARATIONS: &str = r#"
namespace {

extern "C" size_t notex_cell_count_deleted_lines(const char *, size_t, const char *, size_t,
	size_t, size_t, bool, bool) noexcept;

}
"#;

const REPLACEMENT: &str = r#"
		const SplitView view = AllView();
		const size_t rightLength = view.length - view.length1;
		const char *right = rightLength ? view.segment2 + view.length1 : nullptr;
		const size_t removed = notex_cell_count_deleted_lines(view.segment1, view.length1, right, rightLength,
			position, deleteLength, ignoreNL, utf8LineEnds == LineEndType::Unicode);
		for (size_t index = 0; index < removed; ++index) {
			RemoveLine(lineRemove);
		}
"#;
