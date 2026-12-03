use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, output: &Path) {
    for file in [
        "editor_legacy_full_ffi.h",
        "editor_legacy_full_callback.inc",
        "editor_legacy_move_callback.inc",
        "editor_legacy_split_callback.inc",
        "editor_legacy_paste_callback.inc",
    ] {
        let path = manifest.join("engine").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, output.join(format!("notex_{file}"))).unwrap();
    }
    let path = manifest.parent().unwrap().join("scintilla/src/Editor.cxx");
    println!("cargo:rerun-if-changed={}", path.display());
    let original = fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    for (name, signature, kind, argument, returns) in [
        (
            "case",
            "void Editor::ChangeCaseOfSelection(CaseMapping caseMapping)",
            0,
            "static_cast<int>(caseMapping)",
            false,
        ),
        ("transpose", "void Editor::LineTranspose()", 1, "0", false),
        ("reverse", "void Editor::LineReverse()", 2, "0", false),
        (
            "delete",
            "int Editor::DelWordOrLine(Message iMessage)",
            3,
            "static_cast<int>(iMessage)",
            true,
        ),
        (
            "move",
            "void Editor::MoveSelectedLines(int lineDelta)",
            4,
            "lineDelta",
            false,
        ),
        (
            "split",
            "void Editor::LinesSplit(int pixelWidth)",
            5,
            "pixelWidth",
            false,
        ),
        (
            "paste",
            "void Editor::PasteRectangular(SelectionPosition pos, std::string_view text)",
            6,
            "0",
            false,
        ),
    ] {
        let start = original.find(signature).unwrap();
        let end = start + original[start..].find("\n}\n").unwrap() + 3;
        fs::write(
            output.join(format!("notex_reference_editor_legacy_full_{name}.inc")),
            &original[start..end],
        )
        .unwrap();
        let start = source.find(signature).unwrap();
        let open = start + source[start..].find(" {\n").unwrap() + 2;
        let end = open + source[open..].find("\n}\n").unwrap();
        let body = format!(
            "\n#include \"notex_editor_legacy_full_callback.inc\"\n\tnotex_editor_legacy_full(&context,{kind},{argument},callback,insert);\n\tif(context.failure)std::rethrow_exception(context.failure);\n{}",
            if returns { "\treturn 0;\n" } else { "" }
        );
        let body = if kind == 4 {
            body.replace(
                "notex_editor_legacy_full_callback.inc",
                "notex_editor_legacy_move_callback.inc",
            )
        } else if kind == 5 {
            body.replace(
                "notex_editor_legacy_full_callback.inc",
                "notex_editor_legacy_split_callback.inc",
            )
        } else if kind == 6 {
            body.replace("notex_editor_legacy_full_callback.inc","notex_editor_legacy_paste_callback.inc").replace("notex_editor_legacy_full(&context,6,0,callback,insert)","notex_editor_legacy_paste(&context,{pos.Position(),pos.VirtualSpace()},reinterpret_cast<const unsigned char*>(text.data()),text.size(),callback,insert)")
        } else {
            body
        };
        fs::write(
            output.join(format!("notex_editor_legacy_full_{name}_body.inc")),
            &body,
        )
        .unwrap();
        source.replace_range(open..end, &body);
        source.insert_str(start, "#include \"notex_editor_legacy_full_ffi.h\"\n");
    }
}
