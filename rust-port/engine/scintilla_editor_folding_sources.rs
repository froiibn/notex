use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, out: &Path) {
    for file in ["editor_folding_ffi.h", "editor_folding_callback.inc"] {
        let path = manifest.join("engine").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, out.join(format!("notex_{file}"))).unwrap();
    }
    for (name, signature, kind, a, b, c, returned) in [
        (
            "expand",
            "Sci::Line Editor::ExpandLine(Sci::Line line)",
            0,
            "line",
            "0",
            "0",
            true,
        ),
        (
            "set",
            "void Editor::SetFoldExpanded(Sci::Line lineDoc, bool expanded)",
            1,
            "lineDoc",
            "expanded",
            "0",
            false,
        ),
        (
            "line",
            "void Editor::FoldLine(Sci::Line line, FoldAction action)",
            2,
            "line",
            "static_cast<int>(action)",
            "0",
            false,
        ),
        (
            "children",
            "void Editor::FoldExpand(Sci::Line line, FoldAction action, FoldLevel level)",
            3,
            "line",
            "static_cast<int>(action)",
            "static_cast<int>(level)",
            false,
        ),
        (
            "contracted",
            "Sci::Line Editor::ContractedFoldNext(Sci::Line lineStart) const noexcept",
            4,
            "lineStart",
            "0",
            "0",
            true,
        ),
        (
            "all",
            "void Editor::FoldAll(FoldAction action)",
            5,
            "0",
            "static_cast<int>(action)",
            "0",
            false,
        ),
        (
            "changed",
            "void Editor::FoldChanged(Sci::Line line, FoldLevel levelNow, FoldLevel levelPrev)",
            6,
            "line",
            "static_cast<int>(levelNow)",
            "static_cast<int>(levelPrev)",
            false,
        ),
        (
            "need",
            "void Editor::NeedShown(Sci::Position pos, Sci::Position len)",
            7,
            "pos",
            "len",
            "0",
            false,
        ),
    ] {
        let start = source.find(signature).unwrap();
        let open = start + source[start..].find(" {\n").unwrap() + 2;
        let end = open + source[open..].find("\n}\n").unwrap();
        fs::write(
            out.join(format!("notex_reference_editor_folding_{name}.inc")),
            &source[start..end + 3],
        )
        .unwrap();
        let body = format!(
            "\n#include \"notex_editor_folding_callback.inc\"\n [[maybe_unused]] const auto result=notex_editor_folding(&context,{kind},{a},{b},{c},callback);\n if(context.failure)std::rethrow_exception(context.failure);\n {}\n",
            if returned { "return result;" } else { "" }
        );
        fs::write(
            out.join(format!("notex_editor_folding_{name}_body.inc")),
            &body,
        )
        .unwrap();
        source.replace_range(open..end, &body);
        source.insert_str(start, "#include \"notex_editor_folding_ffi.h\"\n");
    }
}
