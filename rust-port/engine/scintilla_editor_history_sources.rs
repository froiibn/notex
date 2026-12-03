use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, out: &Path) {
    for file in ["editor_history_ffi.h", "editor_history_callback.inc"] {
        let path = manifest.join("engine").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, out.join(format!("notex_{file}"))).unwrap();
    }
    for (name, signature, kind, a, b) in [
        (
            "remember_undo",
            "void Editor::RememberSelectionForUndo(int index)",
            0,
            "index",
            "0",
        ),
        (
            "remember_stack",
            "void Editor::RememberSelectionOntoStack(int index)",
            1,
            "index",
            "0",
        ),
        (
            "remember_redo",
            "void Editor::RememberCurrentSelectionForRedoOntoStack()",
            2,
            "0",
            "0",
        ),
        ("undo", "void Editor::Undo()", 3, "0", "0"),
        ("redo", "void Editor::Redo()", 4, "0", "0"),
        ("can_paste", "bool Editor::CanPaste()", 5, "0", "0"),
        ("select_all", "void Editor::SelectAll()", 6, "0", "0"),
        (
            "go_line",
            "void Editor::GoToLine(Sci::Line lineNo)",
            7,
            "lineNo",
            "0",
        ),
        (
            "trim",
            "void Editor::TrimAndSetSelection(Sci::Position currentPos_, Sci::Position anchor_)",
            8,
            "currentPos_",
            "anchor_",
        ),
    ] {
        let start = source.find(signature).unwrap();
        let open = start + source[start..].find(" {\n").unwrap() + 2;
        let end = open + source[open..].find("\n}\n").unwrap();
        fs::write(
            out.join(format!("notex_reference_editor_history_{name}.inc")),
            &source[start..end + 3],
        )
        .unwrap();
        let body = format!(
            "\n#include \"notex_editor_history_callback.inc\"\n [[maybe_unused]] const bool result=notex_editor_history(&context,{kind},{a},{b},callback);\n if(context.failure)std::rethrow_exception(context.failure);\n {}\n",
            if kind == 5 { "return result;" } else { "" }
        );
        fs::write(
            out.join(format!("notex_editor_history_{name}_body.inc")),
            &body,
        )
        .unwrap();
        source.replace_range(open..end, &body);
        source.insert_str(start, "#include \"notex_editor_history_ffi.h\"\n");
    }
}
