use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, output: &Path) {
    for file in ["editor_scroll_ffi.h", "editor_scroll_callback.inc"] {
        let path = manifest.join("engine").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, output.join(format!("notex_{file}"))).expect("copy editor scrolling ABI");
    }
    let methods = [
        (
            "void Editor::ScrollTo(",
            "scroll_to",
            0,
            "line",
            "moveThumb",
            false,
        ),
        (
            "void Editor::HorizontalScrollTo(",
            "horizontal_scroll",
            1,
            "xPos",
            "0",
            false,
        ),
        (
            "void Editor::VerticalCentreCaret(",
            "centre_caret",
            2,
            "0",
            "0",
            false,
        ),
        (
            "void Editor::PageMove(",
            "page_move",
            3,
            "direction",
            "static_cast<int>(selt)|(stuttered?4:0)",
            false,
        ),
        (
            "void Editor::ParaUpOrDown(",
            "paragraph",
            4,
            "direction",
            "static_cast<int>(selt)",
            false,
        ),
        (
            "Sci::Position Editor::HomeWrapPosition(",
            "home_wrap",
            5,
            "position",
            "0",
            true,
        ),
        (
            "Sci::Position Editor::VCHomeDisplayPosition(",
            "vc_home_display",
            6,
            "position",
            "0",
            true,
        ),
        (
            "Sci::Position Editor::VCHomeWrapPosition(",
            "vc_home_wrap",
            7,
            "position",
            "0",
            true,
        ),
        (
            "Sci::Position Editor::LineEndWrapPosition(",
            "end_wrap",
            8,
            "position",
            "0",
            true,
        ),
    ];
    for (method, name, kind, a, b, returns) in methods {
        let start = source
            .find(method)
            .expect("original editor scrolling method");
        let open = start + source[start..].find(" {\n").expect("editor scrolling body") + 2;
        let end = open
            + source[open..]
                .find("\n}\n")
                .expect("end editor scrolling method");
        fs::write(
            output.join(format!("notex_reference_editor_{name}.inc")),
            &source[start..end + 3],
        )
        .expect("save independent scrolling reference");
        let body = format!(
            "\n#include \"notex_editor_scroll_callback.inc\"\n\tconst auto result=notex_editor_scroll_policy(&context,{kind},{a},{b},callback);\n\tif(context.failure)std::rethrow_exception(context.failure);\n\t{}\n",
            if returns {
                "return result;"
            } else {
                "static_cast<void>(result);"
            }
        );
        fs::write(output.join(format!("notex_editor_{name}_body.inc")), &body)
            .expect("write scrolling ABI body");
        source.replace_range(open..end, &body);
    }
    let at = source.find("void Editor::ScrollTo(").unwrap();
    source.insert_str(at, "#include \"notex_editor_scroll_ffi.h\"\n");
}
