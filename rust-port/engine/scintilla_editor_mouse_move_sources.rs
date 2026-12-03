use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, output: &Path) {
    for file in ["editor_mouse_move_ffi.h", "editor_mouse_move_callback.inc"] {
        let path = manifest.join("engine").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, output.join(format!("notex_{file}"))).expect("copy mouse movement ABI");
    }
    let start = source
        .find("void Editor::ButtonMoveWithModifiers(Point pt, unsigned int, KeyMod modifiers)")
        .expect("original button movement method");
    let open = start + source[start..].find(" {\n").unwrap() + 2;
    let end = open + source[open..].find("\n}\n").unwrap();
    fs::write(
        output.join("notex_reference_editor_button_move.inc"),
        &source[start..end + 3],
    )
    .expect("save original button movement fixture");
    let body = "\n#include \"notex_editor_mouse_move_callback.inc\"\n\tconst NotexEditorPointerPoint point{pt.x,pt.y};\n\tnotex_editor_button_move(&context,static_cast<int>(modifiers),&point,callback);\n\tif(context.failure)std::rethrow_exception(context.failure);\n";
    fs::write(output.join("notex_editor_button_move_body.inc"), body)
        .expect("write button movement ABI body");
    source.replace_range(open..end, body);
    source.insert_str(start, "#include \"notex_editor_mouse_move_ffi.h\"\n");
}
