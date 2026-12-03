use std::{fs, path::Path};

pub fn strip(source: &mut String, output: &Path) {
    let start = source
        .find("\nnamespace {\n\n// Simply pack the (maximum 4)")
        .expect("start of Scintilla representation implementation");
    let storage = start
        + source[start..]
            .find("\nvoid SpecialRepresentations::SetRepresentation(")
            .expect("start of Scintilla representation storage");
    let defaults = storage
        + source[storage..]
            .find("\nvoid SpecialRepresentations::SetDefaultRepresentations(")
            .expect("start of Scintilla default representations");
    let end = defaults
        + source[defaults..]
            .find("\nvoid BreakFinder::Insert(")
            .expect("end of Scintilla representation implementation");
    fs::write(
        output.join("notex_reference_representations.inc"),
        &source[start..end],
    )
    .expect("write original Scintilla representations fixture");
    source.replace_range(defaults..end, "");
    source.replace_range(
        start..storage,
        r#"
extern "C" unsigned int notex_representation_key(const char *bytes, size_t length) noexcept;

namespace {
unsigned int KeyFromString(std::string_view charBytes) noexcept {
	PLATFORM_ASSERT(charBytes.length() <= 4);
	return notex_representation_key(charBytes.data(), charBytes.size());
}

constexpr unsigned int representationKeyCrLf = 0x0d0a;
}
"#,
    );
}
