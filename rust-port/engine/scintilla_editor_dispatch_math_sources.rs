use std::{fs, path::Path};

const DECLARATIONS: &str = r#"
#include <cstddef>
#include <cstdint>
extern "C" ptrdiff_t notex_editor_dispatch_offset(ptrdiff_t,ptrdiff_t) noexcept;
extern "C" ptrdiff_t notex_editor_dispatch_negate(ptrdiff_t) noexcept;
extern "C" int notex_editor_dispatch_caret(int,ptrdiff_t,int) noexcept;
extern "C" int notex_editor_dispatch_scroll(int,uintptr_t,double) noexcept;
extern "C" double notex_editor_dispatch_scale(ptrdiff_t) noexcept;
extern "C" float notex_editor_dispatch_image_scale(float) noexcept;
extern "C" double notex_editor_dispatch_stroke_units(double) noexcept;
"#;

pub fn postprocess(editor: &Path) {
    let mut source = fs::read_to_string(editor).unwrap();
    for (before, after) in [
        ("editor.pdoc->CharAt(position - 1)","editor.pdoc->CharAt(notex_editor_dispatch_offset(position,-1))"),
        ("editor.targetRange.end.Add(-width)","editor.targetRange.end.Add(notex_editor_dispatch_negate(width))"),
        ("PositionFromUPtr(wParam) - 1, -1, true", "notex_editor_dispatch_offset(PositionFromUPtr(wParam),-1), -1, true"),
        ("PositionFromUPtr(wParam) + 1, 1, true", "notex_editor_dispatch_offset(PositionFromUPtr(wParam),1), 1, true"),
        ("ScrollTo(topLine + lParam)", "ScrollTo(notex_editor_dispatch_offset(topLine,lParam))"),
        ("HorizontalScrollTo(xOffset + static_cast<int>(static_cast<int>(wParam) * vs.spaceWidth))", "HorizontalScrollTo(notex_editor_dispatch_scroll(xOffset,wParam,vs.spaceWidth))"),
        ("lastXChosen += static_cast<int>(lParam) - vs.leftMarginWidth", "lastXChosen = notex_editor_dispatch_caret(lastXChosen,lParam,vs.leftMarginWidth)"),
        ("lastXChosen += static_cast<int>(lParam) - vs.ms[wParam].width", "lastXChosen = notex_editor_dispatch_caret(lastXChosen,lParam,vs.ms[wParam].width)"),
        ("pcs->InsertLines(0, pdoc->LinesTotal() - 1)", "pcs->InsertLines(0,notex_editor_dispatch_offset(pdoc->LinesTotal(),-1))"),
        ("static_cast<XYPOSITION>(lParam) / 100.0f", "notex_editor_dispatch_scale(lParam)"),
        ("scaleRGBAImage / 100.0f", "notex_editor_dispatch_image_scale(scaleRGBAImage)"),
        ("static_cast<XYPOSITION>(lParam) / strokeWidthScale", "notex_editor_dispatch_scale(lParam)"),
        ("vs.indicators[wParam].strokeWidth * strokeWidthScale", "notex_editor_dispatch_stroke_units(vs.indicators[wParam].strokeWidth)"),
    ] {
        let expected = if before.starts_with("pcs->InsertLines") { 2 } else { 1 };
        assert_eq!(source.matches(before).count(), expected, "Editor math adapter: {before}");
        source = source.replace(before, after);
    }
    source.insert_str(0, DECLARATIONS);
    fs::write(editor, source).unwrap();
}

// Extract exact expressions from the vendor method for the independent gate.
pub fn prepare_tests(repository: &Path, output: &Path) {
    let path = repository.join("scintilla/src/Editor.cxx");
    println!("cargo:rerun-if-changed={}", path.display());
    let source = fs::read_to_string(path).unwrap();
    let mut fixture = String::from(DECLARATIONS);
    for (name, expression, args, result) in [
        ("Negate", "-widthChar", "ptrdiff_t widthChar", "ptrdiff_t"),
        ("Before", "PositionFromUPtr(wParam) - 1", "uintptr_t wParam", "ptrdiff_t"),
        ("After", "PositionFromUPtr(wParam) + 1", "uintptr_t wParam", "ptrdiff_t"),
        ("Vertical", "topLine + lParam", "ptrdiff_t topLine,ptrdiff_t lParam", "ptrdiff_t"),
        ("Horizontal", "xOffset + static_cast<int>(static_cast<int>(wParam) * vs.spaceWidth)", "int xOffset,uintptr_t wParam,Width vs", "int"),
        ("Caret", "static_cast<int>(lParam) - vs.leftMarginWidth", "ptrdiff_t lParam,Width vs", "int"),
        ("Marker", "static_cast<XYPOSITION>(lParam) / 100.0f", "ptrdiff_t lParam", "double"),
        ("Image", "scaleRGBAImage / 100.0f", "float scaleRGBAImage", "float"),
        ("Stroke", "static_cast<XYPOSITION>(lParam) / strokeWidthScale", "ptrdiff_t lParam", "double"),
        ("StrokeUnits", "vs.indicators[wParam].strokeWidth * strokeWidthScale", "Style vs,uintptr_t wParam", "double"),
    ] {
        let start = source.find(expression).expect(name);
        let original = &source[start..start + expression.len()];
        fixture.push_str(&format!("{result} Original{name}({args}){{return {original};}}\n"));
    }
    fs::write(output.join("notex_editor_dispatch_math_reference.inc"), fixture).unwrap();
}
