use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn prepare(repository: &Path, output: &Path) -> PathBuf {
    let original = repository.join("scintilla/src/ViewStyle.cxx");
    println!("cargo:rerun-if-changed={}", original.display());
    let mut source = fs::read_to_string(original)
        .expect("read Scintilla ViewStyle")
        .replace("\r\n", "\n");
    let first = source
        .find("\nbool ViewStyle::IsBlockCaretStyle(")
        .expect("original Scintilla caret rendering policy");
    let last = first
        + source[first..]
            .find("\nvoid ViewStyle::AllocStyles(")
            .expect("end of original Scintilla caret rendering policy");
    fs::write(
        output.join("notex_reference_view_caret.inc"),
        &source[first..last],
    )
    .expect("write original Scintilla caret rendering fixture");
    fs::write(output.join("notex_view_caret_adapter.inc"), REPLACEMENT)
        .expect("write migrated Scintilla caret rendering fixture");
    source.replace_range(first..last, REPLACEMENT);
    super::scintilla_view_style_sources::strip(&mut source,
        &PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("manifest")), output);
    let migrated = output.join("notex_scintilla_view_style.cxx");
    fs::write(&migrated, source).expect("write remaining Scintilla ViewStyle source");
    migrated
}

const REPLACEMENT: &str = r#"
namespace {

extern "C" bool notex_view_caret_block_style(int) noexcept;
extern "C" bool notex_view_caret_visible(int, int, bool) noexcept;
extern "C" bool notex_view_caret_inside_selection(int, bool, bool) noexcept;
extern "C" int notex_view_caret_shape(int, bool, bool) noexcept;

}

bool ViewStyle::IsBlockCaretStyle() const noexcept {
	return notex_view_caret_block_style(static_cast<int>(caret.style));
}

bool ViewStyle::IsCaretVisible(bool isMainSelection) const noexcept {
	return notex_view_caret_visible(static_cast<int>(caret.style), caret.width, isMainSelection);
}

bool ViewStyle::DrawCaretInsideSelection(bool inOverstrike, bool imeCaretBlockOverride) const noexcept {
	return notex_view_caret_inside_selection(static_cast<int>(caret.style), inOverstrike, imeCaretBlockOverride);
}

ViewStyle::CaretShape ViewStyle::CaretShapeForMode(bool inOverstrike, bool isMainSelection) const noexcept {
	return static_cast<CaretShape>(notex_view_caret_shape(static_cast<int>(caret.style), inOverstrike, isMainSelection));
}
"#;
