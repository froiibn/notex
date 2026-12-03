use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let method = source
        .find("\nvoid Editor::LinesSplit(")
        .expect("original Scintilla split lines method");
    let first = method
        + source[method..]
            .find("\n\t\t\t\tSci::Position lengthInsertedTotal = 0;")
            .expect("original Scintilla wrapped-line insertions");
    let last = first
        + source[first..]
            .find("\n\t\t\t}")
            .expect("end of Scintilla wrapped-line insertions");
    fs::write(
        output.join("notex_reference_editor_lines_split.inc"),
        &source[first..last],
    )
    .expect("write original Scintilla split lines fixture");
    fs::write(output.join("notex_editor_lines_split_bridge.inc"), BRIDGE)
        .expect("write migrated Scintilla split lines bridge fixture");
    fs::write(output.join("notex_editor_lines_split_loop.inc"), LOOP)
        .expect("write migrated Scintilla split lines loop fixture");
    source.replace_range(first..last, LOOP);
    source.insert_str(method, BRIDGE);
}

const BRIDGE: &str = r#"
namespace {

using NotexWrapStart = bool (*)(void *, int, Sci::Position *) noexcept;
using NotexSplitInsert = Sci::Position (*)(void *, Sci::Position) noexcept;
extern "C" void notex_editor_split_line(void *, Sci::Position, NotexWrapStart, NotexSplitInsert) noexcept;

}
"#;

const LOOP: &str = r#"
				struct Context {
					Editor &editor;
					const LineLayout &layout;
					std::string_view eol;
					std::exception_ptr failure;
				} context{*this, *ll, eol, {}};
				const auto wrapStart = +[](void *opaque, int subLine, Sci::Position *offset) noexcept {
					const auto &layout = static_cast<Context *>(opaque)->layout;
					if (subLine >= layout.lines)
						return false;
					*offset = layout.LineStart(subLine);
					return true;
				};
				const auto insert = +[](void *opaque, Sci::Position position) noexcept -> Sci::Position {
					auto &context = *static_cast<Context *>(opaque);
					try {
						const auto length = context.editor.pdoc->InsertString(position, context.eol);
						context.editor.targetRange.end.Add(length);
						return length;
					} catch (...) {
						context.failure = std::current_exception();
						return -1;
					}
				};
				notex_editor_split_line(&context, posLineStart, wrapStart, insert);
				if (context.failure)
					std::rethrow_exception(context.failure);
"#;
