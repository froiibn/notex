use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let method = source
        .find("\nvoid EditView::DrawAnnotation(")
        .expect("original Scintilla annotation paint");
    let start = method
        + source[method..]
            .find("\n\t\trcSegment.left = static_cast<XYPOSITION>(xOrigin);")
            .expect("original Scintilla annotation geometry and row selection");
    let end = start
        + source[start..]
            .find("\n\t\tDrawStyledText(")
            .expect("end of original Scintilla annotation geometry and row selection");
    for (name, snippet) in [
        (
            "notex_reference_multiline_annotation.inc",
            &source[start..end],
        ),
        ("notex_multiline_annotation_declarations.inc", DECLARATIONS),
        ("notex_multiline_annotation_adapter.inc", REPLACEMENT),
    ] {
        fs::write(output.join(name), snippet).expect("write Scintilla annotation geometry fixture");
    }
    let old = "const int indent = static_cast<int>(model.pdoc->GetLineIndentation(line) * vsDraw.spaceWidth);";
    let new = "const int indentation = model.pdoc->GetLineIndentation(line);";
    let after = end
        + source[end..]
            .find("\nnamespace {\n\nvoid DrawBlockCaret(")
            .expect("end of original Scintilla annotation paint");
    let mut migrated = source[method..start].replacen(old, new, 1);
    assert!(
        migrated.contains(new),
        "original Scintilla annotation indent"
    );
    migrated.push_str(REPLACEMENT);
    migrated.push_str(
        &source[end..after]
            .replace("if (subLine == ll->lines) {", "if (layout.borderTop) {")
            .replace(
                "if (subLine == ll->lines + annotationLines - 1) {",
                "if (layout.borderBottom) {",
            ),
    );
    source.replace_range(method..after, &migrated);
    source.insert_str(method, DECLARATIONS);
}

const DECLARATIONS: &str = r#"
namespace {

struct NotexMultilineAnnotation {
	double left;
	double right;
	double textLeft;
	size_t start;
	size_t length;
	int width;
	bool borderTop;
	bool borderBottom;
};

extern "C" NotexMultilineAnnotation notex_multiline_annotation_layout(const char *, size_t, int,
	int, int, double, int, double, int, bool, bool) noexcept;

}
"#;

const REPLACEMENT: &str = r#"
		const bool boxedOrIndented = AnnotationBoxedOrIndented(vsDraw.annotationVisible);
		const bool drawingBackground = FlagSet(phase, DrawPhase::back);
		const bool measure = model.trackLineWidth || boxedOrIndented;
		const int width = measure ? WidestLineWidth(surface, vsDraw, vsDraw.annotationStyleOffset, stAnnotation) : 0;
		const int annotationLines = model.pdoc->AnnotationLines(line);
		const auto layout = notex_multiline_annotation_layout(stAnnotation.text, stAnnotation.length,
			annotationLine, annotationLines, indentation, vsDraw.spaceWidth, xOrigin, rcSegment.right,
			width, boxedOrIndented, drawingBackground);
		rcSegment.left = layout.left;
		rcSegment.right = layout.right;
		if (measure)
			UpdateMaxWidth(layout.width);
		const size_t start = layout.start;
		const size_t lengthAnnotation = layout.length;
		PRectangle rcText = rcSegment;
		if (drawingBackground && boxedOrIndented) {
			const size_t style = stAnnotation.multipleStyles ?
				(stAnnotation.length ? stAnnotation.StyleAt(std::min(start, stAnnotation.length - 1)) : 0) :
				stAnnotation.style;
			const size_t styleIndex = style + vsDraw.annotationStyleOffset;
			const size_t validStyle = vsDraw.ValidStyle(styleIndex) ? styleIndex : StyleDefault;
			surface->FillRectangleAligned(rcText, Fill(vsDraw.styles[validStyle].back));
		}
		rcText.left = layout.textLeft;
"#;
