use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let first = source
        .find("\nvoid Editor::WordSelection(")
        .expect("original Scintilla word selection");
    let last = first
        + source[first..]
            .find("\n}\n")
            .expect("end of Scintilla word selection")
        + 2;
    fs::write(
        output.join("notex_reference_editor_word_selection.inc"),
        &source[first..last],
    )
    .expect("write original Scintilla word selection fixture");
    fs::write(
        output.join("notex_editor_word_selection_bridge.inc"),
        REPLACEMENT.replace("Editor::WordSelection(", "Editor::WordSelectionPort("),
    )
    .expect("write migrated Scintilla word selection fixture");
    source.replace_range(first..last, REPLACEMENT);
}

const REPLACEMENT: &str = r#"
namespace {

enum class NotexWordSelectionLookup : unsigned {
	LineEnd, LineStart, CharacterBefore, CharacterAfter, WordStart, WordEnd
};

struct NotexWordSelectionEndpoints {
	Sci::Position caret;
	Sci::Position anchor;
};

using NotexWordSelectionBoundary = bool (*)(void *, NotexWordSelectionLookup,
	Sci::Position, Sci::Position *) noexcept;
extern "C" NotexWordSelectionEndpoints notex_editor_word_selection(Sci::Position,
	Sci::Position, Sci::Position, Sci::Position, void *, NotexWordSelectionBoundary) noexcept;

}

void Editor::WordSelection(Sci::Position position) {
	struct Context {
		Document &document;
		std::exception_ptr failure;
	} context{*pdoc, {}};
	const auto boundary = +[](void *opaque, NotexWordSelectionLookup operation,
		Sci::Position value, Sci::Position *result) noexcept {
		auto &context = *static_cast<Context *>(opaque);
		try {
			const auto &document = context.document;
			switch (operation) {
			case NotexWordSelectionLookup::LineEnd:
				*result = document.IsLineEndPosition(value);
				break;
			case NotexWordSelectionLookup::LineStart:
				*result = document.LineStartPosition(value);
				break;
			case NotexWordSelectionLookup::CharacterBefore:
				*result = document.MovePositionOutsideChar(value, -1);
				break;
			case NotexWordSelectionLookup::CharacterAfter:
				*result = document.MovePositionOutsideChar(value, 1);
				break;
			case NotexWordSelectionLookup::WordStart:
				*result = document.ExtendWordSelect(value, -1);
				break;
			case NotexWordSelectionLookup::WordEnd:
				*result = document.ExtendWordSelect(value, 1);
				break;
			}
			return true;
		} catch (...) {
			context.failure = std::current_exception();
			return false;
		}
	};
	const auto range = notex_editor_word_selection(position, wordSelectAnchorStartPos,
		wordSelectAnchorEndPos, originalAnchorPos, &context, boundary);
	if (context.failure)
		std::rethrow_exception(context.failure);
	TrimAndSetSelection(range.caret, range.anchor);
}
"#;
