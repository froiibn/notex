use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let first = source
        .find("\nvoid LineLayout::SetBracesHighlight(")
        .expect("original Scintilla brace overlay");
    let rest = &source[first..];
    let last = first
        + rest
            .find("\nint LineLayout::FindBefore(")
            .or_else(|| rest.find("\nPoint LineLayout::PointFromPosition("))
            .expect("end of original Scintilla brace overlay");
    for (name, snippet) in [
        ("notex_reference_brace_overlay.inc", &source[first..last]),
        ("notex_brace_overlay_adapter.inc", REPLACEMENT),
    ] {
        fs::write(output.join(name), snippet).expect("write Scintilla brace overlay fixture");
    }
    source.replace_range(first..last, REPLACEMENT);
}

const REPLACEMENT: &str = r#"
namespace {

extern "C" int notex_line_set_brace_overlay(unsigned char *, unsigned char *, Sci::Position,
	Sci::Position, Sci::Position, Sci::Position, unsigned char, bool, int, int) noexcept;
extern "C" void notex_line_restore_brace_overlay(unsigned char *, const unsigned char *, Sci::Position,
	Sci::Position, Sci::Position, Sci::Position, bool) noexcept;

}

void LineLayout::SetBracesHighlight(ForwardRange rangeLine, const Sci::Position braces[],
	char bracesMatchStyle, int xHighlight, bool ignoreStyle) {
	xHighlightGuide = notex_line_set_brace_overlay(styles.get(), bracePreviousStyles, rangeLine.First(),
		rangeLine.Last(), braces[0], braces[1], static_cast<unsigned char>(bracesMatchStyle),
		ignoreStyle, xHighlight, xHighlightGuide);
}

void LineLayout::RestoreBracesHighlight(ForwardRange rangeLine, const Sci::Position braces[], bool ignoreStyle) {
	notex_line_restore_brace_overlay(styles.get(), bracePreviousStyles, rangeLine.First(),
		rangeLine.Last(), braces[0], braces[1], ignoreStyle);
	xHighlightGuide = 0;
}
"#;
