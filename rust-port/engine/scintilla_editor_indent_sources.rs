use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, output: &Path) {
    for file in ["editor_indent_ffi.h", "editor_indent_callback.inc"] {
        let path = manifest.join("engine").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, output.join(format!("notex_{file}"))).expect("copy editor indent ABI");
    }
    let start = source
        .find("void Editor::Indent(bool forwards, bool lineIndent)")
        .expect("original indentation method");
    let open = start + source[start..].find(" {\n").unwrap() + 2;
    let end = open + source[open..].find("\n}\n").unwrap();
    fs::write(
        output.join("notex_reference_editor_indent.inc"),
        &source[start..end + 3],
    )
    .expect("save original indentation fixture");
    let body = "\n#include \"notex_editor_indent_callback.inc\"\n\tnotex_editor_indent(&context,forwards,lineIndent,callback,insert);\n\tif(context.failure)std::rethrow_exception(context.failure);\n";
    fs::write(output.join("notex_editor_indent_body.inc"), body).expect("write indent ABI body");
    source.replace_range(open..end, body);
    source.insert_str(start, "#include \"notex_editor_indent_ffi.h\"\n");
}
