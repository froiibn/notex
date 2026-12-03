use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let first = source
        .find("\nvoid CellBuffer::ResetLineEnds() {")
        .expect("original Scintilla line-index rebuild");
    let last = first
        + source[first..]
            .find("\nnamespace {")
            .expect("end of original Scintilla line-index rebuild");
    fs::write(
        output.join("notex_reference_cell_line_end_reset.inc"),
        &source[first..last],
    )
    .expect("write original Scintilla line-index rebuild fixture");
    fs::write(
        output.join("notex_reference_cell_line_end_reset_adapter.inc"),
        REPLACEMENT,
    )
    .expect("write migrated Scintilla line-index rebuild fixture");
    source.replace_range(first..last, REPLACEMENT);
    let headers = source
        .find("#include <stdexcept>")
        .expect("original Scintilla exception headers");
    source.insert_str(headers, "#include <exception>\n");
}

const REPLACEMENT: &str = r#"
namespace {

struct NotexLineEnd {
	Sci::Position position;
	bool patch;
};

using NotexLineEndReplay = bool (*)(void *, const NotexLineEnd *, size_t) noexcept;
extern "C" void notex_cell_rebuild_line_ends(const char *, size_t, const char *, size_t,
	bool, void *, NotexLineEndReplay) noexcept;

}

void CellBuffer::ResetLineEnds() {
	const Sci::Line lines = plv->Lines();
	plv->Init();
	plv->AllocateLines(lines);
	const Sci::Position length = Length();
	plv->InsertText(0, length);
	if (!length)
		return;

	struct Context {
		CellBuffer &cells;
		Sci::Line lineInsert;
		std::exception_ptr failure;
	};
	Context context{*this, 1, {}};
	const auto replay = [](void *opaque, const NotexLineEnd *events, size_t count) noexcept {
		auto &context = *static_cast<Context *>(opaque);
		try {
			for (size_t index = 0; index < count; ++index) {
				const NotexLineEnd &event = events[index];
				if (event.patch) {
					context.cells.plv->SetLineStart(context.lineInsert - 1, event.position);
				} else {
					context.cells.InsertLine(context.lineInsert, event.position, true);
					++context.lineInsert;
				}
			}
			return true;
		} catch (...) {
			context.failure = std::current_exception();
			return false;
		}
	};

	const SplitView view = AllView();
	const size_t rightLength = view.length - view.length1;
	const char *right = rightLength ? view.segment2 + view.length1 : nullptr;
	notex_cell_rebuild_line_ends(view.segment1, view.length1, right, rightLength,
		utf8LineEnds == LineEndType::Unicode, &context, replay);
	if (context.failure)
		std::rethrow_exception(context.failure);
}
"#;
