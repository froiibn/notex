use std::{fs, path::Path};
pub fn generate(repository: &Path, output: &Path) {
    let mut source = fs::read_to_string(repository.join("scintilla/win32/PlatWin.h"))
        .unwrap()
        .replace("\r\n", "\n");
    let first = source.find("class MouseWheelDelta {").unwrap();
    let last = first + source[first..].find("\n};").unwrap() + 3;
    let original = &source[first..last];
    fs::write(
        output.join("notex_reference_windows_wheel.inc"),
        original.replace("class MouseWheelDelta {", "struct MouseWheelDelta {"),
    )
    .unwrap();
    let mut class = original.to_owned();
    let start = class
        .find("\tbool Accumulate(WPARAM wParam) noexcept {")
        .unwrap();
    let end = start + class[start..].find("\n\t}\n").unwrap() + 3;
    class.replace_range(start..end,"\tbool Accumulate(WPARAM wParam)noexcept{return notex_windows_wheel_accumulate(&wheelDelta,wParam);}");
    let start = class.find("\tint Actions() noexcept {").unwrap();
    let end = start + class[start..].find("\n\t}\n").unwrap() + 3;
    class.replace_range(
        start..end,
        "\tint Actions()noexcept{return notex_windows_wheel_actions(&wheelDelta);}",
    );
    let replacement = format!(
        "extern \"C\" bool notex_windows_wheel_accumulate(int *,uintptr_t)noexcept;\nextern \"C\" int notex_windows_wheel_actions(int *)noexcept;\nstatic_assert(WHEEL_DELTA==120&&sizeof(int)==4);\n{class}"
    );
    fs::write(
        output.join("notex_windows_wheel_adapter.inc"),
        replacement.replace("class MouseWheelDelta {", "struct MouseWheelDelta {"),
    )
    .unwrap();
    source.replace_range(first..last, &replacement);
    fs::write(output.join("PlatWin.h"), source).unwrap();
}
