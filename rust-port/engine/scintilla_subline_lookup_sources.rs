use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let mut reference = String::new();
    for (start, end, replacement) in [
        (
            "\nint LineLayout::SubLineFromPosition(",
            "\nvoid LineLayout::AddLineStart(",
            SUBLINE,
        ),
        (
            "\nPoint LineLayout::PointFromPosition(",
            "\nXYPOSITION LineLayout::XInLine(",
            POINT,
        ),
    ] {
        let first = source
            .find(start)
            .expect("original Scintilla subline lookup");
        let last = first
            + source[first..]
                .find(end)
                .expect("end of original Scintilla subline lookup");
        reference.push_str(&source[first..last]);
        source.replace_range(first..last, replacement);
    }
    fs::write(output.join("notex_reference_subline_lookup.inc"), reference)
        .expect("write original Scintilla subline lookup fixture");
    fs::write(
        output.join("notex_subline_lookup_adapter.inc"),
        [SUBLINE, POINT].concat(),
    )
    .expect("write migrated Scintilla subline lookup fixture");
}

const SUBLINE: &str = r#"
namespace {

struct NotexPointLocation {
	int line;
	int anchor;
	int endpoint;
	bool measureX;
};

extern "C" int notex_subline_from_position(const int *, int, int, int, int) noexcept;
extern "C" NotexPointLocation notex_subline_point_location(const int *, int, int, int, int, int) noexcept;

}

int LineLayout::SubLineFromPosition(int posInLine, PointEnd pe) const noexcept {
	const int *starts = lines > 1 && lineStarts ? lineStarts.get() + 1 : nullptr;
	return notex_subline_from_position(starts, lines, numCharsBeforeEOL, posInLine, static_cast<int>(pe));
}
"#;

const POINT: &str = r#"
Point LineLayout::PointFromPosition(int posInLine, int lineHeight, PointEnd pe) const noexcept {
	const int *starts = lines > 1 && lineStarts ? lineStarts.get() + 1 : nullptr;
	const auto location = notex_subline_point_location(starts, lines, numCharsBeforeEOL,
		numCharsInLine, posInLine, static_cast<int>(pe));
	Point pt;
	pt.y = static_cast<XYPOSITION>(location.line * lineHeight);
	if (location.measureX) {
		pt.x = GetWidth(location.endpoint, location.anchor);
		if (location.anchor != 0)
			pt.x += wrapIndent;
	}
	return pt;
}
"#;
