use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let method = source
        .find("\nvoid CellBuffer::BasicInsertString(")
        .expect("original Scintilla text insertion");
    let start = method
        + source[method..]
            .find("\n\tconstexpr size_t PositionBlockSize = 128;")
            .expect("original Scintilla insertion line planner");
    let end = start
        + source[start..]
            .find("\n\tif (maintainingIndex) {")
            .expect("end of original Scintilla insertion line planner");
    fs::write(
        output.join("notex_reference_cell_insert_lines.inc"),
        &source[start..end],
    )
    .expect("write original Scintilla insertion line planner fixture");
    for (name, snippet) in [
        ("notex_cell_insert_lines_declarations.inc", DECLARATIONS),
        ("notex_cell_insert_lines_adapter.inc", REPLACEMENT),
    ] {
        fs::write(output.join(name), snippet).expect("write migrated Scintilla insertion planner");
    }
    source.replace_range(start..end, REPLACEMENT);
    source.insert_str(method, DECLARATIONS);
    if !source.contains("#include <exception>") {
        let headers = source
            .find("#include <stdexcept>")
            .expect("original Scintilla exception headers");
        source.insert_str(headers, "#include <exception>\n");
    }
}

const DECLARATIONS: &str = r#"
namespace {

enum class NotexInsertOperation : int { Bulk, Insert, Patch, Remove };
using NotexInsertReplay = bool (*)(void *, NotexInsertOperation, const Sci::Position *, size_t) noexcept;
extern "C" void notex_cell_plan_insert_lines(const char *, size_t, Sci::Position, unsigned char,
	unsigned char, unsigned char, unsigned char, bool, void *, NotexInsertReplay) noexcept;

}
"#;

const REPLACEMENT: &str = r#"
	const Sci::Line lineStart = lineInsert;
	struct Context {
		CellBuffer &cells;
		Sci::Line &lineInsert;
		bool atLineStart;
		bool &simpleInsertion;
		std::exception_ptr failure;
	};
	Context context{*this, lineInsert, atLineStart, simpleInsertion, {}};
	const auto replay = [](void *opaque, NotexInsertOperation operation,
		const Sci::Position *positions, size_t count) noexcept {
		auto &context = *static_cast<Context *>(opaque);
		try {
			switch (operation) {
			case NotexInsertOperation::Bulk:
				context.cells.plv->InsertLines(context.lineInsert, positions, count, context.atLineStart);
				context.lineInsert += count;
				break;
			case NotexInsertOperation::Insert:
				context.cells.InsertLine(context.lineInsert, positions[0], context.atLineStart);
				++context.lineInsert;
				break;
			case NotexInsertOperation::Patch:
				context.cells.plv->SetLineStart(context.lineInsert - 1, positions[0]);
				context.simpleInsertion = false;
				break;
			case NotexInsertOperation::Remove:
				context.cells.RemoveLine(context.lineInsert - 1);
				context.simpleInsertion = false;
				break;
			}
			return true;
		} catch (...) {
			context.failure = std::current_exception();
			return false;
		}
	};
	const bool unicodeLineEnds = utf8LineEnds == LineEndType::Unicode;
	const unsigned char afterSecond = unicodeLineEnds && !UTF8IsAscii(chAfter) ?
		substance.ValueAt(position + insertLength + 1) : 0;
	notex_cell_plan_insert_lines(s, insertLength, position, chBeforePrev, chPrev,
		chAfter, afterSecond, unicodeLineEnds, &context, replay);
	if (context.failure)
		std::rethrow_exception(context.failure);
"#;
