use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, out: &Path) {
    for file in [
        "editor_helpers_ffi.h",
        "editor_helpers_protected_callback.inc",
        "editor_helpers_realize_callback.inc",
        "editor_helpers_serialized_callback.inc",
        "editor_helpers_restore_callback.inc",
    ] {
        let path = manifest.join("engine").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, out.join(format!("notex_{file}"))).unwrap();
    }
    for (name, signature, callback, call, returned) in [
        (
            "protected",
            "bool Editor::RangeContainsProtected(Sci::Position start, Sci::Position end) const noexcept",
            "protected",
            "return notex_editor_helper_protected(&context,start,end,false,callback);",
            "",
        ),
        (
            "protected_range",
            "bool Editor::RangeContainsProtected(const SelectionRange &range) const noexcept",
            "protected",
            "return notex_editor_helper_protected(&context,range.Start().Position(),range.End().Position(),false,callback);",
            "",
        ),
        (
            "protected_selection",
            "bool Editor::SelectionContainsProtected() const noexcept",
            "protected",
            "return notex_editor_helper_protected(&context,0,0,true,callback);",
            "",
        ),
        (
            "realize",
            "SelectionPosition Editor::RealizeVirtualSpace(const SelectionPosition &position)",
            "realize",
            "NotexNavigationRange result{};notex_editor_helper_realize(&context,&result,callback,insert);",
            "return SelectionPosition(result.caret.position,result.caret.virtualSpace);",
        ),
        (
            "serialized",
            "void Editor::SetSelectionFromSerialized(const char *serialized)",
            "serialized",
            "notex_editor_helper_state(&context,0,serialized!=nullptr,0,callback);",
            "",
        ),
        (
            "restore",
            "void Editor::RestoreSelection(Sci::Position newPos, UndoRedo history)",
            "restore",
            "notex_editor_helper_state(&context,1,newPos,static_cast<int>(history),callback);",
            "",
        ),
    ] {
        let start = source.find(signature).expect(signature);
        let open = start + source[start..].find(" {\n").unwrap() + 2;
        let end = open + source[open..].find("\n}\n").unwrap();
        fs::write(
            out.join(format!("notex_reference_editor_helpers_{name}.inc")),
            &source[start..end + 3],
        )
        .unwrap();
        let failure = if callback == "protected" {
            ""
        } else {
            "if(context.failure)std::rethrow_exception(context.failure);"
        };
        let body = format!(
            "\n#include \"notex_editor_helpers_{callback}_callback.inc\"\n {call}\n {failure}\n {returned}\n"
        );
        fs::write(
            out.join(format!("notex_editor_helpers_{name}_body.inc")),
            &body,
        )
        .unwrap();
        source.replace_range(open..end, &body);
        source.insert_str(start, "#include \"notex_editor_helpers_ffi.h\"\n");
    }
}
