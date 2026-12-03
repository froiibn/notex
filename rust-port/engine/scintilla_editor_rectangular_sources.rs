use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, output: &Path) {
    for file in [
        "editor_rectangular_ffi.h",
        "editor_rectangular_callback.inc",
    ] {
        let path = manifest.join("engine").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, output.join(format!("notex_{file}")))
            .expect("copy rectangular selection ABI");
    }
    for (method, name, kind) in [
        ("void Editor::SetRectangularRange()", "rectangular_range", 0),
        ("void Editor::ThinRectangularRange()", "thin_rectangular", 1),
    ] {
        let start = source
            .find(method)
            .expect("original rectangular selection method");
        let open = start + source[start..].find(" {\n").unwrap() + 2;
        let end = open + source[open..].find("\n}\n").unwrap();
        fs::write(
            output.join(format!("notex_reference_editor_{name}.inc")),
            &source[start..end + 3],
        )
        .expect("save original rectangular selection fixture");
        let body = format!(
            "\n#include \"notex_editor_rectangular_callback.inc\"\n\tnotex_editor_rectangular(&context,{kind},callback);\n\tif(context.failure)std::rethrow_exception(context.failure);\n"
        );
        fs::write(output.join(format!("notex_editor_{name}_body.inc")), &body)
            .expect("write rectangular selection ABI body");
        source.replace_range(open..end, &body);
    }
    let at = source.find("void Editor::SetRectangularRange(").unwrap();
    source.insert_str(at, "#include \"notex_editor_rectangular_ffi.h\"\n");
}
