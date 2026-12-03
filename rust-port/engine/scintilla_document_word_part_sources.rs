use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let separator = source
        .find("\nbool Document::IsWordPartSeparator(")
        .expect("original Scintilla word-part separator");
    let separator_end = separator
        + source[separator..]
            .find("\n}\n")
            .expect("end of Scintilla word-part separator")
        + 2;
    let mut original = source[separator..separator_end].to_owned();
    original.push('\n');
    for (signature, replacement) in [
        ("\nSci::Position Document::WordPartLeft(", LEFT),
        ("\nSci::Position Document::WordPartRight(", RIGHT),
    ] {
        let first = source
            .find(signature)
            .expect("original Scintilla word-part movement");
        let last = first
            + source[first..]
                .find("\n}\n")
                .expect("end of Scintilla word-part movement")
            + 2;
        original.push_str(&source[first..last]);
        original.push('\n');
        source.replace_range(first..last, replacement);
    }
    fs::write(
        output.join("notex_reference_document_word_part.inc"),
        original,
    )
    .expect("write original Scintilla word-part fixture");
}

const LEFT: &str = r#"
namespace {

struct NotexWordPartChar {
	unsigned int code;
	unsigned int width;
};

using NotexWordPartRead = NotexWordPartChar (*)(void *, Sci::Position, bool) noexcept;
using NotexWordPartSeparator = int (*)(void *, unsigned int) noexcept;
extern "C" Sci::Position notex_document_word_part(void *, NotexWordPartRead, NotexWordPartSeparator,
	Sci::Position, Sci::Position, bool) noexcept;

struct WordPartContext {
	const Document &document;
	std::exception_ptr failure;
};

NotexWordPartChar ReadWordPartChar(void *opaque, Sci::Position position, bool before) noexcept {
	const auto &document = static_cast<WordPartContext *>(opaque)->document;
	const auto character = before ? document.CharacterBefore(position) : document.CharacterAfter(position);
	return {character.character, character.widthBytes};
}

int IsWordPartSeparator(void *opaque, unsigned int character) noexcept {
	auto &context = *static_cast<WordPartContext *>(opaque);
	try {
		return context.document.IsWordPartSeparator(character);
	} catch (...) {
		context.failure = std::current_exception();
		return -1;
	}
}

Sci::Position MoveWordPart(const Document &document, Sci::Position position, bool right) {
	WordPartContext context{document, {}};
	const auto result = notex_document_word_part(&context, ReadWordPartChar, IsWordPartSeparator,
		position, document.LengthNoExcept(), right);
	if (context.failure)
		std::rethrow_exception(context.failure);
	return result;
}

}

Sci::Position Document::WordPartLeft(Sci::Position position) const {
	return MoveWordPart(*this, position, false);
}
"#;

const RIGHT: &str = r#"
Sci::Position Document::WordPartRight(Sci::Position position) const {
	return MoveWordPart(*this, position, true);
}
"#;
