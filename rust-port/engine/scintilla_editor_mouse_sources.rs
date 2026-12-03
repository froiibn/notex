use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, output: &Path) {
    for file in ["editor_mouse_ffi.h", "editor_mouse_callback.inc"] {
        let path = manifest.join("engine").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, output.join(format!("notex_{file}"))).expect("copy mouse controller ABI");
    }
    for (method, name, kind, time) in [
        (
            "void Editor::ButtonDownWithModifiers(Point pt, unsigned int curTime, KeyMod modifiers)",
            "button_down",
            0,
            "curTime",
        ),
        (
            "void Editor::ButtonUpWithModifiers(Point pt, unsigned int curTime, KeyMod modifiers)",
            "button_up",
            1,
            "curTime",
        ),
        (
            "void Editor::RightButtonDownWithModifiers(Point pt, unsigned int, KeyMod modifiers)",
            "right_button_down",
            2,
            "0",
        ),
    ] {
        let start = source.find(method).expect("original mouse-button method");
        let open = start + source[start..].find(" {\n").unwrap() + 2;
        let end = open + source[open..].find("\n}\n").unwrap();
        fs::write(
            output.join(format!("notex_reference_editor_{name}.inc")),
            &source[start..end + 3],
        )
        .expect("save original mouse-button fixture");
        let body = format!(
            "\n#include \"notex_editor_mouse_callback.inc\"\n\tconst NotexEditorPointerPoint point{{pt.x,pt.y}};\n\tnotex_editor_mouse_policy(&context,{kind},{time},static_cast<int>(modifiers),&point,callback);\n\tif(context.failure)std::rethrow_exception(context.failure);\n"
        );
        fs::write(output.join(format!("notex_editor_{name}_body.inc")), &body)
            .expect("write mouse button ABI body");
        source.replace_range(open..end, &body);
    }
    for (method, name) in [
        (
            "bool Close(Point pt1, Point pt2, Point threshold)",
            "mouse_close",
        ),
        (
            "constexpr bool AllowVirtualSpace(VirtualSpace virtualSpaceOptions, bool rectangular)",
            "mouse_virtual",
        ),
    ] {
        let start = source.find(method).expect("original mouse point helper");
        let open = start + source[start..].find(" {\n").unwrap() + 2;
        let end = open + source[open..].find("\n}\n").unwrap();
        fs::write(
            output.join(format!("notex_reference_editor_{name}.inc")),
            &source[start..end + 3],
        )
        .expect("save original mouse helper fixture");
    }
    let at = source
        .find("void Editor::ButtonDownWithModifiers(")
        .unwrap();
    source.insert_str(at, "#include \"notex_editor_mouse_ffi.h\"\n");
}
