use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let width = source
        .find("\nint WidthStyledText(")
        .expect("original Scintilla styled annotation measurement");
    let width_end = width
        + source[width..]
            .find("\n}\n\nnamespace Scintilla::Internal")
            .expect("end of original Scintilla styled annotation measurement");
    let draw = source
        .find("\nvoid DrawStyledText(")
        .expect("original Scintilla styled annotation paint");
    let draw_end = draw
        + source[draw..]
            .find("\n}\n\nEditView::EditView(")
            .expect("end of original Scintilla styled annotation paint");
    let reference = [&source[width..width_end], &source[draw..draw_end]].concat();
    fs::write(
        output.join("notex_reference_annotation_runs.inc"),
        reference,
    )
    .expect("write original Scintilla styled annotation fixture");
    fs::write(
        output.join("notex_annotation_runs_adapter.inc"),
        [WIDTH, DRAW].concat(),
    )
    .expect("write migrated Scintilla styled annotation fixture");
    source.replace_range(draw..draw_end, DRAW);
    source.replace_range(width..width_end, WIDTH);
    if !source.contains("#include <exception>") {
        let headers = source
            .find("#include <stdexcept>")
            .expect("original Scintilla exception headers");
        source.insert_str(headers, "#include <exception>\n");
    }
}

const WIDTH: &str = r#"
struct NotexStyleRun {
	size_t start;
	size_t length;
	unsigned char style;
};

using NotexStyleReplay = bool (*)(void *, const NotexStyleRun *, size_t) noexcept;
extern "C" void notex_annotation_style_runs(const unsigned char *, size_t, void *, NotexStyleReplay) noexcept;

template <typename Visitor>
void ForEachStyledRun(const unsigned char *styles, size_t length, Visitor visit) {
	struct Context {
		Visitor &visit;
		std::exception_ptr failure;
	};
	Context context{visit, {}};
	const auto replay = [](void *opaque, const NotexStyleRun *runs, size_t count) noexcept {
		auto &context = *static_cast<Context *>(opaque);
		try {
			for (size_t index = 0; index < count; ++index)
				context.visit(runs[index]);
			return true;
		} catch (...) {
			context.failure = std::current_exception();
			return false;
		}
	};
	notex_annotation_style_runs(styles, length, &context, replay);
	if (context.failure)
		std::rethrow_exception(context.failure);
}

int WidthStyledText(Surface *surface, const ViewStyle &vs, int styleOffset,
	const char *text, const unsigned char *styles, size_t len) {
	int width = 0;
	ForEachStyledRun(styles, len, [&](const NotexStyleRun &run) {
		const Font *fontText = vs.styles[run.style + styleOffset].font.get();
		width += static_cast<int>(surface->WidthText(fontText, std::string_view(text + run.start, run.length)));
	});
	return width;
}
"#;

const DRAW: &str = r#"
void DrawStyledText(Surface *surface, const ViewStyle &vs, int styleOffset, PRectangle rcText,
	const StyledText &st, size_t start, size_t length, DrawPhase phase) {
	if (st.multipleStyles) {
		if (!length)
			return;
		int x = static_cast<int>(rcText.left);
		ForEachStyledRun(st.styles + start, length, [&](const NotexStyleRun &run) {
			const size_t style = run.style + static_cast<size_t>(styleOffset);
			const Font *fontText = vs.styles[style].font.get();
			const std::string_view text(st.text + start + run.start, run.length);
			const int width = static_cast<int>(surface->WidthText(fontText, text));
			PRectangle rcSegment = rcText;
			rcSegment.left = static_cast<XYPOSITION>(x);
			rcSegment.right = static_cast<XYPOSITION>(x + width + 1);
			DrawTextNoClipPhase(surface, rcSegment, vs.styles[style], rcText.top + vs.maxAscent, text, phase);
			x += width;
		});
	} else {
		const size_t style = st.style + styleOffset;
		DrawTextNoClipPhase(surface, rcText, vs.styles[style],
			rcText.top + vs.maxAscent,
			std::string_view(st.text + start, length), phase);
	}
}
"#;
