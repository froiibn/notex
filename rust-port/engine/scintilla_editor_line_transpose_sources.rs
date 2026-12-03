use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let method = source
        .find("\nvoid Editor::LineTranspose()")
        .expect("original Scintilla line transpose method");
    let first = method
        + source[method..]
            .find("\n\t\tpdoc->DeleteChars(startCurrent")
            .expect("original Scintilla transpose edits");
    let last = first
        + source[first..]
            .find("\n\t\t// Move caret to start of current line")
            .expect("end of Scintilla transpose edits");
    fs::write(
        output.join("notex_reference_editor_line_transpose.inc"),
        &source[first..last],
    )
    .expect("write original Scintilla transpose fixture");
    fs::write(
        output.join("notex_editor_line_transpose_bridge.inc"),
        BRIDGE,
    )
    .expect("write migrated Scintilla transpose bridge fixture");
    fs::write(output.join("notex_editor_line_transpose_loop.inc"), LOOP)
        .expect("write migrated Scintilla transpose loop fixture");
    source.replace_range(first..last, LOOP);
    source.insert_str(method, BRIDGE);
}

const BRIDGE: &str = r#"
namespace {

using NotexTransposeDelete = bool (*)(void *, Sci::Position, Sci::Position) noexcept;
using NotexTransposeInsert = Sci::Position (*)(void *, Sci::Position, bool) noexcept;
extern "C" Sci::Position notex_editor_transpose_lines(void *, Sci::Position, Sci::Position,
	Sci::Position, Sci::Position, NotexTransposeDelete, NotexTransposeInsert) noexcept;

}
"#;

const LOOP: &str = r#"
		struct Context {
			Editor &editor;
			std::string_view previous;
			std::string_view current;
			std::exception_ptr failure;
		} context{*this, linePrevious, lineCurrent, {}};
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
		const auto insert = +[](void *opaque, Sci::Position position, bool current) noexcept -> Sci::Position {
			auto &context = *static_cast<Context *>(opaque);
			try {
				return context.editor.pdoc->InsertString(position, current ? context.current : context.previous);
			} catch (...) {
				context.failure = std::current_exception();
				return -1;
			}
		};
		startCurrent = notex_editor_transpose_lines(&context, startPrevious, startCurrent,
			linePrevious.size(), lineCurrent.size(), remove, insert);
		if (context.failure)
			std::rethrow_exception(context.failure);
"#;
