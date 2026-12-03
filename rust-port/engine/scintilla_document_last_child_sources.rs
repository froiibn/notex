use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let subordinate = source
        .find("\nconstexpr bool IsSubordinate(")
        .expect("original Scintilla fold-subordination helper");
    let subordinate_end = subordinate
        + source[subordinate..]
            .find("\n}\n")
            .expect("end of Scintilla fold-subordination helper")
        + 2;
    let first = source
        .find("\nSci::Line Document::GetLastChild(")
        .expect("original Scintilla fold descendant lookup");
    let last = first
        + source[first..]
            .find("\n}\n")
            .expect("end of Scintilla fold descendant lookup")
        + 2;
    let mut original = source[subordinate..subordinate_end].to_owned();
    original.push('\n');
    original.push_str(&source[first..last]);
    fs::write(
        output.join("notex_reference_document_last_child.inc"),
        original,
    )
    .expect("write original Scintilla fold descendant fixture");
    source.replace_range(first..last, REPLACEMENT);
    source.replace_range(subordinate..subordinate_end, "");
}

const REPLACEMENT: &str = r#"
namespace {

using NotexFoldLevel = int (*)(void *, Sci::Line) noexcept;
using NotexStyleFold = int (*)(void *, Sci::Line, Sci::Line) noexcept;
extern "C" Sci::Line notex_document_last_child(void *, NotexFoldLevel, NotexStyleFold,
	Sci::Line, int, Sci::Line, Sci::Line) noexcept;

struct NotexFoldContext {
	Document &document;
	std::exception_ptr failure;
};

int ReadFoldLevel(void *opaque, Sci::Line line) noexcept {
	const auto &document = static_cast<NotexFoldContext *>(opaque)->document;
	return static_cast<int>(document.GetFoldLevel(line));
}

int StyleFoldLines(void *opaque, Sci::Line child, Sci::Line budget) noexcept {
	auto &context = *static_cast<NotexFoldContext *>(opaque);
	try {
		const Sci::Position need = context.document.LineStart(child + 2);
		if (need <= context.document.GetEndStyled())
			return 0;
		context.document.EnsureStyledTo(context.document.LineStart(child + budget + 1));
		return 1;
	} catch (...) {
		context.failure = std::current_exception();
		return -1;
	}
}

}

Sci::Line Document::GetLastChild(Sci::Line parent, std::optional<FoldLevel> level, Sci::Line lastLine) {
	const FoldLevel start = level ? *level : GetFoldLevel(parent);
	const Sci::Line maxLine = LinesTotal() - 1;
	NotexFoldContext context{*this, {}};
	const auto result = notex_document_last_child(&context, ReadFoldLevel, StyleFoldLines,
		parent, static_cast<int>(start), maxLine, lastLine);
	if (context.failure)
		std::rethrow_exception(context.failure);
	return result;
}
"#;
