use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, output: &Path) {
    for file in ["editor_input_ffi.h", "editor_input_callback.inc"] {
        let path = manifest.join("engine").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, output.join(format!("notex_{file}"))).expect("copy editor input ABI");
    }
    for (method, name, kind, flag, external, text) in [
        (
            "void Editor::NewLine()",
            "new_line",
            0,
            "false",
            "nullptr",
            "{}",
        ),
        (
            "void Editor::FilterSelections()",
            "filter_selections",
            1,
            "false",
            "nullptr",
            "{}",
        ),
        (
            "void Editor::ClearSelectionRange(SelectionRange &range)",
            "clear_selection_range",
            2,
            "false",
            "&range",
            "{}",
        ),
        (
            "void Editor::ClearSelection(bool retainMultipleSelections)",
            "clear_selections",
            3,
            "retainMultipleSelections",
            "nullptr",
            "{}",
        ),
        (
            "void Editor::ClearAll()",
            "clear_all",
            4,
            "false",
            "nullptr",
            "{}",
        ),
        ("void Editor::Clear()", "clear", 5, "false", "nullptr", "{}"),
        (
            "void Editor::DelCharBack(bool allowLineStartDeletion)",
            "delete_back",
            6,
            "allowLineStartDeletion",
            "nullptr",
            "{}",
        ),
        (
            "void Editor::ClearBeforeTentativeStart()",
            "tentative_clear",
            7,
            "false",
            "nullptr",
            "{}",
        ),
        (
            "void Editor::InsertPaste(std::string_view text)",
            "insert_paste",
            8,
            "false",
            "nullptr",
            "text",
        ),
    ] {
        let start = source.find(method).expect("original input method");
        let open = start + source[start..].find(" {\n").unwrap() + 2;
        let end = open + source[open..].find("\n}\n").unwrap();
        fs::write(
            output.join(format!("notex_reference_editor_{name}.inc")),
            &source[start..end + 3],
        )
        .expect("save original input fixture");
        let body = format!(
            "\n\tSelectionRange *notexExternalRange={external};\n\tconst std::string_view notexInputText={text};\n#include \"notex_editor_input_callback.inc\"\n\tnotex_editor_input(&context,{kind},{flag},callback);\n\tif(context.failure)std::rethrow_exception(context.failure);\n"
        );
        fs::write(output.join(format!("notex_editor_{name}_body.inc")), &body)
            .expect("write input ABI body");
        source.replace_range(open..end, &body);
    }
    let at = source.find("void Editor::FilterSelections(").unwrap();
    source.insert_str(at, "#include \"notex_editor_input_ffi.h\"\n");
}
