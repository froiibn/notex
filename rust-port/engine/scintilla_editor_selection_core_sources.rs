use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, output: &Path) {
    for file in [
        "editor_selection_core_ffi.h",
        "editor_selection_core_callback.inc",
    ] {
        let path = manifest.join("engine").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, output.join(format!("notex_{file}"))).expect("copy selection core ABI");
    }
    for (method, name, kind, input, flags) in [
        (
            "void Editor::SetSelection(SelectionPosition currentPos_, SelectionPosition anchor_)",
            "set_selection_both",
            0,
            "{{currentPos_.Position(),currentPos_.VirtualSpace()},{anchor_.Position(),anchor_.VirtualSpace()}}",
            "0",
        ),
        (
            "void Editor::SetSelection(SelectionPosition currentPos_)",
            "set_selection_caret",
            1,
            "{{currentPos_.Position(),currentPos_.VirtualSpace()},{}}",
            "0",
        ),
        (
            "void Editor::SetEmptySelection(SelectionPosition currentPos_)",
            "set_empty_selection",
            2,
            "{{currentPos_.Position(),currentPos_.VirtualSpace()},{}}",
            "0",
        ),
        (
            "void Editor::InvalidateSelection(SelectionRange newMain, bool invalidateWholeSelection)",
            "invalidate_selection",
            3,
            "{{newMain.caret.Position(),newMain.caret.VirtualSpace()},{newMain.anchor.Position(),newMain.anchor.VirtualSpace()}}",
            "invalidateWholeSelection",
        ),
        (
            "void Editor::MovePositionTo(SelectionPosition newPos, Selection::SelTypes selt, bool ensureVisible)",
            "move_position_to",
            4,
            "{{newPos.Position(),newPos.VirtualSpace()},{}}",
            "static_cast<int>(selt)|(ensureVisible?8:0)",
        ),
    ] {
        let start = source
            .find(method)
            .expect("original editor selection-core method");
        let open = start + source[start..].find(" {\n").unwrap() + 2;
        let end = open + source[open..].find("\n}\n").unwrap();
        fs::write(
            output.join(format!("notex_reference_editor_{name}.inc")),
            &source[start..end + 3],
        )
        .expect("save original selection core fixture");
        let body = format!(
            "\n#include \"notex_editor_selection_core_callback.inc\"\n\tconst NotexNavigationRange range{input};\n\tnotex_editor_selection_core(&context,{kind},{flags},&range,callback);\n\tif(context.failure)std::rethrow_exception(context.failure);\n"
        );
        fs::write(output.join(format!("notex_editor_{name}_body.inc")), &body)
            .expect("write selection core ABI body");
        source.replace_range(open..end, &body);
    }
    let at = source.find("void Editor::InvalidateSelection(").unwrap();
    source.insert_str(at, "#include \"notex_editor_selection_core_ffi.h\"\n");
}
