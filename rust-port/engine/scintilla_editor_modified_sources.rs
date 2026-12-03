use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, out: &Path) {
    for file in ["editor_modified_ffi.h", "editor_modified_callback.inc"] {
        let path = manifest.join("engine").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, out.join(format!("notex_{file}"))).unwrap();
    }
    let path = manifest
        .parent()
        .unwrap()
        .join("scintilla/include/ScintillaTypes.h");
    println!("cargo:rerun-if-changed={}", path.display());
    let types = fs::read_to_string(path).unwrap();
    let start = types.find("enum class ModificationFlags {").unwrap();
    let end = start + types[start..].find("};").unwrap();
    let mut constants = String::new();
    for line in types[start..end].lines() {
        if let Some((name, value)) = line.trim().split_once(" = ") {
            constants += &format!(
                "pub const {}:i32={};\n",
                name.trim(),
                value.trim().trim_end_matches(',')
            );
        }
    }
    fs::write(out.join("notex_editor_modification_flags.rs"), constants).unwrap();
    for (name, signature, wrap) in [
        (
            "wrap",
            "void Editor::CheckModificationForWrap(DocModification mh)",
            true,
        ),
        (
            "modified",
            "void Editor::NotifyModified(Document *, DocModification mh, void *)",
            false,
        ),
    ] {
        let start = source.find(signature).unwrap();
        let open = start + source[start..].find(" {\n").unwrap() + 2;
        let end = open + source[open..].find("\n}\n").unwrap();
        fs::write(
            out.join(format!("notex_reference_editor_modified_{name}.inc")),
            &source[start..end + 3],
        )
        .unwrap();
        let body = format!(
            "\n#include \"notex_editor_modified_callback.inc\"\n notex_editor_modified(&context,{wrap},&mh,callback);\n if(context.failure)std::rethrow_exception(context.failure);\n"
        );
        fs::write(
            out.join(format!("notex_editor_modified_{name}_body.inc")),
            &body,
        )
        .unwrap();
        source.replace_range(open..end, &body);
        source.insert_str(start, "#include \"notex_editor_modified_ffi.h\"\n");
    }
    let document_header = manifest.parent().unwrap().join("scintilla/src/Document.h");
    println!("cargo:rerun-if-changed={}", document_header.display());
    let document_header = fs::read_to_string(document_header)
        .unwrap()
        .replace("\r\n", "\n");
    let start = document_header.find("class DocModification {").unwrap();
    let end = start + document_header[start..].find("\n};").unwrap() + 3;
    fs::write(
        out.join("notex_reference_doc_modification_class.inc"),
        &document_header[start..end],
    )
    .unwrap();
    let original = fs::read_to_string(manifest.parent().unwrap().join("scintilla/src/Editor.cxx"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut helpers = String::new();
    for name in [
        "CanDeferToLastStep",
        "CanEliminate",
        "IsLastStep",
        "MovePositionForInsertion",
        "MovePositionForDeletion",
        "IsAllSpacesOrTabs",
        "AllowVirtualSpace",
    ] {
        let needle = format!("{name}(");
        let found = original.find(&needle).unwrap();
        let start = original[..found].rfind('\n').unwrap() + 1;
        let end = found + original[found..].find("\n}\n").unwrap() + 3;
        helpers.push_str(&original[start..end]);
        helpers.push('\n');
        if source.matches(&needle).count() == 1 {
            let found = source.find(&needle).unwrap();
            let start = source[..found].rfind('\n').unwrap() + 1;
            let end = found + source[found..].find("\n}\n").unwrap() + 3;
            source.replace_range(start..end, "");
        }
    }
    fs::write(
        out.join("notex_reference_editor_modification_helpers.inc"),
        helpers,
    )
    .unwrap();
}
