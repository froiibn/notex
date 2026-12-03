use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    for (signature, replacement) in [
        ("\nSci::Position Document::VCHomePosition(", HOME),
        ("\nbool Document::IsWhiteLine(", WHITE),
        ("\nSci::Position Document::ParaUp(", UP),
        ("\nSci::Position Document::ParaDown(", DOWN),
    ] {
        let first = source
            .find(signature)
            .expect("original Scintilla paragraph navigation");
        let last = first
            + source[first..]
                .find("\n}\n")
                .expect("end of original Scintilla paragraph navigation")
            + 2;
        original.push_str(&source[first..last]);
        original.push('\n');
        source.replace_range(first..last, replacement);
    }
    fs::write(
        output.join("notex_reference_document_paragraph.inc"),
        original,
    )
    .expect("write original Scintilla paragraph navigation fixture");
}

const HOME: &str = r#"
namespace {

struct NotexLineRange {
	Sci::Position start;
	Sci::Position end;
};

using NotexLineAt = NotexLineRange (*)(void *, Sci::Line) noexcept;
extern "C" Sci::Position notex_document_leading_end(const char *, size_t, const char *, size_t,
	NotexLineRange) noexcept;
extern "C" Sci::Position notex_document_paragraph(const char *, size_t, const char *, size_t,
	Sci::Position, Sci::Line, Sci::Line, bool, void *, NotexLineAt) noexcept;

Sci::Position ParagraphLeadingEnd(const SplitView &view, NotexLineRange line) noexcept {
	const size_t rightLength = view.length - view.length1;
	const char *right = rightLength ? view.segment2 + view.length1 : nullptr;
	return notex_document_leading_end(view.segment1, view.length1, right, rightLength, line);
}

struct ParagraphContext {
	const Document &document;
	std::exception_ptr failure;
};

NotexLineRange ParagraphLineAt(void *opaque, Sci::Line line) noexcept {
	auto &context = *static_cast<ParagraphContext *>(opaque);
	try {
		return {context.document.LineStart(line), context.document.LineEnd(line)};
	} catch (...) {
		context.failure = std::current_exception();
		return {-1, -1};
	}
}

Sci::Position NavigateParagraph(const Document &document, const SplitView &view,
	Sci::Position position, bool down) {
	const size_t rightLength = view.length - view.length1;
	const char *right = rightLength ? view.segment2 + view.length1 : nullptr;
	ParagraphContext context{document, {}};
	const auto result = notex_document_paragraph(view.segment1, view.length1, right, rightLength,
		position, document.SciLineFromPosition(position), document.LinesTotal(), down, &context, ParagraphLineAt);
	if (context.failure)
		std::rethrow_exception(context.failure);
	return result;
}

}

Sci::Position Document::VCHomePosition(Sci::Position position) const {
	const Sci::Line line = SciLineFromPosition(position);
	const Sci::Position start = LineStart(line);
	const auto leading = ParagraphLeadingEnd(cb.AllView(), {start, LineEnd(line)});
	return position == leading ? start : leading;
}
"#;

const WHITE: &str = r#"
bool Document::IsWhiteLine(Sci::Line line) const {
	const Sci::Position start = LineStart(line);
	const Sci::Position end = LineEnd(line);
	return ParagraphLeadingEnd(cb.AllView(), {start, end}) >= end;
}
"#;

const UP: &str = r#"
Sci::Position Document::ParaUp(Sci::Position position) const {
	return NavigateParagraph(*this, cb.AllView(), position, false);
}
"#;

const DOWN: &str = r#"
Sci::Position Document::ParaDown(Sci::Position position) const {
	return NavigateParagraph(*this, cb.AllView(), position, true);
}
"#;
