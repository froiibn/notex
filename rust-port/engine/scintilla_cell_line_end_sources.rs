use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let first = source
        .find("\nSci::Position CellBuffer::LineEnd(")
        .expect("original Scintilla cell buffer line end");
    let last = first
        + source[first..]
            .find("\n}\n")
            .expect("end of Scintilla cell buffer line end")
        + 2;
    fs::write(
        output.join("notex_reference_cell_line_end.inc"),
        &source[first..last],
    )
    .expect("write original Scintilla line end fixture");
    fs::write(
        output.join("notex_cell_line_end_bridge.inc"),
        REPLACEMENT.replace("CellBuffer::LineEnd(", "CellBuffer::LineEndPort("),
    )
    .expect("write migrated Scintilla line end fixture");
    source.replace_range(first..last, REPLACEMENT);
}

const REPLACEMENT: &str = r#"
extern "C" Sci::Position notex_cell_line_end_position(Sci::Position, Sci::Position, bool,
	unsigned char, unsigned char, unsigned char) noexcept;

Sci::Position CellBuffer::LineEnd(Sci::Line line) const noexcept {
	if (line < 0)
		return -1;
	if (line >= Lines() - 1)
		return Length();
	const Sci::Position followingStart = LineStart(line + 1);
	const bool unicode = GetLineEndTypes() == LineEndType::Unicode;
	const unsigned char first = unicode ? UCharAt(followingStart - 3) : 0;
	const unsigned char previous = UCharAt(followingStart - 2);
	const unsigned char last = unicode ? UCharAt(followingStart - 1) : 0;
	return notex_cell_line_end_position(LineStart(line), followingStart, unicode, first, previous, last);
}
"#;
