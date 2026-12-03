use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let method = source
        .find("\nvoid Editor::LineReverse()")
        .expect("original Scintilla line reverse method");
    let first = method
        + source[method..]
            .find("\n\tfor (Sci::Line i=(lineDiff+1)/2-1;")
            .expect("original Scintilla reverse line pairs");
    let last = first
        + source[first..]
            .find("\n\t// Wholly select all affected lines")
            .expect("end of Scintilla reverse line pairs");
    fs::write(
        output.join("notex_reference_editor_line_reverse.inc"),
        &source[first..last],
    )
    .expect("write original Scintilla reverse lines fixture");
    fs::write(output.join("notex_editor_line_reverse_bridge.inc"), BRIDGE)
        .expect("write migrated Scintilla reverse lines bridge fixture");
    fs::write(output.join("notex_editor_line_reverse_loop.inc"), LOOP)
        .expect("write migrated Scintilla reverse lines loop fixture");
    source.replace_range(first..last, LOOP);
    source.insert_str(method, BRIDGE);
}

const BRIDGE: &str = r#"
namespace {

struct NotexReverseLinePair {
	Sci::Position startFirst;
	Sci::Position startSecond;
	Sci::Position lengthFirst;
	Sci::Position lengthSecond;
};

using NotexReverseRead = bool (*)(void *, Sci::Line, Sci::Line, NotexReverseLinePair *) noexcept;
using NotexReverseDelete = bool (*)(void *, Sci::Position, Sci::Position) noexcept;
using NotexReverseInsert = bool (*)(void *, Sci::Position, bool) noexcept;
extern "C" void notex_editor_reverse_lines(void *, Sci::Line, Sci::Line, NotexReverseRead,
	NotexReverseDelete, NotexReverseInsert) noexcept;

}
"#;

const LOOP: &str = r#"
	struct Context {
		Editor &editor;
		std::string lineFirst;
		std::string lineSecond;
		std::exception_ptr failure;
	} context{*this, {}, {}, {}};
	const auto read = +[](void *opaque, Sci::Line first, Sci::Line second, NotexReverseLinePair *pair) noexcept {
		auto &context = *static_cast<Context *>(opaque);
		auto &editor = context.editor;
		try {
			const auto startSecond = editor.pdoc->LineStart(second);
			const auto startFirst = editor.pdoc->LineStart(first);
			context.lineSecond = editor.RangeText(startSecond, editor.pdoc->LineEnd(second));
			context.lineFirst = editor.RangeText(startFirst, editor.pdoc->LineEnd(first));
			*pair = {startFirst, startSecond, static_cast<Sci::Position>(context.lineFirst.size()),
				static_cast<Sci::Position>(context.lineSecond.size())};
			return true;
		} catch (...) {
			context.failure = std::current_exception();
			return false;
		}
	};
	const auto remove = +[](void *opaque, Sci::Position position, Sci::Position length) noexcept {
		auto &context = *static_cast<Context *>(opaque);
		try {
			context.editor.pdoc->DeleteChars(position, length);
			return true;
		} catch (...) {
			context.failure = std::current_exception();
			return false;
		}
	};
	const auto insert = +[](void *opaque, Sci::Position position, bool first) noexcept {
		auto &context = *static_cast<Context *>(opaque);
		try {
			context.editor.pdoc->InsertString(position, first ? context.lineFirst : context.lineSecond);
			return true;
		} catch (...) {
			context.failure = std::current_exception();
			return false;
		}
	};
	notex_editor_reverse_lines(&context, lineStart, lineEnd, read, remove, insert);
	if (context.failure)
		std::rethrow_exception(context.failure);
"#;
