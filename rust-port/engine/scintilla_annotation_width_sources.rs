use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let first = source
        .find("\nint WidestLineWidth(")
        .expect("original Scintilla annotation width measurement");
    let last = first
        + source[first..]
            .find("\nvoid DrawTextNoClipPhase(")
            .expect("end of original Scintilla annotation width measurement");
    for (name, snippet) in [
        ("notex_reference_annotation_width.inc", &source[first..last]),
        ("notex_annotation_width_adapter.inc", REPLACEMENT),
    ] {
        fs::write(output.join(name), snippet).expect("write Scintilla annotation width fixture");
    }
    source.replace_range(first..last, REPLACEMENT);
    if !source.contains("#include <exception>") {
        let headers = source
            .find("#include <stdexcept>")
            .expect("original Scintilla exception headers");
        source.insert_str(headers, "#include <exception>\n");
    }
}

const REPLACEMENT: &str = r#"
namespace {

using NotexAnnotationMeasure = bool (*)(void *, size_t, size_t, int *) noexcept;
extern "C" int notex_annotation_widest_row(const char *, size_t, void *, NotexAnnotationMeasure) noexcept;

}

int WidestLineWidth(Surface *surface, const ViewStyle &vs, int styleOffset, const StyledText &st) {
	struct Context {
		Surface *surface;
		const ViewStyle &view;
		int styleOffset;
		const StyledText &text;
		std::exception_ptr failure;
	};
	Context context{surface, vs, styleOffset, st, {}};
	const auto measure = [](void *opaque, size_t start, size_t length, int *width) noexcept {
		auto &context = *static_cast<Context *>(opaque);
		try {
			const auto &text = context.text;
			if (text.multipleStyles) {
				*width = WidthStyledText(context.surface, context.view, context.styleOffset,
					text.text + start, text.styles + start, length);
			} else {
				const Font *font = context.view.styles[context.styleOffset + text.style].font.get();
				*width = static_cast<int>(context.surface->WidthText(font, std::string_view(text.text + start, length)));
			}
			return true;
		} catch (...) {
			context.failure = std::current_exception();
			return false;
		}
	};
	const int width = notex_annotation_widest_row(st.text, st.length, &context, measure);
	if (context.failure)
		std::rethrow_exception(context.failure);
	return width;
}
"#;
