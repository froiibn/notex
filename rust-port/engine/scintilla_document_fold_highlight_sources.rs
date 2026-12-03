use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let first = source
        .find("\nvoid Document::GetHighlightDelimiters(")
        .expect("original Scintilla fold highlight");
    let last = first
        + source[first..]
            .find("\n}\n")
            .expect("end of Scintilla fold highlight")
        + 2;
    fs::write(
        output.join("notex_reference_document_fold_highlight.inc"),
        &source[first..last],
    )
    .expect("write original Scintilla fold highlight fixture");
    source.replace_range(first..last, REPLACEMENT);
}

const REPLACEMENT: &str = r#"
namespace {

struct NotexFoldHighlight {
	Sci::Line begin;
	Sci::Line end;
	Sci::Line before;
	Sci::Line after;
};

using NotexHighlightLevel = int (*)(void *, Sci::Line) noexcept;
using NotexHighlightParent = Sci::Line (*)(void *, Sci::Line) noexcept;
using NotexHighlightChild = bool (*)(void *, Sci::Line, Sci::Line, Sci::Line *) noexcept;
extern "C" NotexFoldHighlight notex_document_fold_highlight(void *, NotexHighlightLevel,
	NotexHighlightParent, NotexHighlightChild, Sci::Line, Sci::Line) noexcept;

struct NotexHighlightContext {
	Document &document;
	std::exception_ptr failure;
};

int ReadHighlightLevel(void *opaque, Sci::Line line) noexcept {
	return static_cast<int>(static_cast<NotexHighlightContext *>(opaque)->document.GetFoldLevel(line));
}

Sci::Line ReadHighlightParent(void *opaque, Sci::Line line) noexcept {
	return static_cast<NotexHighlightContext *>(opaque)->document.GetFoldParent(line);
}

bool ReadHighlightLastChild(void *opaque, Sci::Line line, Sci::Line last, Sci::Line *result) noexcept {
	auto &context = *static_cast<NotexHighlightContext *>(opaque);
	try {
		*result = context.document.GetLastChild(line, {}, last);
		return true;
	} catch (...) {
		context.failure = std::current_exception();
		return false;
	}
}

}

void Document::GetHighlightDelimiters(HighlightDelimiter &highlightDelimiter, Sci::Line line, Sci::Line lastLine) {
	NotexHighlightContext context{*this, {}};
	const auto result = notex_document_fold_highlight(&context, ReadHighlightLevel,
		ReadHighlightParent, ReadHighlightLastChild, line, lastLine);
	if (context.failure)
		std::rethrow_exception(context.failure);
	if (result.begin == -1)
		highlightDelimiter.Clear();
	else
		highlightDelimiter.Set(result.begin, result.end, result.before, result.after);
}
"#;
