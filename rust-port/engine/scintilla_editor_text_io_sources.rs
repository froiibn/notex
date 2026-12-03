use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, out: &Path) {
    for file in [
        "editor_text_io_ffi.h",
        "editor_text_io_add_callback.inc",
        "editor_text_io_read_callback.inc",
    ] {
        let path = manifest.join("engine").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, out.join(format!("notex_{file}"))).unwrap();
    }
    for (name, signature, include, call) in [
        (
            "add",
            "void Editor::AddStyledText(const char *buffer, Sci::Position appendLength)",
            "notex_editor_text_io_add_callback.inc",
            "notex_editor_add_styled(&context,reinterpret_cast<const unsigned char*>(buffer),appendLength,callback)",
        ),
        (
            "styled",
            "Sci::Position Editor::GetStyledText(char *buffer, Sci::Position cpMin, Sci::Position cpMax) const noexcept",
            "notex_editor_text_io_read_callback.inc",
            "notex_editor_read_text(&context,0,reinterpret_cast<unsigned char*>(buffer),cpMin,cpMax,callback)",
        ),
        (
            "range",
            "Sci::Position Editor::GetTextRange(char *buffer, Sci::Position cpMin, Sci::Position cpMax) const",
            "notex_editor_text_io_read_callback.inc",
            "notex_editor_read_text(&context,1,reinterpret_cast<unsigned char*>(buffer),cpMin,cpMax,callback)",
        ),
    ] {
        let start = source.find(signature).unwrap();
        let open = start + source[start..].find(" {\n").unwrap() + 2;
        let end = open + source[open..].find("\n}\n").unwrap();
        fs::write(
            out.join(format!("notex_reference_editor_text_io_{name}.inc")),
            &source[start..end + 3],
        )
        .unwrap();
        let result = if name == "add" {
            format!("{call};")
        } else {
            format!("const auto result={call};")
        };
        let returned = if name == "add" { "" } else { "return result;" };
        let body = format!(
            "\n#include \"{include}\"\n {result}\n if(context.failure)std::rethrow_exception(context.failure);\n {returned}\n"
        );
        fs::write(
            out.join(format!("notex_editor_text_io_{name}_body.inc")),
            &body,
        )
        .unwrap();
        source.replace_range(open..end, &body);
        source.insert_str(start, "#include \"notex_editor_text_io_ffi.h\"\n");
    }
}
