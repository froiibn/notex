use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let first = source
        .find("\nCharacterExtracted Document::CharacterBefore(")
        .expect("original Scintilla backward document decoding");
    let last = first
        + source[first..]
            .find("\n}\n")
            .expect("end of Scintilla backward document decoding")
        + 2;
    fs::write(
        output.join("notex_reference_document_character_before.inc"),
        &source[first..last],
    )
    .expect("write original Scintilla backward document decoding fixture");
    source.replace_range(first..last, REPLACEMENT);
}

const REPLACEMENT: &str = r#"
namespace {

struct NotexDecodedBefore {
	unsigned int value;
	unsigned int width;
};

extern "C" NotexDecodedBefore notex_document_character_before(NotexDocumentByteView,
	int, Sci::Position) noexcept;

}

CharacterExtracted Document::CharacterBefore(Sci::Position position) const noexcept {
	if (position <= 0)
		return characterEmpty;
	const unsigned char previous = cb.UCharAt(position - 1);
	if (!dbcsCodePage || (dbcsCodePage == CpUtf8 && UTF8IsAscii(previous)))
		return {previous, 1};
	const auto decoded = notex_document_character_before(DocumentByteView(cb), dbcsCodePage, position);
	return {decoded.value, decoded.width};
}
"#;
