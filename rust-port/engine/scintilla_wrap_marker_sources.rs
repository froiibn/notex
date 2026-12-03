use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn prepare(repository: &Path, output: &Path) -> PathBuf {
    let original = repository.join("scintilla/src/MarginView.cxx");
    println!("cargo:rerun-if-changed={}", original.display());
    let mut source = fs::read_to_string(original)
        .expect("read Scintilla MarginView")
        .replace("\r\n", "\n");
    let first = source
        .find("\nvoid DrawWrapMarker(")
        .expect("original Scintilla wrap marker");
    let last = first
        + source[first..]
            .find("\nMarginView::MarginView(")
            .expect("end of original Scintilla wrap marker");
    for (name, snippet) in [
        ("notex_reference_wrap_marker.inc", &source[first..last]),
        ("notex_wrap_marker_adapter.inc", REPLACEMENT),
    ] {
        fs::write(output.join(name), snippet).expect("write Scintilla wrap marker fixture");
    }
    source.replace_range(first..last, REPLACEMENT);
    super::scintilla_margin_view_sources::strip(&mut source,
        &PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("manifest")), output);
    let migrated = output.join("notex_scintilla_margin_view.cxx");
    fs::write(&migrated, source).expect("write remaining Scintilla MarginView source");
    migrated
}

const REPLACEMENT: &str = r#"
namespace {

struct NotexWrapMarker {
	double stroke;
	double points[7][2];
};

extern "C" NotexWrapMarker notex_wrap_marker_geometry(double, double, double, double, bool, bool) noexcept;

}

void DrawWrapMarker(Surface *surface, PRectangle rcPlace, bool isEndMarker, ColourRGBA wrapColour) {
	const bool drawsFinalPixel = surface->SupportsFeature(Supports::LineDrawsFinal);
	const PRectangle aligned = PixelAlignOutside(rcPlace, surface->PixelDivisions());
	const auto marker = notex_wrap_marker_geometry(aligned.left, aligned.top, aligned.right, aligned.bottom,
		isEndMarker, drawsFinalPixel);
	Point points[7];
	for (size_t index = 0; index < std::size(points); ++index) {
		points[index] = Point(marker.points[index][0], marker.points[index][1]);
	}
	surface->PolyLine(points, 3, Stroke(wrapColour, marker.stroke));
	surface->PolyLine(points + 3, 4, Stroke(wrapColour, marker.stroke));
}
"#;
