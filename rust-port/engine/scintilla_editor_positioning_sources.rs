use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, output: &Path) {
    for file in [
        "editor_positioning_ffi.h",
        "editor_positioning_callback.inc",
    ] {
        let path = manifest.join("engine").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, output.join(format!("notex_{file}"))).expect("copy editor positioning ABI");
    }
    for (method, name, kind, input, direction, line_end) in [
        (
            "SelectionPosition Editor::ClampPositionIntoDocument(SelectionPosition sp) const",
            "clamp_position",
            0,
            "{{sp.Position(),sp.VirtualSpace()},{}}",
            "0",
            "false",
        ),
        (
            "SelectionPosition Editor::MovePositionOutsideChar(SelectionPosition pos, Sci::Position moveDir, bool checkLineEnd) const",
            "outside_character",
            1,
            "{{pos.Position(),pos.VirtualSpace()},{}}",
            "moveDir",
            "checkLineEnd",
        ),
        (
            "SelectionPosition Editor::MovePositionSoVisible(SelectionPosition pos, int moveDir)",
            "visible_position",
            2,
            "{{pos.Position(),pos.VirtualSpace()},{}}",
            "moveDir",
            "true",
        ),
        (
            "void Editor::SetLastXChosen()",
            "last_x",
            3,
            "{}",
            "0",
            "false",
        ),
    ] {
        let start = source.find(method).expect("original positioning method");
        let open = start + source[start..].find(" {\n").unwrap() + 2;
        let end = open + source[open..].find("\n}\n").unwrap();
        fs::write(
            output.join(format!("notex_reference_editor_{name}.inc")),
            &source[start..end + 3],
        )
        .expect("save original positioning fixture");
        let body = format!(
            "\n\tconst bool notexCheckLineEnd={line_end};\n#include \"notex_editor_positioning_callback.inc\"\n\tNotexNavigationRange range{input};\n\tnotex_editor_positioning(&context,{kind},{direction},notexCheckLineEnd,&range,callback);\n\tif(context.failure)std::rethrow_exception(context.failure);\n\t{}\n",
            if kind == 3 {
                ""
            } else {
                "return SelectionPosition(range.caret.position,range.caret.virtualSpace);"
            }
        );
        fs::write(output.join(format!("notex_editor_{name}_body.inc")), &body)
            .expect("write positioning ABI body");
        source.replace_range(open..end, &body);
    }
    let at = source
        .find("SelectionPosition Editor::ClampPositionIntoDocument(")
        .unwrap();
    source.insert_str(at, "#include \"notex_editor_positioning_ffi.h\"\n");
}
