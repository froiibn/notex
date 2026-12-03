use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let first = source
        .find("\nvoid Editor::LineSelection(")
        .expect("original Scintilla margin line selection");
    let last = first
        + source[first..]
            .find("\n}\n")
            .expect("end of Scintilla margin line selection")
        + 2;
    fs::write(
        output.join("notex_reference_editor_margin_line_selection.inc"),
        &source[first..last],
    )
    .expect("write original Scintilla margin line selection fixture");
    fs::write(
        output.join("notex_editor_margin_line_selection_bridge.inc"),
        REPLACEMENT.replace("Editor::LineSelection(", "Editor::LineSelectionPort("),
    )
    .expect("write migrated Scintilla margin line selection fixture");
    source.replace_range(first..last, REPLACEMENT);
}

const REPLACEMENT: &str = r#"
namespace {

enum class NotexMarginLineLookup : unsigned {
	DocumentLine, DocumentStart, DisplayStart, DisplayEnd, OutsideCharacter
};

struct NotexMarginLineEndpoints {
	Sci::Position caret;
	Sci::Position anchor;
};

using NotexMarginLineBoundary = bool (*)(void *, NotexMarginLineLookup,
	Sci::Position, Sci::Position *) noexcept;
extern "C" NotexMarginLineEndpoints notex_editor_margin_line_selection(Sci::Position,
	Sci::Position, bool, void *, NotexMarginLineBoundary) noexcept;

}

void Editor::LineSelection(Sci::Position caret, Sci::Position anchor, bool wholeLine) {
	struct Context {
		Editor &editor;
		std::exception_ptr failure;
	} context{*this, {}};
	const auto boundary = +[](void *opaque, NotexMarginLineLookup operation,
		Sci::Position position, Sci::Position *result) noexcept {
		auto &context = *static_cast<Context *>(opaque);
		try {
			auto &editor = context.editor;
			switch (operation) {
			case NotexMarginLineLookup::DocumentLine:
				*result = editor.pdoc->SciLineFromPosition(position);
				break;
			case NotexMarginLineLookup::DocumentStart:
				*result = editor.pdoc->LineStart(position);
				break;
			case NotexMarginLineLookup::DisplayStart:
				*result = editor.StartEndDisplayLine(position, true);
				break;
			case NotexMarginLineLookup::DisplayEnd:
				*result = editor.StartEndDisplayLine(position, false);
				break;
			case NotexMarginLineLookup::OutsideCharacter:
				*result = editor.pdoc->MovePositionOutsideChar(position, 1);
				break;
			}
			return true;
		} catch (...) {
			context.failure = std::current_exception();
			return false;
		}
	};
	const auto range = notex_editor_margin_line_selection(caret, anchor, wholeLine, &context, boundary);
	if (context.failure)
		std::rethrow_exception(context.failure);
	TrimAndSetSelection(range.caret, range.anchor);
}
"#;
