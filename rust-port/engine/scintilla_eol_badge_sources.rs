use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let helpers = source
        .find("\n// Stadium ends require different amounts of padding")
        .expect("original Scintilla EOL annotation padding");
    let helpers_end = helpers
        + source[helpers..]
            .find("\n}\n\nvoid EditView::UpdateMaxWidth(")
            .expect("end of original Scintilla EOL annotation padding");
    let method = source
        .find("\nvoid EditView::DrawEOLAnnotationText(")
        .expect("original Scintilla EOL annotation paint");
    let start = method
        + source[method..]
            .find("\n\tconst Surface::Ends ends =")
            .expect("original Scintilla EOL annotation geometry");
    let end = start
        + source[start..]
            .find("\n\tconst ColourOptional background")
            .expect("end of original Scintilla EOL annotation geometry");
    let old_text = "\n\tconst PRectangle rcText = TextPart(rcSegment, padding);";
    let reference = format!("{}{old_text}\n", &source[start..end]);
    for (name, snippet) in [
        (
            "notex_reference_eol_badge_padding.inc",
            &source[helpers..helpers_end],
        ),
        ("notex_reference_eol_badge_layout.inc", &reference),
        ("notex_eol_badge_declarations.inc", DECLARATIONS),
        ("notex_eol_badge_adapter.inc", REPLACEMENT),
    ] {
        fs::write(output.join(name), snippet).expect("write Scintilla EOL annotation fixture");
    }
    let text = end
        + source[end..]
            .find(old_text)
            .expect("original Scintilla EOL annotation text rectangle");
    source.replace_range(text..text + old_text.len(), "");
    source.replace_range(start..end, REPLACEMENT);
    source.replace_range(helpers..helpers_end, DECLARATIONS);
}

const DECLARATIONS: &str = r#"
struct NotexEolBadge {
	double left;
	double right;
	double textLeft;
	double textRight;
	int ends;
};

extern "C" NotexEolBadge notex_eol_badge_layout(int, double, double, int, double, double,
	double, double, double, bool) noexcept;
"#;

const REPLACEMENT: &str = r#"
	const auto annotationWidth = surface->WidthTextUTF8(fontText, eolAnnotationText);
	const XYPOSITION spaceWidth = vsDraw.styles[ll->EndLineStyle()].spaceWidth;
	const XYPOSITION virtualSpace = static_cast<XYPOSITION>(model.VirtualSpaceForLine(line)) * spaceWidth;
	const XYPOSITION lineEnd = ll->GetPosition(ll->numCharsInLine);
	const char *textFoldDisplay = model.GetFoldDisplayText(line);
	const XYPOSITION foldWidth = textFoldDisplay ? surface->WidthText(
		vsDraw.styles[StyleFoldDisplayText].font.get(), std::string_view(textFoldDisplay)) : 0;
	const auto badge = notex_eol_badge_layout(static_cast<int>(vsDraw.eolAnnotationVisible), rcLine.Height(),
		annotationWidth, xStart, lineEnd, subLineStart, virtualSpace, vsDraw.aveCharWidth,
		foldWidth, textFoldDisplay != nullptr);
	rcSegment.left = badge.left;
	rcSegment.right = badge.right;
	const PRectangle rcText(badge.textLeft, rcSegment.top, badge.textRight, rcSegment.bottom);
	const auto ends = static_cast<Surface::Ends>(badge.ends);
"#;
