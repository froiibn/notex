use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, out: &Path) {
    for file in [
        "document_find_policy_ffi.h",
        "document_find_policy_callback.inc",
    ] {
        let path = manifest.join("engine").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, out.join(format!("notex_{file}"))).unwrap();
    }
    let original = fs::read_to_string(
        manifest
            .parent()
            .unwrap()
            .join("scintilla/src/Document.cxx"),
    )
    .unwrap()
    .replace("\r\n", "\n");
    let signature = "Sci::Position Document::FindText(Sci::Position minPos, Sci::Position maxPos, const char *search,";
    let start = original.find(signature).unwrap();
    let end = start + original[start..].find("\n}\n").unwrap() + 3;
    fs::write(
        out.join("notex_reference_document_find_policy.inc"),
        &original[start..end],
    )
    .unwrap();
    for (name, signature) in [
        ("split_char", "ptrdiff_t SplitFindChar("),
        ("split_match", "bool SplitMatch("),
    ] {
        let start = original.find(signature).unwrap();
        let end = start + original[start..].find("\n}\n").unwrap() + 3;
        fs::write(
            out.join(format!("notex_reference_document_find_policy_{name}.inc")),
            &original[start..end],
        )
        .unwrap();
    }
    let start = original.find("bool Document::InGoodUTF8(").unwrap();
    let next = start
        + original[start..]
            .find("bool Document::NextCharacter(")
            .unwrap();
    let end = next + original[next..].find("\n}\n").unwrap() + 3;
    fs::write(
        out.join("notex_reference_document_find_policy_movement.inc"),
        &original[start..end],
    )
    .unwrap();
    let start = source.find(signature).unwrap();
    let open = start + source[start..].find(" {\n").unwrap() + 2;
    let end = open + source[open..].find("\n}\n").unwrap();
    let body = "\n#include \"notex_document_find_policy_callback.inc\"\n const auto result=notex_document_find_policy(&context,minPos,maxPos,reinterpret_cast<const unsigned char*>(search),static_cast<int>(flags),callback,fold);\n if(context.failure)std::rethrow_exception(context.failure);\n return result;\n";
    fs::write(out.join("notex_document_find_policy_body.inc"), body).unwrap();
    source.replace_range(open..end, body);
    source.insert_str(start, "#include \"notex_document_find_policy_ffi.h\"\n");
    // Earlier granular generators normally already remove these.  When run
    // directly on pristine source, exclude the now unreachable native scans.
    for signature in ["ptrdiff_t SplitFindChar(", "bool SplitMatch("] {
        if let Some(start) = source.find(signature) {
            let end = start + source[start..].find("\n}\n").unwrap() + 3;
            source.replace_range(start..end, "");
        }
    }
}
