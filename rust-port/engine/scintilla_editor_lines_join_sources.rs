use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let first = source
        .find("\nvoid Editor::LinesJoin()")
        .expect("original Scintilla join lines method");
    let last = first
        + source[first..]
            .find("\n}\n")
            .expect("end of Scintilla join lines method")
        + 2;
    fs::write(
        output.join("notex_reference_editor_lines_join.inc"),
        &source[first..last],
    )
    .expect("write original Scintilla join lines fixture");
    fs::write(
        output.join("notex_editor_lines_join_bridge.inc"),
        REPLACEMENT.replace("Editor::LinesJoin()", "Editor::LinesJoinPort()"),
    )
    .expect("write migrated Scintilla join lines fixture");
    source.replace_range(first..last, REPLACEMENT);
}

const REPLACEMENT: &str = r#"
namespace {

struct NotexJoinRange {
	Sci::Position position;
	Sci::Position end;
};

struct NotexJoinEnding {
	Sci::Position width;
	unsigned char previous;
};

using NotexJoinRangeReader = NotexJoinRange (*)(void *, Sci::Line) noexcept;
using NotexJoinEndingReader = NotexJoinEnding (*)(void *, Sci::Position) noexcept;
using NotexJoinEdit = bool (*)(void *, Sci::Position, Sci::Position, bool) noexcept;
extern "C" void notex_editor_join_lines(void *, Sci::Line, NotexJoinRangeReader,
	NotexJoinEndingReader, NotexJoinEdit) noexcept;

}

void Editor::LinesJoin() {
	if (RangeContainsProtected(targetRange.start.Position(), targetRange.end.Position()))
		return;
	UndoGroup ug(pdoc);
	const Sci::Line line = pdoc->SciLineFromPosition(targetRange.start.Position());
	struct Context {
		Editor &editor;
		std::exception_ptr failure;
	} context{*this, {}};
	const auto readRange = +[](void *opaque, Sci::Line currentLine) noexcept -> NotexJoinRange {
		auto &context = *static_cast<Context *>(opaque);
		try {
			const auto position = context.editor.pdoc->LineEnd(currentLine);
			return {position, context.editor.targetRange.end.Position()};
		} catch (...) {
			context.failure = std::current_exception();
			return {};
		}
	};
	const auto readEnding = +[](void *opaque, Sci::Position position) noexcept -> NotexJoinEnding {
		const auto &editor = static_cast<Context *>(opaque)->editor;
		const auto previous = static_cast<unsigned char>(editor.pdoc->CharAt(position - 1));
		return {editor.pdoc->LenChar(position), previous};
	};
	const auto apply = +[](void *opaque, Sci::Position position, Sci::Position width, bool insertSpace) noexcept {
		auto &context = *static_cast<Context *>(opaque);
		auto &editor = context.editor;
		try {
			editor.targetRange.end.Add(-width);
			editor.pdoc->DeleteChars(position, width);
			if (insertSpace)
				editor.targetRange.end.Add(editor.pdoc->InsertString(position, " ", 1));
			return true;
		} catch (...) {
			context.failure = std::current_exception();
			return false;
		}
	};
	notex_editor_join_lines(&context, line, readRange, readEnding, apply);
	if (context.failure)
		std::rethrow_exception(context.failure);
}
"#;
