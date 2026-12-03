use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let first = source
        .find("\nvoid Document::DelCharBack(")
        .expect("original Scintilla delete-character-back");
    let last = first
        + source[first..]
            .find("\nint SCI_METHOD Document::GetLineIndentation(")
            .expect("end of Scintilla backspace policy");
    let previous_tab = source
        .find("\nconstexpr Sci::Position PreviousTab(")
        .expect("original Scintilla previous tab helper");
    let previous_tab_end = previous_tab
        + source[previous_tab..]
            .find("\n}\n")
            .expect("end of Scintilla previous tab helper")
        + 2;
    fs::write(
        output.join("notex_reference_document_backspace.inc"),
        [
            &source[previous_tab..previous_tab_end],
            &source[first..last],
        ]
        .concat(),
    )
    .expect("write original Scintilla backspace fixture");
    fs::write(
        output.join("notex_document_backspace_bridge.inc"),
        REPLACEMENT
            .replace("Document::DelCharBack(", "Document::DelCharBackPort(")
            .replace("Document::BackSpace(", "Document::BackSpacePort(")
            .replace(
                "\t\tDelCharBack(position);",
                "\t\tDelCharBackPort(position);",
            ),
    )
    .expect("write migrated Scintilla backspace fixture");
    source.replace_range(first..last, REPLACEMENT);
}

const REPLACEMENT: &str = r#"
namespace {

enum class NotexBackspaceLookup : unsigned {
	Line, LineStart, Column, Indentation, IndentSize, IsCrlf, PreviousCharacter
};
enum class NotexBackspaceAction : unsigned { Skip, Delete, Unindent };
struct NotexBackspacePlan {
	NotexBackspaceAction action;
	Sci::Line line;
	Sci::Position indentation;
};
struct NotexBackspaceRange {
	Sci::Position start;
	Sci::Position length;
};
using NotexBackspaceBoundary = bool (*)(void *, NotexBackspaceLookup, Sci::Position, Sci::Position *) noexcept;
extern "C" NotexBackspacePlan notex_document_backspace_plan(Sci::Position, bool, bool,
	void *, NotexBackspaceBoundary) noexcept;
extern "C" NotexBackspaceRange notex_document_backspace_range(Sci::Position, bool,
	void *, NotexBackspaceBoundary) noexcept;

struct NotexBackspaceContext {
	Document &document;
	std::exception_ptr failure;
};

bool BackspaceBoundary(void *opaque, NotexBackspaceLookup operation,
	Sci::Position value, Sci::Position *result) noexcept {
	auto &context = *static_cast<NotexBackspaceContext *>(opaque);
	try {
		auto &document = context.document;
		switch (operation) {
		case NotexBackspaceLookup::Line:
			*result = document.SciLineFromPosition(value);
			break;
		case NotexBackspaceLookup::LineStart:
			*result = document.LineStart(value);
			break;
		case NotexBackspaceLookup::Column:
			*result = document.GetColumn(value);
			break;
		case NotexBackspaceLookup::Indentation:
			*result = document.GetLineIndentation(value);
			break;
		case NotexBackspaceLookup::IndentSize:
			*result = document.IndentSize();
			break;
		case NotexBackspaceLookup::IsCrlf:
			*result = document.IsCrLf(value);
			break;
		case NotexBackspaceLookup::PreviousCharacter:
			*result = document.NextPosition(value, -1);
			break;
		}
		return true;
	} catch (...) {
		context.failure = std::current_exception();
		return false;
	}
}

}

void Document::DelCharBack(Sci::Position position) {
	NotexBackspaceContext context{*this, {}};
	const auto range = notex_document_backspace_range(position, dbcsCodePage != 0,
		&context, BackspaceBoundary);
	if (context.failure)
		std::rethrow_exception(context.failure);
	if (position > 0)
		DeleteChars(range.start, range.length);
}

Sci::Position Document::BackSpace(Sci::Position position, bool allowLineStartDeletion) {
	NotexBackspaceContext context{*this, {}};
	const auto plan = notex_document_backspace_plan(position, allowLineStartDeletion,
		backspaceUnindents, &context, BackspaceBoundary);
	if (context.failure)
		std::rethrow_exception(context.failure);
	switch (plan.action) {
	case NotexBackspaceAction::Delete:
		DelCharBack(position);
		break;
	case NotexBackspaceAction::Unindent:
		return SetLineIndentation(plan.line, plan.indentation);
	case NotexBackspaceAction::Skip:
		break;
	}
	return Sci::invalidPosition;
}
"#;
