use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let start = source
        .find("\nChangedRange CopyBytes(")
        .expect("original cell style byte helpers");
    let end = start
        + source[start..]
            .find("\n}\n\nChangedRange CellBuffer::SetStyles(")
            .expect("end original cell style helpers");
    fs::write(
        output.join("notex_reference_cell_styles.inc"),
        &source[start..end],
    )
    .expect("write original style fixture");
    fs::write(output.join("notex_cell_styles_adapter.inc"), REPLACEMENT)
        .expect("write native style adapter fixture");
    source.replace_range(start..end, REPLACEMENT);
    let split = "\tconst Lengths lengths = SplitUpdate(style, position, length);";
    assert_eq!(
        source.matches(split).count(),
        2,
        "review changed style setters"
    );
    // Avoid creating an out-of-range C++ reference when a clamped request has
    // no writable bytes. The public API promises out-of-buffer requests are safe.
    *source = source.replace(
        split,
        &format!("{split}\n\tif (lengths.length1 <= 0) return {{}};"),
    );
}

const REPLACEMENT: &str = r#"
struct NotexCellChangedRange {Sci::Position start; Sci::Position end;};
struct Lengths {Sci::Position length1; Sci::Position length2;};
extern "C" NotexCellChangedRange notex_cell_copy_style_bytes(char *, const char *, Sci::Position, Sci::Position) noexcept;
extern "C" NotexCellChangedRange notex_cell_fill_style_bytes(char *, unsigned char, Sci::Position, Sci::Position) noexcept;
extern "C" Lengths notex_cell_split_style_update(Sci::Position, Sci::Position, Sci::Position, Sci::Position) noexcept;

ChangedRange CopyBytes(char *p, const char *styles, Sci::Position length, Sci::Position offset) noexcept {
	const auto changed = notex_cell_copy_style_bytes(p, styles, length, offset);
	return {changed.start, changed.end};
}
ChangedRange SetBytes(char *p, char style, Sci::Position length, Sci::Position offset) noexcept {
	const auto changed = notex_cell_fill_style_bytes(p, static_cast<unsigned char>(style), length, offset);
	return {changed.start, changed.end};
}
Lengths SplitUpdate(const SplitVector<char> &style, Sci::Position position, Sci::Position length) noexcept {
	return notex_cell_split_style_update(style.Length(), style.GapPosition(), position, length);
}
"#;
