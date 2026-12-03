use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn prepare(repository: &Path, output: &Path) -> PathBuf {
    let original = repository.join("scintilla/src/EditView.cxx");
    println!("cargo:rerun-if-changed={}", original.display());
    let mut source = fs::read_to_string(original)
        .expect("read Scintilla EditView")
        .replace("\r\n", "\n");
    let method = source
        .find("\nvoid EditView::DrawCarets(")
        .expect("original Scintilla caret paint");
    let first = method
        + source[method..]
            .find("\n\t\t\t\t// Make sure block caret visible")
            .expect("original Scintilla caret geometry");
    let last = first
        + source[first..]
            .find("\n\t\t\t\tconst Element elementCaret")
            .expect("end of original Scintilla caret geometry");
    for (name, snippet) in [
        ("notex_reference_edit_caret.inc", &source[first..last]),
        ("notex_edit_caret_declarations.inc", DECLARATIONS),
        ("notex_edit_caret_adapter.inc", REPLACEMENT),
    ] {
        fs::write(output.join(name), snippet).expect("write Scintilla caret geometry fixture");
    }
    source.replace_range(first..last, REPLACEMENT);
    source.insert_str(method, DECLARATIONS);
    super::scintilla_fold_stroke_sources::replace(&mut source, output);
    super::scintilla_eol_badge_sources::replace(&mut source, output);
    super::scintilla_multiline_annotation_sources::replace(&mut source, output);
    super::scintilla_annotation_runs_sources::replace(&mut source, output);
    super::scintilla_annotation_width_sources::replace(&mut source, output);
    super::scintilla_edit_view_state_sources::strip(&mut source, &repository.join("rust-port"), output);
    super::scintilla_edit_view_hit_sources::strip(&mut source, &repository.join("rust-port"), output);
    super::scintilla_edit_view_measure_sources::strip(&mut source, &repository.join("rust-port"), output);
    super::scintilla_edit_view_layout_sources::strip(&mut source, &repository.join("rust-port"), output);
    let migrated = output.join("notex_scintilla_edit_view.cxx");
    super::scintilla_edit_view_styled_sources::strip(&mut source, &repository.join("rust-port"), output);
    super::scintilla_edit_view_fill_sources::strip(&mut source, &repository.join("rust-port"), output);
    super::scintilla_edit_view_decoration_sources::strip(&mut source, &repository.join("rust-port"), output);
    super::scintilla_edit_view_background_sources::strip(&mut source, &repository.join("rust-port"), output);
    super::scintilla_edit_view_selection_paint_sources::strip(&mut source, &repository.join("rust-port"), output);
    super::scintilla_edit_view_guides_sources::strip(&mut source, &repository.join("rust-port"), output);
    super::scintilla_edit_view_line_sources::strip(&mut source, &repository.join("rust-port"), output);
    super::scintilla_edit_view_annotation_sources::strip(&mut source, &repository.join("rust-port"), output);
    super::scintilla_edit_view_block_caret_sources::strip(&mut source, &repository.join("rust-port"), output);
    super::scintilla_edit_view_carets_sources::strip(&mut source, &repository.join("rust-port"), output);
    super::scintilla_edit_view_eol_annotation_sources::strip(&mut source, &repository.join("rust-port"), output);
    super::scintilla_edit_view_fold_lines_sources::strip(&mut source, &repository.join("rust-port"), output);
    super::scintilla_edit_view_indicator_rect_sources::strip(&mut source, &repository.join("rust-port"), output);
    super::scintilla_edit_view_indicators_sources::strip(&mut source, &repository.join("rust-port"), output);
    super::scintilla_edit_view_paint_sources::strip(&mut source, &repository.join("rust-port"), output);
    super::scintilla_edit_view_print_sources::strip(&mut source, &repository.join("rust-port"), output);
    super::scintilla_edit_view_eol_sources::strip(&mut source, &repository.join("rust-port"), output);
    super::scintilla_edit_view_foreground_sources::strip(&mut source, &repository.join("rust-port"), output);
    super::scintilla_view_defaults_sources::strip(&mut source, &repository.join("rust-port"), output);
    fs::write(&migrated, source).expect("write remaining Scintilla EditView source");
    migrated
}

const DECLARATIONS: &str = r#"
namespace {

struct NotexCaretPlacement {
	double left;
	double top;
	double right;
	bool invertText;
};

extern "C" NotexCaretPlacement notex_edit_caret_placement(double, int, double, double,
	double, double, int, int, bool, bool, bool, bool) noexcept;

}
"#;

const REPLACEMENT: &str = r#"
				const auto caretShape = drawDrag ? ViewStyle::CaretShape::line :
					vsDraw.CaretShapeForMode(model.inOverstrike, mainCaret);
				const auto placement = notex_edit_caret_placement(xposCaret, xOrigin, rcCaret.top, rcCaret.bottom,
					widthOverstrikeCaret, vsDraw.aveCharWidth, vsDraw.caret.width, static_cast<int>(caretShape),
					drawDrag, drawOverstrikeCaret, imeCaretBlockOverride, canDrawBlockCaret && !IsControl(ll->chars[offset]));
				rcCaret.left = placement.left;
				rcCaret.top = placement.top;
				rcCaret.right = placement.right;
				drawBlockCaret = placement.invertText;
"#;
