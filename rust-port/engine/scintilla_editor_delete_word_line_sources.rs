use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let first = source
        .find("\nint Editor::DelWordOrLine(")
        .expect("original Scintilla word and line deletion");
    let last = first
        + source[first..]
            .find("\n}\n")
            .expect("end of Scintilla word and line deletion")
        + 2;
    let original = &source[first..last];
    let range_start = original
        .find("\n\t\tRange rangeDelete;")
        .expect("original delete range planner");
    let range_end = original[range_start..]
        .find("\n\t\tif (!RangeContainsProtected(")
        .expect("original protected range guard")
        + range_start;
    let migrated = [&original[..range_start], PLAN, &original[range_end..]]
        .concat()
        .replace(
            "const bool leftwards = AnyOf(iMessage, Message::DelWordLeft, Message::DelLineLeft);",
            "const bool leftwards = notex_editor_delete_leftwards(static_cast<unsigned>(iMessage));",
        );
    assert!(migrated.contains("const bool leftwards = notex_editor_delete_leftwards"));
    fs::write(
        output.join("notex_reference_editor_delete_word_line.inc"),
        original,
    )
    .expect("write original Scintilla delete range fixture");
    let migrated = [BRIDGE, &migrated].concat();
    fs::write(
        output.join("notex_editor_delete_word_line_bridge.inc"),
        migrated.replace("Editor::DelWordOrLine(", "Editor::DelWordOrLinePort("),
    )
    .expect("write migrated Scintilla delete range fixture");
    source.replace_range(first..last, &migrated);
}

const BRIDGE: &str = r#"
namespace {

static_assert(static_cast<unsigned>(Message::DelWordLeft) == 2335);
static_assert(static_cast<unsigned>(Message::DelWordRight) == 2336);
static_assert(static_cast<unsigned>(Message::DelLineLeft) == 2395);
static_assert(static_cast<unsigned>(Message::DelLineRight) == 2396);
static_assert(static_cast<unsigned>(Message::DelWordRightEnd) == 2518);

enum class NotexDeleteBoundary : unsigned {
	PreviousWordStart, NextWordStart, NextWordEnd, LineStart, LineEnd
};

struct NotexDeleteRange {
	Sci::Position start;
	Sci::Position end;
};

using NotexDeleteBoundaryLookup = bool (*)(void *, NotexDeleteBoundary, Sci::Position, Sci::Position *) noexcept;
extern "C" bool notex_editor_delete_leftwards(unsigned) noexcept;
extern "C" NotexDeleteRange notex_editor_delete_range(unsigned, Sci::Position, void *, NotexDeleteBoundaryLookup) noexcept;

}
"#;

const PLAN: &str = r#"
		struct Context {
			Document &document;
			std::exception_ptr failure;
		} context{*pdoc, {}};
		const auto boundary = +[](void *opaque, NotexDeleteBoundary operation,
			Sci::Position position, Sci::Position *result) noexcept {
			auto &context = *static_cast<Context *>(opaque);
			try {
				const auto &document = context.document;
				switch (operation) {
				case NotexDeleteBoundary::PreviousWordStart:
					*result = document.NextWordStart(position, -1);
					break;
				case NotexDeleteBoundary::NextWordStart:
					*result = document.NextWordStart(position, 1);
					break;
				case NotexDeleteBoundary::NextWordEnd:
					*result = document.NextWordEnd(position, 1);
					break;
				case NotexDeleteBoundary::LineStart:
					*result = document.LineStartPosition(position);
					break;
				case NotexDeleteBoundary::LineEnd:
					*result = document.LineEndPosition(position);
					break;
				}
				return true;
			} catch (...) {
				context.failure = std::current_exception();
				return false;
			}
		};
		const auto rangeDelete = notex_editor_delete_range(static_cast<unsigned>(iMessage),
			sel.Range(r).caret.Position(), &context, boundary);
		if (context.failure)
			std::rethrow_exception(context.failure);
"#;
