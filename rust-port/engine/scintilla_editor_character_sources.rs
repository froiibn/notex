use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, output: &Path) {
    for file in ["editor_character_ffi.h", "editor_character_callback.inc"] {
        let path = manifest.join("engine").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, output.join(format!("notex_{file}"))).expect("copy editor character ABI");
    }
    let start = source
        .find("void Editor::InsertCharacter(std::string_view sv, CharacterSource charSource)")
        .expect("original character insertion method");
    let open = start + source[start..].find(" {\n").unwrap() + 2;
    let end = open + source[open..].find("\n}\n").unwrap();
    fs::write(
        output.join("notex_reference_editor_insert_character.inc"),
        &source[start..end + 3],
    )
    .expect("save original character insertion fixture");
    let body = "\n#include \"notex_editor_character_callback.inc\"\n\tnotex_editor_insert_character(&context,reinterpret_cast<const unsigned char *>(sv.data()),sv.size(),static_cast<int>(charSource),callback,macro);\n\tif(context.failure)std::rethrow_exception(context.failure);\n";
    fs::write(output.join("notex_editor_insert_character_body.inc"), body)
        .expect("write character insertion ABI body");
    source.replace_range(open..end, body);
    source.insert_str(start, "#include \"notex_editor_character_ffi.h\"\n");
}
