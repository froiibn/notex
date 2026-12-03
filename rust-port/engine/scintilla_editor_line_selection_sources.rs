use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let first = source
        .find("\nSelectionRange Editor::LineSelectionRange(")
        .expect("original Scintilla line selection range");
    let last = first
        + source[first..]
            .find("\n}\n")
            .expect("end of Scintilla line selection range")
        + 2;
    fs::write(
        output.join("notex_reference_editor_line_selection.inc"),
        &source[first..last],
    )
    .expect("write original Scintilla line selection fixture");
    fs::write(
        output.join("notex_editor_line_selection_bridge.inc"),
        REPLACEMENT.replace(
            "Editor::LineSelectionRange(",
            "Editor::LineSelectionRangePort(",
        ),
    )
    .expect("write migrated Scintilla line selection fixture");
    source.replace_range(first..last, REPLACEMENT);
}

const REPLACEMENT: &str = r#"
namespace {

struct NotexLineSelectionPosition {
	Sci::Position byte;
	Sci::Position virtualSpace;
};

struct NotexLineSelectionEndpoints {
	Sci::Position caret;
	Sci::Position anchor;
};

using NotexLineBoundary = Sci::Position (*)(const void *, Sci::Position, bool) noexcept;
extern "C" NotexLineSelectionEndpoints notex_editor_line_selection(NotexLineSelectionPosition,
	NotexLineSelectionPosition, const void *, NotexLineBoundary) noexcept;

}

SelectionRange Editor::LineSelectionRange(SelectionPosition caret, SelectionPosition anchor) const noexcept {
	const auto boundary = +[](const void *context, Sci::Position position, bool end) noexcept {
		const auto &document = *static_cast<const Document *>(context);
		return end ? document.LineEndPosition(position) : document.LineStartPosition(position);
	};
	const auto result = notex_editor_line_selection({caret.Position(), caret.VirtualSpace()},
		{anchor.Position(), anchor.VirtualSpace()}, pdoc, boundary);
	return SelectionRange(SelectionPosition(result.caret), SelectionPosition(result.anchor));
}
"#;
