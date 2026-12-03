use std::{fs, path::Path};

pub fn replace(source: &mut String, output: &Path) {
    let method = source
        .find("\nvoid Editor::PasteRectangular(SelectionPosition pos, std::string_view text)")
        .expect("original Scintilla rectangular paste");
    let first = method
        + source[method..]
            .find("\n\twhile ((!text.empty()) && IsEOLCharacter(text.back()))")
            .expect("original Scintilla paste row loop");
    let last = first
        + source[first..]
            .find("\n\tSetEmptySelection(pos);")
            .expect("end of Scintilla paste row loop");
    let native_first = first
        + source[first..last]
            .find("\n\t\t\tif (line >= pdoc->LinesTotal())")
            .expect("original Scintilla paste placement");
    let native_last = native_first
        + source[native_first..last]
            .find("\n\t\t\tprevCr = ")
            .expect("end of Scintilla paste placement");
    let placement = source[native_first..native_last]
        .replace("\n\t\t\t", "\n\t\t")
        .replace("(i + 1 < text.length())", "step.hasMore");
    let migrated = LOOP.replace("/* Native placement. */", &placement);
    fs::write(
        output.join("notex_reference_editor_rectangular_paste.inc"),
        &source[first..last],
    )
    .expect("write original Scintilla rectangular paste fixture");
    fs::write(
        output.join("notex_editor_rectangular_paste_bridge.inc"),
        BRIDGE,
    )
    .expect("write migrated Scintilla paste bridge fixture");
    fs::write(
        output.join("notex_editor_rectangular_paste_loop.inc"),
        &migrated,
    )
    .expect("write migrated Scintilla paste loop fixture");
    source.replace_range(first..last, &migrated);
    source.insert_str(method, BRIDGE);
}

const BRIDGE: &str = r#"
namespace {

struct NotexPasteStep {
	size_t bytes;
	bool lineEnd;
	bool lineAdvance;
	bool endsCr;
	bool hasMore;
};

extern "C" size_t notex_rectangle_paste_length(const char *, size_t) noexcept;
extern "C" NotexPasteStep notex_rectangle_paste_step(const char *, size_t, bool) noexcept;

}
"#;

const LOOP: &str = r#"
	text = text.substr(0, notex_rectangle_paste_length(text.data(), text.size()));
	while (!text.empty()) {
		const auto step = notex_rectangle_paste_step(text.data(), text.size(), prevCr);
		for (size_t i = 0; i < step.bytes; ++i) {
			const Sci::Position lengthInserted = pdoc->InsertString(sel.MainCaret(), text.substr(i, 1));
			sel.RangeMain().caret.Add(lengthInserted);
		}
		if (!step.lineEnd)
			break;
		line += step.lineAdvance;/* Native placement. */
		prevCr = step.endsCr;
		text.remove_prefix(step.bytes + 1);
	}
"#;
