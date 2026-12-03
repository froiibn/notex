use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, out: &Path) {
    for file in [
        "editor_selection_messages_ffi.h",
        "editor_selection_messages_callback.inc",
    ] {
        let path = manifest.join("engine").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, out.join(format!("notex_{file}"))).unwrap();
    }
    for (name, signature, kind, call) in [
        (
            "indexed",
            "void Editor::SetSelectionNMessage(Message iMessage, uptr_t wParam, sptr_t lParam)",
            0,
            "static_cast<int>(iMessage),wParam,lParam,false",
        ),
        (
            "mode",
            "void Editor::SetSelectionMode(uptr_t wParam, bool setMoveExtends)",
            1,
            "0,wParam,0,setMoveExtends",
        ),
    ] {
        let start = source.find(signature).unwrap();
        let open = start + source[start..].find(" {\n").unwrap() + 2;
        let end = open + source[open..].find("\n}\n").unwrap();
        fs::write(
            out.join(format!(
                "notex_reference_editor_selection_messages_{name}.inc"
            )),
            &source[start..end + 3],
        )
        .unwrap();
        let body = format!(
            "\n#include \"notex_editor_selection_messages_callback.inc\"\n notex_editor_selection_messages(&context,{kind},{call},callback);\n if(context.failure)std::rethrow_exception(context.failure);\n"
        );
        fs::write(
            out.join(format!("notex_editor_selection_messages_{name}_body.inc")),
            &body,
        )
        .unwrap();
        source.replace_range(open..end, &body);
        source.insert_str(
            start,
            "#include \"notex_editor_selection_messages_ffi.h\"\n",
        );
    }
    let start = source
        .find("constexpr Selection::SelTypes SelTypeFromMode(SelectionMode mode)")
        .unwrap();
    let end = start + source[start..].find("\n}\n").unwrap() + 3;
    fs::write(
        out.join("notex_reference_editor_selection_messages_map.inc"),
        &source[start..end],
    )
    .unwrap();
    source.replace_range(start..end, "");
}
