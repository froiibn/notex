use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let first = source
        .find("\nCharacterClass Document::WordCharacterClass(")
        .expect("original Scintilla document word class");
    let last = first
        + source[first..]
            .find("\n}\n")
            .expect("end of Scintilla document word class")
        + 2;
    fs::write(
        output.join("notex_reference_document_word_class.inc"),
        &source[first..last],
    )
    .expect("write original Scintilla document word class fixture");
    fs::write(
        output.join("notex_document_word_class_bridge.inc"),
        REPLACEMENT.replace(
            "Document::WordCharacterClass(",
            "Document::WordCharacterClassPort(",
        ),
    )
    .expect("write migrated Scintilla document word class fixture");
    source.replace_range(first..last, REPLACEMENT);
}

const REPLACEMENT: &str = r#"
extern "C" unsigned char notex_document_unicode_word_class(int category) noexcept;

CharacterClass Document::WordCharacterClass(unsigned int character) const {
	if (dbcsCodePage && character >= firstNonASCII) {
		if (dbcsCodePage != CpUtf8)
			return CharacterClass::word;
		const auto category = charMap.CategoryFor(character);
		const auto classified = notex_document_unicode_word_class(static_cast<int>(category));
		if (classified != 0xff)
			return static_cast<CharacterClass>(classified);
	}
	return charClass.GetClass(static_cast<unsigned char>(character));
}
"#;
