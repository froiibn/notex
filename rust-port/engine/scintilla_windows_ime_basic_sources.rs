use std::{fs, path::Path};
pub fn postprocess(path: &Path, output: &Path) {
    let mut source = fs::read_to_string(path).expect("Windows source before basic IME");
    replace(&mut source, output);
    fs::write(path, source).expect("Windows basic IME source");
}
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, kind) in [
        (
            "void ScintillaWin::AddWString(std::wstring_view wsv, CharacterSource charSource)",
            -1,
        ),
        (
            "sptr_t ScintillaWin::HandleCompositionWindowed(uptr_t wParam, sptr_t lParam)",
            0,
        ),
        ("void ScintillaWin::ImeStartComposition()", 1),
        ("void ScintillaWin::ImeEndComposition()", 2),
        ("void ScintillaWin::SelectionToHangul()", 3),
        ("void ScintillaWin::EscapeHanja()", 4),
        ("void ScintillaWin::ToggleHanja()", 5),
    ] {
        let start = source.find(signature).expect("Windows basic IME method");
        let end = start
            + source[start..]
                .find("\n}\n")
                .expect("Windows basic IME end")
            + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        let view = if kind == -1 { "wsv" } else { "{}" };
        let char_source = if kind == -1 {
            "charSource"
        } else {
            "CharacterSource::DirectInput"
        };
        let wparam = if kind == 0 { "wParam" } else { "0" };
        let lparam = if kind == 0 { "lParam" } else { "0" };
        let invoke = if kind == -1 {
            "notex_windows_add_wide(&context,native,reinterpret_cast<const unsigned short *>(wsv.data()),wsv.size());".to_owned()
        } else {
            format!(
                "const Sci::Position result=notex_windows_ime_basic(&context,native,{kind},{lparam});"
            )
        };
        let ret = if kind == 0 { "return result;" } else { "" };
        let body = format!(
            "{signature} {{\nstruct Context {{ScintillaWin &d;std::optional<IMContext> early;std::string bytes;std::wstring wide;std::string converted;std::optional<IMContext> late;std::optional<UndoGroup> undo;std::wstring_view view;CharacterSource source;int page;uptr_t wParam;sptr_t lParam;std::exception_ptr failure;}};\nContext context{{*this,{{}},{{}},{{}},{{}},{{}},{{}},{view},{char_source},0,{wparam},{lparam},{{}}}};\n{CALLBACK}\n{invoke}\nif(context.failure)std::rethrow_exception(context.failure);\n{ret}\n}}"
        );
        source.replace_range(start..end, &body);
        ported.push_str(&body);
        ported.push('\n');
    }
    let start = source
        .find("sptr_t ScintillaWin::HandleCompositionWindowed(")
        .expect("basic IME declarations");
    source.insert_str(start, DECLARATIONS);
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
    fs::write(
        output.join("notex_reference_windows_ime_basic.inc"),
        original,
    )
    .expect("basic IME reference");
    fs::write(output.join("notex_windows_ime_basic_adapter.inc"), ported)
        .expect("basic IME adapter");
}
const DECLARATIONS: &str = r#"
static_assert(sizeof(wchar_t)==2&&GCS_RESULTSTR==0x800&&UTF8MaxBytes==4&&static_cast<int>(CharacterSource::ImeResult)==2);
using NotexWindowsImeBasicCall=bool (*)(void *,int,Sci::Position,Sci::Position,Sci::Position *) noexcept;
extern "C" void notex_windows_add_wide(void *,NotexWindowsImeBasicCall,const unsigned short *,size_t) noexcept;
extern "C" Sci::Position notex_windows_ime_basic(void *,NotexWindowsImeBasicCall,int,Sci::Position) noexcept;
"#;
const CALLBACK: &str = r#"
const auto native=[](void *opaque,int op,Sci::Position a,Sci::Position b,Sci::Position *reply)noexcept{
 auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;
 try{auto &d=c.d;switch(op){
 case 0:c.page=d.CodePageOfDocument();break;
 case 1:c.converted=StringEncode(c.view.substr(static_cast<size_t>(a),static_cast<size_t>(b)),c.page);break;
 case 2:d.InsertCharacter(c.converted,c.source);break;
 case 3:c.early.emplace(d.MainHWND());*reply=static_cast<bool>(*c.early);break;
 case 4:c.wide=c.early->GetCompositionString(GCS_RESULTSTR);break;
 case 5:d.AddWString(c.wide,static_cast<CharacterSource>(a));break;
 case 6:std::wstring().swap(c.wide);break;
 case 7:c.early->SetCompositionWindow(d.PointMainCaret());break;
 case 8:*reply=::DefWindowProc(d.MainHWND(),WM_IME_COMPOSITION,c.wParam,c.lParam);break;
 case 9:*reply=d.caret.active;break;
 case 10:*reply=d.stylesValid;break;
 case 11:c.early->SetCompositionFont(d.vs,d.pdoc->StyleIndexAt(d.sel.MainCaret()),d.dpi);break;
 case 12:d.DropCaret();break;
 case 13:d.view.imeCaretBlockOverride=a!=0;break;
 case 14:d.pdoc->TentativeUndo();break;
 case 15:d.ShowCaretAtCurrentPosition();break;
 case 16:*reply=d.sel.RangeMain().Start().Position();break;
 case 17:*reply=d.sel.RangeMain().Length();break;
 case 18:*reply=d.pdoc->CountUTF16(a,b);break;
 case 19:c.bytes=d.RangeText(a,b);break;
 case 20:c.wide=StringDecode(c.bytes,d.CodePageOfDocument());break;
 case 21:*reply=HanjaDict::GetHangulOfHanja(c.wide);break;
 case 22:c.converted=StringEncode(c.wide,d.CodePageOfDocument());break;
 case 23:c.undo.emplace(d.pdoc);break;
 case 24:d.ClearSelection();break;
 case 25:d.InsertPaste(c.converted);break;
 case 26:*reply=d.CurrentPosition();break;
 case 27:*reply=d.pdoc->LenChar(a);break;
 case 28:c.bytes=d.RangeText(a,b);break;
 case 29:c.wide.resize(static_cast<size_t>(a));break;
 case 30:c.late.emplace(d.MainHWND());*reply=static_cast<bool>(*c.late);break;
 case 31:d.SetCandidateWindowPos(*c.late);break;
 case 32:*reply=c.late->Escape(::GetKeyboardLayout(0),IME_ESC_HANJA_MODE,c.wide.data());break;
 case 33:d.SetSelection(a,b);break;
 case 34:*reply=d.sel.Count();break;
 case 35:*reply=d.sel.Empty();break;
 case 36:d.EscapeHanja();break;
 case 37:d.SelectionToHangul();break;
 }return true;}catch(...){c.failure=std::current_exception();return false;}
};
"#;
