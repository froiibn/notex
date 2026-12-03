use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, out: &Path) {
    for file in [
        "editor_notifications_ffi.h",
        "editor_notifications_callback.inc",
    ] {
        let path = manifest.join("engine").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, out.join(format!("notex_{file}"))).unwrap();
    }
    let path = manifest
        .parent()
        .unwrap()
        .join("scintilla/include/ScintillaTypes.h");
    println!("cargo:rerun-if-changed={}", path.display());
    let types = fs::read_to_string(path).unwrap();
    let start = types.find("enum class Notification {").unwrap();
    let end = start + types[start..].find("};").unwrap();
    let mut constants = String::new();
    for line in types[start..end].lines() {
        if let Some((name, value)) = line.trim().split_once(" = ") {
            constants += &format!(
                "pub const {}:i32={};\n",
                name.trim(),
                value.trim().trim_end_matches(',')
            );
        }
    }
    fs::write(out.join("notex_editor_notification_codes.rs"), constants).unwrap();
    let signature =
        "void Editor::NotifyMacroRecord(Message iMessage, uptr_t wParam, sptr_t lParam)";
    let start = source.find(signature).unwrap();
    let first = start + source[start..].find("switch (iMessage) {").unwrap();
    let end = first + source[first..].find("\n\t\tbreak;").unwrap();
    let mut cases = Vec::new();
    for line in source[first..end].lines() {
        if let Some(name) = line.trim().strip_prefix("case Message::") {
            cases.push(format!("message::{}", name.trim_end_matches(':')));
        }
    }
    fs::write(
        out.join("notex_editor_macro_messages.rs"),
        format!("matches!(message,{})", cases.join("|")),
    )
    .unwrap();
    for (name, signature, kind, a, b, x, y, w, l, returned, ignore) in [
        (
            "focus",
            "void Editor::NotifyFocus(bool focus)",
            0,
            "focus",
            "0",
            "0.0",
            "0.0",
            "0",
            "0",
            false,
            false,
        ),
        (
            "style",
            "void Editor::NotifyStyleToNeeded(Sci::Position endStyleNeeded)",
            1,
            "endStyleNeeded",
            "0",
            "0.0",
            "0.0",
            "0",
            "0",
            false,
            false,
        ),
        (
            "group",
            "void Editor::NotifyGroupCompleted(Document *, void *) noexcept",
            2,
            "0",
            "0",
            "0.0",
            "0.0",
            "0",
            "0",
            false,
            true,
        ),
        (
            "char",
            "void Editor::NotifyChar(int ch, CharacterSource charSource)",
            3,
            "ch",
            "static_cast<int>(charSource)",
            "0.0",
            "0.0",
            "0",
            "0",
            false,
            false,
        ),
        (
            "save",
            "void Editor::NotifySavePoint(bool isSavePoint)",
            4,
            "isSavePoint",
            "0",
            "0.0",
            "0.0",
            "0",
            "0",
            false,
            false,
        ),
        (
            "modify_attempt",
            "void Editor::NotifyModifyAttempt()",
            5,
            "0",
            "0",
            "0.0",
            "0.0",
            "0",
            "0",
            false,
            false,
        ),
        (
            "double",
            "void Editor::NotifyDoubleClick(Point pt, KeyMod modifiers)",
            6,
            "0",
            "static_cast<int>(modifiers)",
            "pt.x",
            "pt.y",
            "0",
            "0",
            false,
            false,
        ),
        (
            "hot_double",
            "void Editor::NotifyHotSpotDoubleClicked(Sci::Position position, KeyMod modifiers)",
            7,
            "position",
            "static_cast<int>(modifiers)",
            "0.0",
            "0.0",
            "0",
            "0",
            false,
            false,
        ),
        (
            "hot_click",
            "void Editor::NotifyHotSpotClicked(Sci::Position position, KeyMod modifiers)",
            8,
            "position",
            "static_cast<int>(modifiers)",
            "0.0",
            "0.0",
            "0",
            "0",
            false,
            false,
        ),
        (
            "hot_release",
            "void Editor::NotifyHotSpotReleaseClick(Sci::Position position, KeyMod modifiers)",
            9,
            "position",
            "static_cast<int>(modifiers)",
            "0.0",
            "0.0",
            "0",
            "0",
            false,
            false,
        ),
        (
            "update",
            "bool Editor::NotifyUpdateUI()",
            10,
            "0",
            "0",
            "0.0",
            "0.0",
            "0",
            "0",
            true,
            false,
        ),
        (
            "painted",
            "void Editor::NotifyPainted()",
            11,
            "0",
            "0",
            "0.0",
            "0.0",
            "0",
            "0",
            false,
            false,
        ),
        (
            "indicator",
            "void Editor::NotifyIndicatorClick(bool click, Sci::Position position, KeyMod modifiers)",
            12,
            "click",
            "position",
            "0.0",
            "0.0",
            "0",
            "static_cast<int>(modifiers)",
            false,
            false,
        ),
        (
            "margin",
            "bool Editor::NotifyMarginClick(Point pt, KeyMod modifiers)",
            13,
            "0",
            "static_cast<int>(modifiers)",
            "pt.x",
            "pt.y",
            "0",
            "0",
            true,
            false,
        ),
        (
            "right_margin",
            "bool Editor::NotifyMarginRightClick(Point pt, KeyMod modifiers)",
            14,
            "0",
            "static_cast<int>(modifiers)",
            "pt.x",
            "pt.y",
            "0",
            "0",
            true,
            false,
        ),
        (
            "need_shown",
            "void Editor::NotifyNeedShown(Sci::Position pos, Sci::Position len)",
            15,
            "pos",
            "len",
            "0.0",
            "0.0",
            "0",
            "0",
            false,
            false,
        ),
        (
            "dwelling",
            "void Editor::NotifyDwelling(Point pt, bool state)",
            16,
            "state",
            "0",
            "pt.x",
            "pt.y",
            "0",
            "0",
            false,
            false,
        ),
        (
            "zoom",
            "void Editor::NotifyZoom()",
            17,
            "0",
            "0",
            "0.0",
            "0.0",
            "0",
            "0",
            false,
            false,
        ),
        (
            "macro",
            "void Editor::NotifyMacroRecord(Message iMessage, uptr_t wParam, sptr_t lParam)",
            18,
            "static_cast<int>(iMessage)",
            "0",
            "0.0",
            "0.0",
            "wParam",
            "lParam",
            false,
            false,
        ),
    ] {
        let start = source.find(signature).unwrap();
        let open = start + source[start..].find(" {\n").unwrap() + 2;
        let end = open + source[open..].find("\n}\n").unwrap();
        fs::write(
            out.join(format!("notex_reference_editor_notifications_{name}.inc")),
            &source[start..end + 3],
        )
        .unwrap();
        let failure = if ignore {
            "// Original destructor callback intentionally ignores all exceptions."
        } else {
            "if(context.failure)std::rethrow_exception(context.failure);"
        };
        let body = format!(
            "\n#include \"notex_editor_notifications_callback.inc\"\n [[maybe_unused]] const bool result=notex_editor_notify(&context,{kind},{a},{b},{x},{y},{w},{l},callback);\n {failure}\n {}\n",
            if returned { "return result;" } else { "" }
        );
        fs::write(
            out.join(format!("notex_editor_notifications_{name}_body.inc")),
            &body,
        )
        .unwrap();
        source.replace_range(open..end, &body);
        source.insert_str(start, "#include \"notex_editor_notifications_ffi.h\"\n");
    }
    let signature = "void Editor::ContainerNeedsUpdate(Update flags) noexcept";
    let start = source.find(signature).unwrap();
    let open = start + source[start..].find(" {\n").unwrap() + 2;
    let end = open + source[open..].find("\n}\n").unwrap();
    fs::write(
        out.join("notex_reference_editor_notifications_container.inc"),
        &source[start..end + 3],
    )
    .unwrap();
    let body = "\n needUpdateUI=static_cast<Update>(notex_editor_update_flags(static_cast<int>(needUpdateUI),static_cast<int>(flags)));\n";
    fs::write(
        out.join("notex_editor_notifications_container_body.inc"),
        body,
    )
    .unwrap();
    source.replace_range(open..end, body);
    source.insert_str(start, "#include \"notex_editor_notifications_ffi.h\"\n");
}
