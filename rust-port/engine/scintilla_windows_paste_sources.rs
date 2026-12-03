use std::{fs, path::Path};
pub fn postprocess(path: &Path, output: &Path) {
    let mut source = fs::read_to_string(path).expect("Windows source before paste");
    replace(&mut source, output);
    fs::write(path, source).expect("Windows paste source");
}
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, body) in [
        ("void ScintillaWin::Copy()", COPY),
        ("bool ScintillaWin::CanPaste()", CAN_PASTE),
        ("void ScintillaWin::Paste()", PASTE),
    ] {
        let start = source.find(signature).expect("Windows paste method");
        let end = start + source[start..].find("\n}\n").expect("Windows paste end") + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        source.replace_range(start..end, body);
        ported.push_str(body);
        ported.push('\n');
    }
    let start = source
        .find("void ScintillaWin::Copy()")
        .expect("Windows paste declarations");
    source.insert_str(start, DECLARATIONS);
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
    fs::write(output.join("notex_reference_windows_paste.inc"), original).expect("paste reference");
    fs::write(output.join("notex_windows_paste_adapter.inc"), ported).expect("paste adapter");
}
const DECLARATIONS: &str = r#"
using NotexWindowsPasteCall=bool (*)(void *,int,Sci::Position,Sci::Position *) noexcept;
extern "C" void notex_windows_paste(void *,NotexWindowsPasteCall) noexcept;
extern "C" void notex_windows_copy(void *,NotexWindowsPasteCall) noexcept;
extern "C" bool notex_windows_can_paste(void *,NotexWindowsPasteCall) noexcept;
"#;
const COPY: &str = r#"
void ScintillaWin::Copy() {
 struct Context {ScintillaWin &d;std::optional<SelectionText> text;std::exception_ptr failure;};Context context{*this,{},{}};
 const auto native=[](void *opaque,int op,Sci::Position,Sci::Position *reply)noexcept{auto &c=*static_cast<Context *>(opaque);try{switch(op){case 20:*reply=c.d.sel.Empty();break;case 21:c.text.emplace();break;case 22:c.d.CopySelectionRange(&*c.text);break;case 23:c.d.CopyToClipboard(*c.text);break;}return true;}catch(...){c.failure=std::current_exception();return false;}};
 notex_windows_copy(&context,native);if(context.failure)std::rethrow_exception(context.failure);
}
"#;
const CAN_PASTE: &str = r#"
bool ScintillaWin::CanPaste() {
 struct Context {ScintillaWin &d;std::exception_ptr failure;};Context context{*this,{}};
 const auto native=[](void *opaque,int op,Sci::Position,Sci::Position *reply)noexcept{auto &c=*static_cast<Context *>(opaque);try{if(op==30)*reply=c.d.Editor::CanPaste();else *reply=::IsClipboardFormatAvailable(CF_UNICODETEXT)!=FALSE;return true;}catch(...){c.failure=std::current_exception();return false;}};
 const bool result=notex_windows_can_paste(&context,native);if(context.failure)std::rethrow_exception(context.failure);return result;
}
"#;
const PASTE: &str = r#"
void ScintillaWin::Paste() {
 static_assert(static_cast<int>(PasteShape::stream)==0&&static_cast<int>(PasteShape::rectangular)==1&&static_cast<int>(PasteShape::line)==2);
 struct Context {ScintillaWin &d;std::string text;std::optional<Clipboard> clipboard;std::optional<GlobalMemory> borland,unicode;std::optional<UndoGroup> undo;std::exception_ptr failure;};Context context{*this,{},{},{},{},{},{}};
 const auto native=[](void *opaque,int op,Sci::Position a,Sci::Position *reply)noexcept{
  auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;
  try{auto &d=c.d;switch(op){
  case 0:c.clipboard.emplace(d.MainHWND());*reply=static_cast<bool>(*c.clipboard);break;
  case 1:*reply=d.SelectionEmpty();break;
  case 2:*reply=::IsClipboardFormatAvailable(d.cfLineSelect);break;
  case 3:*reply=::IsClipboardFormatAvailable(d.cfVSLineTag);break;
  case 4:*reply=::IsClipboardFormatAvailable(d.cfColumnSelect)!=0;break;
  case 5:c.borland.emplace(::GetClipboardData(d.cfBorlandIDEBlockType));break;
  case 6:*reply=static_cast<bool>(*c.borland);break;
  case 7:*reply=c.borland->Size();break;
  case 8:*reply=static_cast<BYTE *>(c.borland->ptr)[0];break;
  case 9:c.borland->Unlock();break;
  case 10:c.borland.reset();break;
  case 11:c.unicode.emplace(::GetClipboardData(CF_UNICODETEXT));break;
  case 12:*reply=c.unicode->ptr!=nullptr;break;
  case 13:c.text=d.EncodeWString(static_cast<const wchar_t *>(c.unicode->ptr));break;
  case 14:c.unicode->Unlock();break;
  case 15:c.unicode.reset();break;
  case 16:c.clipboard.reset();break;
  case 17:c.undo.emplace(d.pdoc);break;
  case 18:*reply=d.multiPasteMode==MultiPaste::Each;break;
  case 19:d.ClearSelection(a!=0);break;
  case 20:d.InsertPasteShape(c.text,static_cast<PasteShape>(a));break;
  case 21:c.undo.reset();break;
  case 22:d.Redraw();break;
  }return true;}catch(...){c.failure=std::current_exception();return false;}
 };
 notex_windows_paste(&context,native);if(context.failure)std::rethrow_exception(context.failure);
}
"#;
