use std::{fs, path::Path};
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, body) in [
        (
            "sptr_t Editor::StringResult(sptr_t lParam, const char *val) noexcept",
            "return notex_editor_string_result(lParam,val);",
        ),
        (
            "sptr_t Editor::BytesResult(sptr_t lParam, const unsigned char *val, size_t len) noexcept",
            "return notex_editor_bytes_result(lParam,val,len);",
        ),
        (
            "sptr_t Editor::BytesResult(Scintilla::sptr_t lParam, std::string_view sv) noexcept",
            "return notex_editor_bytes_result(lParam,reinterpret_cast<const unsigned char *>(sv.data()),sv.length());",
        ),
        (
            "bool Editor::ValidMargin(uptr_t wParam) const noexcept",
            "return notex_editor_valid_margin(wParam,vs.ms.size());",
        ),
        (
            "void Editor::DisplayCursor(Window::Cursor c)",
            "wMain.SetCursor(static_cast<Window::Cursor>(notex_editor_display_cursor(static_cast<int>(cursorMode),static_cast<int>(c))));",
        ),
    ] {
        let first = source.find(signature).unwrap();
        let last = first + source[first..].find("\n}\n").unwrap() + 2;
        original.push_str(&source[first..last]);
        original.push('\n');
        let replacement = format!("{signature}{{{body}}}");
        source.replace_range(first..last, &replacement);
        ported.push_str(&replacement);
        ported.push('\n');
    }
    for (signature, unicode) in [
        ("bool Editor::IsUnicodeMode() const noexcept", true),
        ("int Editor::CodePage() const noexcept", false),
    ] {
        let first = source.find(signature).unwrap();
        let last = first + source[first..].find("\n}\n").unwrap() + 2;
        original.push_str(&source[first..last]);
        original.push('\n');
        let cast = if unicode { "!=0" } else { "" };
        let replacement = format!(
            "{signature}{{const auto read=+[](const void *owner,int op)noexcept{{const auto &d=*static_cast<const Editor *>(owner);switch(op){{case 0:return int(d.pdoc!=nullptr);case 1:return d.pdoc->dbcsCodePage;}}return 0;}};return notex_editor_optional_page(this,read,{unicode}){cast};}}"
        );
        source.replace_range(first..last, &replacement);
        ported.push_str(&replacement);
        ported.push('\n');
    }
    let first = source.find("void Editor::DisplayCursor(").unwrap();
    source.insert_str(first, DECLARATIONS);
    fs::write(output.join("notex_reference_editor_results.inc"), original).unwrap();
    fs::write(output.join("notex_editor_results_adapter.inc"), ported).unwrap();
}
const DECLARATIONS: &str = r#"
extern "C" ptrdiff_t notex_editor_string_result(ptrdiff_t,const char *)noexcept;
extern "C" ptrdiff_t notex_editor_bytes_result(ptrdiff_t,const unsigned char *,size_t)noexcept;
extern "C" int notex_editor_optional_page(const void *,int (*)(const void *,int)noexcept,bool)noexcept;
extern "C" bool notex_editor_valid_margin(uintptr_t,size_t)noexcept;
extern "C" int notex_editor_display_cursor(int,int)noexcept;
static_assert(CpUtf8==65001&&static_cast<int>(CursorShape::Normal)==-1);
"#;
