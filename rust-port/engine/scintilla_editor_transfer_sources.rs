use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, out: &Path) {
    for file in [
        "editor_transfer_ffi.h",
        "editor_transfer_duplicate_callback.inc",
        "editor_transfer_matches_callback.inc",
        "editor_transfer_paste_callback.inc",
    ] {
        let path = manifest.join("engine").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, out.join(format!("notex_{file}"))).unwrap();
    }
    for (name, signature, kind, argument) in [
        (
            "duplicate",
            "void Editor::Duplicate(bool forLine)",
            0,
            "forLine",
        ),
        (
            "matches",
            "void Editor::MultipleSelectAdd(AddNumber addNumber)",
            1,
            "static_cast<int>(addNumber)",
        ),
        (
            "paste",
            "void Editor::InsertPasteShape(std::string_view text, PasteShape shape)",
            2,
            "static_cast<int>(shape)",
        ),
    ] {
        let start = source.find(signature).unwrap();
        let open = start + source[start..].find(" {\n").unwrap() + 2;
        let end = open + source[open..].find("\n}\n").unwrap();
        fs::write(
            out.join(format!("notex_reference_editor_transfer_{name}.inc")),
            &source[start..end + 3],
        )
        .unwrap();
        let body = format!(
            "\n#include \"notex_editor_transfer_{name}_callback.inc\"\n notex_editor_transfer(&context,{kind},{argument},callback,insert);\n if(context.failure)std::rethrow_exception(context.failure);\n"
        );
        fs::write(
            out.join(format!("notex_editor_transfer_{name}_body.inc")),
            &body,
        )
        .unwrap();
        source.replace_range(open..end, &body);
        source.insert_str(start, "#include \"notex_editor_transfer_ffi.h\"\n");
    }
}
