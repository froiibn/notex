use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let first = source
        .find("\nvoid DrawFoldLines(")
        .expect("original Scintilla fold-line paint");
    let last = first
        + source[first..]
            .find("\nColourRGBA InvertedLight(")
            .expect("end of original Scintilla fold-line paint");
    for (name, snippet) in [
        ("notex_reference_fold_stroke.inc", &source[first..last]),
        ("notex_fold_stroke_adapter.inc", REPLACEMENT),
    ] {
        fs::write(output.join(name), snippet).expect("write Scintilla fold stroke fixture");
    }
    source.replace_range(first..last, REPLACEMENT);
}

const REPLACEMENT: &str = r#"
extern "C" unsigned char notex_fold_stroke_flags(int, int, int, int, int, bool) noexcept;

void DrawFoldLines(Surface *surface, const EditModel &model, const ViewStyle &vsDraw, const LineLayout *ll,
	Sci::Line line, PRectangle rcLine, int subLine) {
	constexpr unsigned char top = 1;
	constexpr unsigned char bottom = 2;
	constexpr unsigned char checkHidden = 4;
	const bool expanded = model.pcs->GetExpanded(line);
	const FoldLevel level = model.pdoc->GetFoldLevel(line);
	const FoldLevel next = model.pdoc->GetFoldLevel(line + 1);
	const auto strokes = notex_fold_stroke_flags(static_cast<int>(level), static_cast<int>(next),
		static_cast<int>(model.foldFlags), subLine, ll->lines, expanded);
	if (strokes & (top | bottom)) {
		const ColourRGBA colour = vsDraw.ElementColour(Element::FoldLine).value_or(vsDraw.styles[StyleDefault].fore);
		if (strokes & top)
			surface->FillRectangleAligned(Side(rcLine, Edge::top, 1.0), colour);
		if (strokes & bottom)
			surface->FillRectangleAligned(Side(rcLine, Edge::bottom, 1.0), colour);
	}
	if ((strokes & checkHidden) && model.pcs->GetVisible(line) && !model.pcs->GetVisible(line + 1)) {
		if (const ColourOptional colour = vsDraw.ElementColour(Element::HiddenLine))
			surface->FillRectangleAligned(Side(rcLine, Edge::bottom, 1.0), *colour);
	}
}
"#;
