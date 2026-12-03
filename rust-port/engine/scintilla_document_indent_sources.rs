use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let tab = source
        .find("\nconstexpr Sci::Position NextTab(")
        .expect("original Scintilla tab expansion");
    let tab_end = tab
        + source[tab..]
            .find("\nconstexpr Sci::Position PreviousTab(")
            .expect("end of original Scintilla tab expansion");
    let mut reference = source[tab..tab_end].to_owned();
    let mut adapter = String::new();
    for (signature, replacement) in [
        ("\nstd::string CreateIndentation(", CREATE),
        ("\nint SCI_METHOD Document::GetLineIndentation(", COLUMNS),
        ("\nSci::Position Document::GetLineIndentPosition(", POSITION),
    ] {
        let first = source
            .find(signature)
            .expect("original Scintilla indentation method");
        let last = first
            + source[first..]
                .find("\n}\n")
                .expect("end of original Scintilla indentation method")
            + 2;
        reference.push_str(&source[first..last]);
        adapter.push_str(replacement);
        source.replace_range(first..last, replacement);
    }
    fs::write(
        output.join("notex_reference_document_indent.inc"),
        reference,
    )
    .expect("write original Scintilla indentation fixture");
    fs::write(output.join("notex_document_indent_adapter.inc"), adapter)
        .expect("write migrated Scintilla indentation fixture");
}

const CREATE: &str = r#"
struct NotexIndentScan {
	size_t bytes;
	int columns;
};

struct NotexIndentation {
	size_t tabs;
	size_t spaces;
};

extern "C" NotexIndentScan notex_document_indent_scan(const char *, size_t, const char *, size_t,
	size_t, int) noexcept;
extern "C" NotexIndentation notex_document_indent_create(Sci::Position, int, bool) noexcept;

NotexIndentScan ScanIndentation(const CellBuffer &buffer, Sci::Position start, int tabSize) noexcept {
	if (start >= buffer.Length())
		return {};
	const SplitView view = buffer.AllView();
	const size_t rightLength = view.length - view.length1;
	const char *right = rightLength ? view.segment2 + view.length1 : nullptr;
	return notex_document_indent_scan(view.segment1, view.length1, right, rightLength, start, tabSize);
}

std::string CreateIndentation(Sci::Position indent, int tabSize, bool insertSpaces) {
	const auto parts = notex_document_indent_create(indent, tabSize, insertSpaces);
	std::string indentation(parts.tabs, '\t');
	indentation.append(parts.spaces, ' ');
	return indentation;
}
"#;

const COLUMNS: &str = r#"
int SCI_METHOD Document::GetLineIndentation(Sci_Position line) {
	if (line < 0 || line >= LinesTotal())
		return 0;
	return ScanIndentation(cb, LineStart(line), tabInChars ? tabInChars : 1).columns;
}
"#;

const POSITION: &str = r#"
Sci::Position Document::GetLineIndentPosition(Sci::Line line) const noexcept {
	if (line < 0)
		return 0;
	const Sci::Position start = cb.LineStart(line);
	return start + static_cast<Sci::Position>(ScanIndentation(cb, start, 0).bytes);
}
"#;
