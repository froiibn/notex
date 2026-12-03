use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, output: &Path) {
    for file in ["editor_pointer_ffi.h", "editor_pointer_callback.inc"] {
        let path = manifest.join("engine").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, output.join(format!("notex_{file}"))).expect("copy pointer controller ABI");
    }
    for (method, name, kind, range, point, a, b, value, returns) in [
        (
            "void Editor::SetDragPosition(SelectionPosition newPos)",
            "drag_position",
            0,
            "{{newPos.Position(),newPos.VirtualSpace()},{}}",
            "{}",
            "0",
            "0",
            "{}",
            false,
        ),
        (
            "void Editor::DropAt(SelectionPosition position, std::string_view value, bool moving, bool rectangular)",
            "drop_at",
            1,
            "{{position.Position(),position.VirtualSpace()},{}}",
            "{}",
            "moving",
            "rectangular",
            "value",
            false,
        ),
        (
            "bool Editor::PositionInSelection(Sci::Position pos)",
            "position_in_selection",
            2,
            "{}",
            "{}",
            "pos",
            "0",
            "{}",
            true,
        ),
        (
            "bool Editor::PointInSelection(Point pt)",
            "point_in_selection",
            3,
            "{}",
            "{pt.x,pt.y}",
            "0",
            "0",
            "{}",
            true,
        ),
        (
            "ptrdiff_t Editor::SelectionFromPoint(Point pt)",
            "selection_from_point",
            4,
            "{}",
            "{pt.x,pt.y}",
            "0",
            "0",
            "{}",
            true,
        ),
        (
            "void Editor::DwellEnd(bool mouseMoved)",
            "dwell_end",
            5,
            "{}",
            "{}",
            "mouseMoved",
            "0",
            "{}",
            false,
        ),
        (
            "void Editor::MouseLeave()",
            "mouse_leave",
            6,
            "{}",
            "{}",
            "0",
            "0",
            "{}",
            false,
        ),
        (
            "void Editor::ChangeMouseCapture(bool on)",
            "mouse_capture",
            7,
            "{}",
            "{}",
            "on",
            "0",
            "{}",
            false,
        ),
    ] {
        let start = source
            .find(method)
            .expect("original pointer controller method");
        let open = start + source[start..].find(" {\n").unwrap() + 2;
        let end = open + source[open..].find("\n}\n").unwrap();
        fs::write(
            output.join(format!("notex_reference_editor_{name}.inc")),
            &source[start..end + 3],
        )
        .expect("save original pointer controller fixture");
        let returned = if kind == 4 {
            "return result;"
        } else if returns {
            "return result!=0;"
        } else {
            "static_cast<void>(result);"
        };
        let body = format!(
            "\n\tconst std::string_view notexDropValue={value};\n#include \"notex_editor_pointer_callback.inc\"\n\tconst NotexNavigationRange range{range};\n\tconst NotexEditorPointerPoint point{point};\n\tconst auto result=notex_editor_pointer_policy(&context,{kind},{a},{b},&range,&point,callback);\n\tif(context.failure)std::rethrow_exception(context.failure);\n\t{returned}\n"
        );
        fs::write(output.join(format!("notex_editor_{name}_body.inc")), &body)
            .expect("write pointer controller ABI body");
        source.replace_range(open..end, &body);
    }
    let start = source
        .find("bool Editor::DragThreshold(Point ptStart, Point ptNow)")
        .expect("original drag threshold");
    let open = start + source[start..].find(" {\n").unwrap() + 2;
    let end = open + source[open..].find("\n}\n").unwrap();
    fs::write(
        output.join("notex_reference_editor_drag_threshold.inc"),
        &source[start..end + 3],
    )
    .expect("save original drag threshold");
    let body = "\n\treturn notex_editor_drag_threshold(ptStart.x,ptStart.y,ptNow.x,ptNow.y);\n";
    fs::write(output.join("notex_editor_drag_threshold_body.inc"), body)
        .expect("write drag threshold ABI");
    source.replace_range(open..end, body);
    let at = source.find("void Editor::SetDragPosition(").unwrap();
    source.insert_str(at, "#include \"notex_editor_pointer_ffi.h\"\n");
}
