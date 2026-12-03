use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, out: &Path) {
    for file in [
        "editor_replace_ffi.h",
        "editor_replace_callback.inc",
        "editor_capture_tag_callback.inc",
    ] {
        let path = manifest.join("engine").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, out.join(format!("notex_{file}"))).unwrap();
    }
    for (name, signature, include, call) in [
        (
            "replace",
            "Sci::Position Editor::ReplaceTarget(ReplaceType replaceType, std::string_view text)",
            "notex_editor_replace_callback.inc",
            "notex_editor_replace_target(&context,static_cast<int>(replaceType),callback)",
        ),
        (
            "tag",
            "Sci::Position Editor::GetTag(char *tagValue, int tagNumber)",
            "notex_editor_capture_tag_callback.inc",
            "notex_editor_capture_tag(&context,tagNumber,reinterpret_cast<unsigned char*>(tagValue),callback)",
        ),
    ] {
        let start = source.find(signature).unwrap();
        let open = start + source[start..].find(" {\n").unwrap() + 2;
        let end = open + source[open..].find("\n}\n").unwrap();
        fs::write(
            out.join(format!("notex_reference_editor_replace_{name}.inc")),
            &source[start..end + 3],
        )
        .unwrap();
        let body = format!(
            "\n#include \"{include}\"\n const auto result={call};\n if(context.failure)std::rethrow_exception(context.failure);\n return result;\n"
        );
        fs::write(
            out.join(format!("notex_editor_replace_{name}_body.inc")),
            &body,
        )
        .unwrap();
        source.replace_range(open..end, &body);
        source.insert_str(start, "#include \"notex_editor_replace_ffi.h\"\n");
    }
}
