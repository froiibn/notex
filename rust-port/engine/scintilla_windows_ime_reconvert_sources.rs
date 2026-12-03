use std::{fs, path::Path};
pub fn postprocess(path: &Path, output: &Path) {
    let mut source = fs::read_to_string(path).expect("Windows source before reconvert");
    replace(&mut source, output);
    fs::write(path, source).expect("Windows reconvert source");
}
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, feed) in [
        ("LRESULT ScintillaWin::ImeOnReconvert(LPARAM lParam)", false),
        (
            "LRESULT ScintillaWin::ImeOnDocumentFeed(LPARAM lParam) const",
            true,
        ),
    ] {
        let start = source.find(signature).expect("IME reconvert/feed method");
        let end = start
            + source[start..]
                .find("\n}\n")
                .expect("IME reconvert/feed end")
            + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        let me = if feed {
            "*const_cast<ScintillaWin *>(this)"
        } else {
            "*this"
        };
        let body = format!(
            "{signature} {{\nstruct Context {{ScintillaWin &d;RECONVERTSTRING *record;int page;std::wstring feed;std::string selected;std::wstring selectedWide;std::string prefix;std::wstring prefixWide;std::optional<IMContext> imc;std::string targetPrefix,target;std::exception_ptr failure;}};\nContext context{{{me},static_cast<RECONVERTSTRING *>(PtrFromSPtr(lParam)),0,{{}},{{}},{{}},{{}},{{}},{{}},{{}},{{}},{{}}}};\n{CALLBACK}\nconst Sci::Position result=notex_windows_ime_reconvert(&context,native,{feed},context.record);\nif(context.failure)std::rethrow_exception(context.failure);\nreturn result;\n}}"
        );
        source.replace_range(start..end, &body);
        ported.push_str(&body);
        ported.push('\n');
    }
    let start = source
        .find("LRESULT ScintillaWin::ImeOnReconvert(")
        .expect("reconvert declarations");
    source.insert_str(start, DECLARATIONS);
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
    fs::write(
        output.join("notex_reference_windows_ime_reconvert.inc"),
        original,
    )
    .expect("reconvert reference");
    fs::write(
        output.join("notex_windows_ime_reconvert_adapter.inc"),
        ported,
    )
    .expect("reconvert adapter");
}
const DECLARATIONS: &str = r#"
static_assert(sizeof(wchar_t)==2&&sizeof(RECONVERTSTRING)==32&&offsetof(RECONVERTSTRING,dwSize)==0&&offsetof(RECONVERTSTRING,dwVersion)==4&&offsetof(RECONVERTSTRING,dwStrLen)==8&&offsetof(RECONVERTSTRING,dwStrOffset)==12&&offsetof(RECONVERTSTRING,dwCompStrLen)==16&&offsetof(RECONVERTSTRING,dwCompStrOffset)==20&&offsetof(RECONVERTSTRING,dwTargetStrLen)==24&&offsetof(RECONVERTSTRING,dwTargetStrOffset)==28);
using NotexWindowsReconvertCall=bool (*)(void *,int,Sci::Position,Sci::Position,Sci::Position *) noexcept;
extern "C" Sci::Position notex_windows_ime_reconvert(void *,NotexWindowsReconvertCall,bool,RECONVERTSTRING *) noexcept;
"#;
const CALLBACK: &str = r#"
const auto native=[](void *opaque,int op,Sci::Position a,Sci::Position b,Sci::Position *reply)noexcept{
 auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;
 try{auto &d=c.d;switch(op){
 case 0:*reply=d.sel.RangeMain().Start().Position();break;
 case 1:*reply=d.sel.RangeMain().End().Position();break;
 case 2:*reply=d.pdoc->SciLineFromPosition(a);break;
 case 3:*reply=d.pdoc->LineFromPosition(a);break;
 case 4:*reply=d.pdoc->LineStart(a);break;
 case 5:*reply=d.pdoc->LineEnd(a);break;
 case 6:c.page=d.CodePageOfDocument();break;
 case 7:c.feed=StringDecode(d.RangeText(a,b),c.page);break;
 case 8:*reply=c.feed.length();break;
 case 9:memcpy(reinterpret_cast<wchar_t *>(c.record+1),c.feed.data(),static_cast<size_t>(a));break;
 case 10:c.selected=d.RangeText(a,b);c.selectedWide=StringDecode(c.selected,c.page);*reply=c.selectedWide.length();break;
 case 11:c.prefix=d.RangeText(a,b);c.prefixWide=StringDecode(c.prefix,c.page);*reply=c.prefixWide.length();break;
 case 13:c.imc.emplace(d.MainHWND());*reply=static_cast<bool>(*c.imc);break;
 case 14:*reply=c.imc->SetCompositionString(SCS_QUERYRECONVERTSTRING,c.record,static_cast<DWORD>(a));break;
 case 15:c.targetPrefix=StringEncode(c.feed.substr(0,static_cast<size_t>(a)),c.page);*reply=c.targetPrefix.length();break;
 case 16:c.target=StringEncode(c.feed.substr(static_cast<size_t>(a),static_cast<size_t>(b)),c.page);*reply=c.target.length();break;
 case 17:*reply=c.prefix.length();break;
 case 18:*reply=d.sel.Count();break;
 case 19:*reply=d.sel.Range(static_cast<size_t>(a)).Start().Position();break;
 case 20:*reply=d.inOverstrike;break;
 case 21:d.sel.Range(static_cast<size_t>(a))=SelectionRange(b);break;
 case 22:*reply=d.pdoc->LineEndPosition(a);break;
 case 23:d.pdoc->DeleteChars(a,b);break;
 case 24:*reply=d.CurrentPosition();break;
 case 25:c.feed=StringDecode(d.RangeText(a,b),d.CodePageOfDocument());break;
 case 26:*reply=d.pdoc->TentativeActive();break;
 case 27:*reply=c.imc->GetCompositionStringLength(GCS_COMPSTR);break;
 case 28:*reply=static_cast<int>(c.imc->GetImeCaretPos());break;
 case 29:*reply=d.pdoc->GetRelativePositionUTF16(a,b);break;
 case 30:*reply=d.pdoc->CountUTF16(a,b);break;
 }return true;}catch(...){c.failure=std::current_exception();return false;}
};
"#;
