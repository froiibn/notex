use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, output: &Path) {
    for file in ["editor_caret_ffi.h", "editor_caret_callback.inc"] {
        let path = manifest.join("engine").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, output.join(format!("notex_{file}"))).expect("copy editor caret ABI");
    }
    for (method, name, kind, a, b) in [
        (
            "int Editor::HorizontalMove(",
            "horizontal_move",
            0,
            "static_cast<int>(iMessage)",
            "0",
        ),
        (
            "void Editor::CursorUpOrDown(",
            "cursor_up_down",
            1,
            "direction",
            "static_cast<int>(selt)",
        ),
    ] {
        let start = source.find(method).expect("original editor caret method");
        let open = start + source[start..].find(" {\n").unwrap() + 2;
        let end = open + source[open..].find("\n}\n").unwrap();
        fs::write(
            output.join(format!("notex_reference_editor_{name}.inc")),
            &source[start..end + 3],
        )
        .expect("save original caret method fixture");
        let body = format!(
            "\n#include \"notex_editor_caret_callback.inc\"\n\tnotex_editor_caret_policy(&context,{kind},{a},{b},callback);\n\tif(context.failure)std::rethrow_exception(context.failure);\n\t{}\n",
            if kind == 0 { "return 0;" } else { "" }
        );
        fs::write(output.join(format!("notex_editor_{name}_body.inc")), &body)
            .expect("write caret ABI method");
        source.replace_range(open..end, &body);
    }
    let at = source.find("void Editor::CursorUpOrDown(").unwrap();
    source.insert_str(at, "#include \"notex_editor_caret_ffi.h\"\n");
}
