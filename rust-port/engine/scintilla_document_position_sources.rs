use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    for (signature, replacement) in [
        ("\nbool Document::InGoodUTF8(", GOOD_UTF8),
        (
            "\nSci::Position Document::MovePositionOutsideChar(",
            OUTSIDE,
        ),
        ("\nSci::Position Document::NextPosition(", NEXT),
        (
            "\nSci_Position SCI_METHOD Document::GetRelativePosition(",
            RELATIVE,
        ),
        (
            "\nSci::Position Document::GetRelativePositionUTF16(",
            RELATIVE_UTF16,
        ),
    ] {
        let first = source
            .find(signature)
            .expect("original Scintilla document position method");
        let last = first
            + source[first..]
                .find("\n}\n")
                .expect("end of original Scintilla document position method")
            + 2;
        original.push_str(&source[first..last]);
        original.push('\n');
        source.replace_range(first..last, replacement);
    }
    fs::write(
        output.join("notex_reference_document_position.inc"),
        original,
    )
    .expect("write original Scintilla document position fixture");
}

const GOOD_UTF8: &str = r#"
namespace {

struct NotexDocumentByteView {
	const char *left;
	size_t leftLength;
	const char *right;
	size_t rightLength;
};

extern "C" bool notex_document_in_good_utf8(NotexDocumentByteView, Sci::Position,
	Sci::Position *, Sci::Position *) noexcept;
extern "C" Sci::Position notex_document_next_position(NotexDocumentByteView, int, Sci::Position, int) noexcept;
extern "C" Sci::Position notex_document_position_outside_char(NotexDocumentByteView,
	int, Sci::Position, Sci::Position, bool) noexcept;
extern "C" Sci::Position notex_document_position_relative(NotexDocumentByteView,
	int, Sci::Position, Sci::Position, bool) noexcept;

NotexDocumentByteView DocumentByteView(const CellBuffer &buffer) noexcept {
	const auto view = buffer.AllView();
	const size_t rightLength = view.length - view.length1;
	const char *right = rightLength ? view.segment2 + view.length1 : nullptr;
	return {view.segment1, view.length1, right, rightLength};
}

}

bool Document::InGoodUTF8(Sci::Position position, Sci::Position &start, Sci::Position &end) const noexcept {
	return notex_document_in_good_utf8(DocumentByteView(cb), position, &start, &end);
}
"#;

const OUTSIDE: &str = r#"
Sci::Position Document::MovePositionOutsideChar(Sci::Position position, Sci::Position direction, bool checkLineEnd) const noexcept {
	return notex_document_position_outside_char(DocumentByteView(cb), dbcsCodePage, position, direction, checkLineEnd);
}
"#;

const NEXT: &str = r#"
Sci::Position Document::NextPosition(Sci::Position position, int direction) const noexcept {
	return notex_document_next_position(DocumentByteView(cb), dbcsCodePage, position, direction);
}
"#;

const RELATIVE: &str = r#"
Sci_Position SCI_METHOD Document::GetRelativePosition(Sci_Position start, Sci_Position offset) const {
	return notex_document_position_relative(DocumentByteView(cb), dbcsCodePage, start, offset, false);
}
"#;

const RELATIVE_UTF16: &str = r#"
Sci::Position Document::GetRelativePositionUTF16(Sci::Position start, Sci::Position offset) const noexcept {
	return notex_document_position_relative(DocumentByteView(cb), dbcsCodePage, start, offset, true);
}
"#;
