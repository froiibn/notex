use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    for (signature, replacement) in [
        ("\nSci::Position Document::ExtendWordSelect(", EXTEND),
        ("\nSci::Position Document::NextWordStart(", START),
        ("\nSci::Position Document::NextWordEnd(", END),
    ] {
        let first = source
            .find(signature)
            .expect("original Scintilla word movement");
        let last = first
            + source[first..]
                .find("\n}\n")
                .expect("end of Scintilla word movement")
            + 2;
        original.push_str(&source[first..last]);
        original.push('\n');
        source.replace_range(first..last, replacement);
    }
    fs::write(
        output.join("notex_reference_document_word_move.inc"),
        original,
    )
    .expect("write original Scintilla word movement fixture");
}

const EXTEND: &str = r#"
namespace {

struct NotexWordMovementCharacter {
	int classification;
	unsigned int width;
};

enum class NotexWordMovement : unsigned char { Extend, Start, End };
using NotexWordMovementRead = NotexWordMovementCharacter (*)(void *, Sci::Position, bool) noexcept;
extern "C" Sci::Position notex_document_word_move(void *, NotexWordMovementRead, Sci::Position,
	Sci::Position, int, NotexWordMovement, bool) noexcept;

struct NotexWordMovementContext {
	const Document &document;
	std::exception_ptr failure;
};

NotexWordMovementCharacter ReadWordMovementChar(void *opaque, Sci::Position position, bool forward) noexcept {
	auto &context = *static_cast<NotexWordMovementContext *>(opaque);
	const auto character = forward ? context.document.CharacterAfter(position) : context.document.CharacterBefore(position);
	try {
		return {static_cast<int>(context.document.WordCharacterClass(character.character)), character.widthBytes};
	} catch (...) {
		context.failure = std::current_exception();
		return {-1, 0};
	}
}

Sci::Position MoveWord(const Document &document, Sci::Position position, int direction,
	NotexWordMovement mode, bool onlyWord = false) {
	NotexWordMovementContext context{document, {}};
	const auto result = notex_document_word_move(&context, ReadWordMovementChar, position,
		document.LengthNoExcept(), direction, mode, onlyWord);
	if (context.failure)
		std::rethrow_exception(context.failure);
	return result;
}

}

Sci::Position Document::ExtendWordSelect(Sci::Position position, int direction, bool onlyWordCharacters) const {
	const auto edge = MoveWord(*this, position, direction, NotexWordMovement::Extend, onlyWordCharacters);
	return MovePositionOutsideChar(edge, direction, true);
}
"#;

const START: &str = r#"
Sci::Position Document::NextWordStart(Sci::Position position, int direction) const {
	return MoveWord(*this, position, direction, NotexWordMovement::Start);
}
"#;

const END: &str = r#"
Sci::Position Document::NextWordEnd(Sci::Position position, int direction) const {
	return MoveWord(*this, position, direction, NotexWordMovement::End);
}
"#;
