use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let first = source
        .find("\nvoid Document::ConvertLineEnds(")
        .expect("original Scintilla document EOL conversion");
    let last = first
        + source[first..]
            .find("\n}\n")
            .expect("end of Scintilla document EOL conversion")
        + 2;
    fs::write(
        output.join("notex_reference_document_convert_eols.inc"),
        &source[first..last],
    )
    .expect("write original Scintilla document EOL conversion fixture");
    fs::write(
        output.join("notex_document_convert_eols_bridge.inc"),
        REPLACEMENT.replace(
            "Document::ConvertLineEnds(",
            "Document::ConvertLineEndsPort(",
        ),
    )
    .expect("write migrated Scintilla document EOL conversion fixture");
    source.replace_range(first..last, REPLACEMENT);
}

const REPLACEMENT: &str = r#"
namespace {

enum class NotexEolEditKind : unsigned char {
	None, DeleteFirst, DeleteSecond, InsertCr, AppendLf, ReplaceCr, ReplaceLf,
};

struct NotexEolEdit {
	Sci::Position position;
	NotexEolEditKind kind;
};

extern "C" NotexEolEdit notex_document_next_eol_edit(const char *, size_t, const char *, size_t,
	size_t, int) noexcept;

NotexEolEdit NextEolEdit(const SplitView &view, Sci::Position position, EndOfLine mode) noexcept {
	const size_t rightLength = view.length - view.length1;
	const char *right = rightLength ? view.segment2 + view.length1 : nullptr;
	return notex_document_next_eol_edit(view.segment1, view.length1, right, rightLength,
		position, static_cast<int>(mode));
}

}

void Document::ConvertLineEnds(EndOfLine mode) {
	UndoGroup ug(this);
	Sci::Position position = 0;
	for (;;) {
		const auto edit = NextEolEdit(cb.AllView(), position, mode);
		position = edit.position;
		switch (edit.kind) {
		case NotexEolEditKind::None:
			return;
		case NotexEolEditKind::DeleteFirst:
			DeleteChars(position, 1);
			++position;
			break;
		case NotexEolEditKind::DeleteSecond:
			DeleteChars(position + 1, 1);
			++position;
			break;
		case NotexEolEditKind::InsertCr:
			position += InsertString(position, "\r", 1) + 1;
			break;
		case NotexEolEditKind::AppendLf:
			position += InsertString(position + 1, "\n", 1) + 1;
			break;
		case NotexEolEditKind::ReplaceCr:
		case NotexEolEditKind::ReplaceLf: {
			const auto lengthBefore = LengthNoExcept();
			const char *replacement = edit.kind == NotexEolEditKind::ReplaceCr ? "\r" : "\n";
			position += InsertString(position, replacement, 1);
			const bool deleted = DeleteChars(position, 1);
			// A read-only or reentrant document can reject both operations.
			if (!deleted && position == edit.position && LengthNoExcept() == lengthBefore) {
				const auto pending = NextEolEdit(cb.AllView(), position, mode);
				if (pending.position == position && pending.kind == edit.kind)
					return;
			}
			break;
		}
		}
	}
}
"#;
