use std::{fs, path::Path};
pub fn postprocess(path: &Path, output: &Path) {
    let mut source = fs::read_to_string(path).expect("Windows source before clipboard");
    replace(&mut source, output);
    fs::write(path, source).expect("Windows clipboard source");
}
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, global) in [
        (
            "void ScintillaWin::CopyToGlobal(GlobalMemory &gmUnicode, const SelectionText &selectedText)",
            true,
        ),
        (
            "void ScintillaWin::CopyToClipboard(const SelectionText &selectedText)",
            false,
        ),
    ] {
        let start = source.find(signature).expect("Windows clipboard method");
        let end = start
            + source[start..]
                .find("\n}\n")
                .expect("Windows clipboard method end")
            + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        let pointer = if global { "&gmUnicode" } else { "nullptr" };
        let invoke = if global {
            "notex_windows_copy_global(&context,native);"
        } else {
            "notex_windows_copy_clipboard(&context,native);"
        };
        let body = format!(
            "{signature} {{\nstruct Context {{ScintillaWin &d;const SelectionText &selected;GlobalMemory *destination;std::string_view view;UINT page;std::optional<Clipboard> clipboard;GlobalMemory unicode;std::optional<GlobalMemory> borland;std::exception_ptr failure;}};\nContext context{{*this,selectedText,{pointer},{{}},0,{{}},{{}},{{}},{{}}}};\n{CALLBACK}\n{invoke}\nif(context.failure)std::rethrow_exception(context.failure);\n}}"
        );
        source.replace_range(start..end, &body);
        ported.push_str(&body);
        ported.push('\n');
    }
    let start = source
        .find("void ScintillaWin::CopyToGlobal(")
        .expect("Windows clipboard declarations");
    source.insert_str(start, DECLARATIONS);
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
    fs::write(
        output.join("notex_reference_windows_clipboard.inc"),
        original,
    )
    .expect("clipboard reference");
    fs::write(output.join("notex_windows_clipboard_adapter.inc"), ported)
        .expect("clipboard adapter");
}
const DECLARATIONS: &str = r#"
static_assert(CF_UNICODETEXT==13&&sizeof(wchar_t)==2);
using NotexWindowsClipboardCall=bool (*)(void *,int,size_t,size_t *) noexcept;
extern "C" void notex_windows_copy_global(void *,NotexWindowsClipboardCall) noexcept;
extern "C" void notex_windows_copy_clipboard(void *,NotexWindowsClipboardCall) noexcept;
"#;
const CALLBACK: &str = r#"
const auto native=[](void *opaque,int op,size_t a,size_t *reply)noexcept{
 auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;
 try{auto &d=c.d;switch(op){
 case 0:c.view=c.selected.AsViewWithTerminator();break;
 case 1:*reply=d.IsUnicodeMode();break;
 case 2:*reply=UTF16Length(c.view);break;
 case 3:c.destination->Allocate(a);break;
 case 4:*reply=static_cast<bool>(c.destination?*c.destination:c.unicode);break;
 case 5:UTF16FromUTF8(c.view,static_cast<wchar_t *>(c.destination->ptr),a);break;
 case 6:c.page=CodePageFromCharSet(c.selected.characterSet,c.selected.codePage);break;
 case 7:*reply=WideCharLenFromMultiByte(c.page,c.view);break;
 case 8:WideCharFromMultiByte(c.page,c.view,static_cast<wchar_t *>(c.destination->ptr),a);break;
 case 10:c.clipboard.emplace(d.MainHWND());*reply=static_cast<bool>(*c.clipboard);break;
 case 11: ::EmptyClipboard();break;
 case 12:d.CopyToGlobal(c.unicode,c.selected);break;
 case 13:c.unicode.SetClip(static_cast<UINT>(a));break;
 case 14:*reply=c.selected.rectangular;break;
 case 15: ::SetClipboardData(d.cfColumnSelect,{});break;
 case 16:c.borland.emplace();c.borland->Allocate(a);break;
 case 17:*reply=static_cast<bool>(*c.borland);break;
 case 18:static_cast<BYTE *>(c.borland->ptr)[0]=static_cast<BYTE>(a);break;
 case 19:c.borland->SetClip(d.cfBorlandIDEBlockType);break;
 case 20:*reply=c.selected.lineCopy;break;
 case 21: ::SetClipboardData(d.cfLineSelect,{});break;
 case 22: ::SetClipboardData(d.cfVSLineTag,{});break;
 case 23:c.borland.reset();break;
 }return true;}catch(...){c.failure=std::current_exception();return false;}
};
"#;
