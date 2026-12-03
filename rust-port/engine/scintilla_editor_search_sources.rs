use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, out: &Path) {
    for file in [
        "editor_search_ffi.h",
        "editor_search_find_callback.inc",
        "editor_search_relative_callback.inc",
        "editor_search_target_callback.inc",
    ] {
        let path = manifest.join("engine").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, out.join(format!("notex_{file}"))).unwrap();
    }
    for (name, signature, kind, callback, prefix, argument) in [
        (
            "find",
            "Sci::Position Editor::FindText(\n",
            0,
            "find",
            "using NotexFindStructure=TextToFind;",
            "0",
        ),
        (
            "full",
            "Sci::Position Editor::FindTextFull(\n",
            1,
            "find",
            "using NotexFindStructure=TextToFindFull;",
            "0",
        ),
        (
            "relative",
            "Sci::Position Editor::SearchText(\n",
            2,
            "relative",
            "",
            "static_cast<int>(iMessage)",
        ),
        (
            "target",
            "Sci::Position Editor::SearchInTarget(const char *text, Sci::Position length)",
            3,
            "target",
            "",
            "0",
        ),
    ] {
        let start = source.find(signature).unwrap();
        let open = start + source[start..].find(") {").unwrap() + 3;
        let end = open + source[open..].find("\n}\n").unwrap();
        fs::write(
            out.join(format!("notex_reference_editor_search_{name}.inc")),
            &source[start..end + 3],
        )
        .unwrap();
        let body = format!(
            "\n {prefix}\n#include \"notex_editor_search_{callback}_callback.inc\"\n const auto result=notex_editor_search_find(&context,{kind},{argument},callback);\n if(context.failure)std::rethrow_exception(context.failure);\n return result;\n"
        );
        fs::write(
            out.join(format!("notex_editor_search_{name}_body.inc")),
            &body,
        )
        .unwrap();
        source.replace_range(open..end, &body);
        source.insert_str(start, "#include \"notex_editor_search_ffi.h\"\n");
    }
    let start = source
        .find("std::string Editor::CaseMapString(const std::string &s, CaseMapping caseMapping)")
        .unwrap();
    let open = start + source[start..].find(" {\n").unwrap() + 2;
    let end = open + source[open..].find("\n}\n").unwrap();
    fs::write(
        out.join("notex_reference_editor_search_case.inc"),
        &source[start..end + 3],
    )
    .unwrap();
    let body = "\n std::string ret(s);notex_editor_case_map(reinterpret_cast<unsigned char*>(ret.data()),ret.size(),static_cast<int>(caseMapping));return ret;\n";
    fs::write(out.join("notex_editor_search_case_body.inc"), body).unwrap();
    source.replace_range(open..end, body);
    source.insert_str(start, "#include \"notex_editor_search_ffi.h\"\n");
}
