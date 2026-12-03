use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, output: &Path) {
    for file in ["editor_navigation_ffi.h", "editor_navigation_callback.inc"] {
        let path = manifest.join("engine").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, output.join(format!("notex_{file}"))).expect("copy editor navigation ABI");
    }
    for (method, name, kind) in [
        ("constexpr Message WithExtends(", "with_extends", 0),
        ("constexpr int NaturalDirection(", "natural_direction", 1),
        ("constexpr bool IsRectExtend(", "rect_extend", 2),
    ] {
        let start = source
            .find(method)
            .expect("original navigation message policy");
        let open = start + source[start..].find(" {\n").unwrap() + 2;
        let end = open + source[open..].find("\n}\n").unwrap();
        fs::write(
            output.join(format!("notex_reference_editor_{name}.inc")),
            &source[start..end + 3],
        )
        .expect("save original navigation message fixture");
        let signature = source[start..open].trim_start_matches("constexpr ");
        let result = match kind {
            0 => {
                "static_cast<Message>(notex_editor_move_message(0,static_cast<int>(iMessage),false))"
            }
            1 => "notex_editor_move_message(1,static_cast<int>(iMessage),false)",
            _ => "notex_editor_move_message(2,static_cast<int>(iMessage),isRectMoveExtends)!=0",
        };
        let function = format!("{signature}\n\treturn {result};\n}}\n");
        fs::write(output.join(format!("notex_editor_{name}.inc")), &function)
            .expect("write navigation message ABI");
        source.replace_range(start..end + 3, &function);
    }
    for (method, name, kind) in [
        (
            "SelectionPosition Editor::PositionMove(",
            "position_move",
            0,
        ),
        ("SelectionRange Editor::SelectionMove(", "selection_move", 1),
    ] {
        let start = source
            .find(method)
            .expect("original editor navigation method");
        let open = start + source[start..].find(" {\n").unwrap() + 2;
        let end = open + source[open..].find("\n}\n").unwrap();
        fs::write(
            output.join(format!("notex_reference_editor_{name}.inc")),
            &source[start..end + 3],
        )
        .expect("save original navigation method fixture");
        let input = if kind == 0 {
            "{{spCaret.Position(),spCaret.VirtualSpace()},{}}"
        } else {
            "{}"
        };
        let index = if kind == 0 {
            "0"
        } else {
            "static_cast<ptrdiff_t>(r)"
        };
        let result = if kind == 0 {
            "SelectionPosition(range.caret.position,range.caret.virtualSpace)"
        } else {
            "SelectionRange(SelectionPosition(range.caret.position,range.caret.virtualSpace),SelectionPosition(range.anchor.position,range.anchor.virtualSpace))"
        };
        let body = format!(
            "\n#include \"notex_editor_navigation_callback.inc\"\n\tNotexNavigationRange range{input};\n\tnotex_editor_navigation(&context,{kind},static_cast<int>(iMessage),{index},&range,callback);\n\tif(context.failure)std::rethrow_exception(context.failure);\n\treturn {result};\n"
        );
        fs::write(output.join(format!("notex_editor_{name}_body.inc")), &body)
            .expect("write navigation ABI method");
        source.replace_range(open..end, &body);
    }
    let at = source.find("Message WithExtends(").unwrap();
    source.insert_str(at, "#include \"notex_editor_navigation_ffi.h\"\n");
}
