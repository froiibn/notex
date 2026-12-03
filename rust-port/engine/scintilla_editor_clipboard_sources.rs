use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, out: &Path) {
    for file in [
        "editor_clipboard_ffi.h",
        "editor_clipboard_callback.inc",
        "editor_clipboard_range_callback.inc",
    ] {
        let path = manifest.join("engine").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, out.join(format!("notex_{file}"))).unwrap();
    }
    for (name, signature, kind, argument, a, b, destination, input, length) in [
        (
            "line",
            "bool Editor::CopyLineRange(SelectionText *ss, bool allowProtected)",
            0,
            "allowProtected",
            "0",
            "0",
            "ss",
            "nullptr",
            "0",
        ),
        (
            "selection",
            "void Editor::CopySelectionRange(SelectionText *ss, bool allowLineCopy)",
            1,
            "allowLineCopy",
            "0",
            "0",
            "ss",
            "nullptr",
            "0",
        ),
        (
            "range_text",
            "std::string Editor::RangeText(Sci::Position start, Sci::Position end) const",
            2,
            "0",
            "start",
            "end",
            "nullptr",
            "nullptr",
            "0",
        ),
        (
            "copy_line",
            "void Editor::CopyAllowLine()",
            3,
            "0",
            "0",
            "0",
            "nullptr",
            "nullptr",
            "0",
        ),
        (
            "cut_line",
            "void Editor::CutAllowLine()",
            4,
            "0",
            "0",
            "0",
            "nullptr",
            "nullptr",
            "0",
        ),
        (
            "cut",
            "void Editor::Cut()",
            5,
            "0",
            "0",
            "0",
            "nullptr",
            "nullptr",
            "0",
        ),
        (
            "copy_range",
            "void Editor::CopyRangeToClipboard(Sci::Position start, Sci::Position end)",
            6,
            "0",
            "start",
            "end",
            "nullptr",
            "nullptr",
            "0",
        ),
        (
            "copy_text",
            "void Editor::CopyText(size_t length, const char *text)",
            7,
            "0",
            "0",
            "0",
            "nullptr",
            "text",
            "length",
        ),
        (
            "delete_line",
            "void Editor::LineDelete()",
            8,
            "0",
            "0",
            "0",
            "nullptr",
            "nullptr",
            "0",
        ),
    ] {
        let start = source.find(signature).unwrap();
        let open = start + source[start..].find(" {\n").unwrap() + 2;
        let end = open + source[open..].find("\n}\n").unwrap();
        fs::write(
            out.join(format!("notex_reference_editor_clipboard_{name}.inc")),
            &source[start..end + 3],
        )
        .unwrap();
        let callback = if kind == 2 { "range" } else { "main" };
        let include = if callback == "range" {
            "notex_editor_clipboard_range_callback.inc"
        } else {
            "notex_editor_clipboard_callback.inc"
        };
        let returned = if kind == 0 {
            "return result;"
        } else if kind == 2 {
            "if(context.text)return std::move(*context.text);return {};"
        } else {
            ""
        };
        let body = format!(
            "\n [[maybe_unused]] SelectionText*notexDestination={destination};[[maybe_unused]] const char*notexInput={input};[[maybe_unused]] const size_t notexLength={length};\n#include \"{include}\"\n [[maybe_unused]] const bool result=notex_editor_clipboard(&context,{kind},{argument},{a},{b},callback);\n if(context.failure)std::rethrow_exception(context.failure);\n {returned}\n"
        );
        fs::write(
            out.join(format!("notex_editor_clipboard_{name}_body.inc")),
            &body,
        )
        .unwrap();
        source.replace_range(open..end, &body);
        source.insert_str(start, "#include \"notex_editor_clipboard_ffi.h\"\n");
    }
}
