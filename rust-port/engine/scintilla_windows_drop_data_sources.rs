use std::{fs, path::Path};
pub fn postprocess(path: &Path, output: &Path) {
    let mut source = fs::read_to_string(path).expect("Windows source before drop data");
    replace(&mut source, output);
    fs::write(path, source).expect("Windows drop data source");
}
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, kind) in [
        (
            "STDMETHODIMP ScintillaWin::Drop(LPDATAOBJECT pIDataSource, DWORD grfKeyState,\n                                POINTL pt, PDWORD pdwEffect)",
            0,
        ),
        (
            "STDMETHODIMP ScintillaWin::GetData(FORMATETC *pFEIn, STGMEDIUM *pSTM)",
            1,
        ),
        ("bool OpenClipboardRetry(HWND hwnd) noexcept", 2),
    ] {
        let start = source.find(signature).expect("Windows drop/data method");
        let end = start
            + source[start..]
                .find("\n}\n")
                .expect("Windows drop/data end")
            + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        let body = if kind == 2 {
            r#"bool OpenClipboardRetry(HWND hwnd) noexcept {const auto native=[](void *owner,int op,DWORD delay)noexcept{if(op==0)return ::OpenClipboard(static_cast<HWND>(owner))!=FALSE;::Sleep(delay);return true;};return notex_windows_open_clipboard(hwnd,native);}"#.to_owned()
        } else {
            let args = if kind == 0 {
                "pIDataSource,grfKeyState,pt,nullptr,nullptr"
            } else {
                "nullptr,0,{0,0},pFEIn,pSTM"
            };
            let effect = if kind == 0 { "pdwEffect" } else { "nullptr" };
            let check = if kind == 0 {
                "if(context.failure)errorStatus=static_cast<Status>(notex_windows_drag_failure_status());"
            } else {
                "if(context.failure)std::rethrow_exception(context.failure);"
            };
            format!(
                "{signature} {{\nstruct Context {{ScintillaWin &d;LPDATAOBJECT source;DWORD keys;POINTL screen;FORMATETC *input;STGMEDIUM *output;STGMEDIUM medium;std::string text;std::optional<GlobalMemory> locked;GlobalMemory global;POINT client;SelectionPosition position;std::exception_ptr failure;}};\nContext context{{*this,{args},{{}},{{}},{{}},{{}},{{}},{{}},{{}}}};\n{CALLBACK}\nconst HRESULT result=notex_windows_drop_data(&context,native,{kind},{effect});\n{check}\nreturn result;\n}}"
            )
        };
        source.replace_range(start..end, &body);
        ported.push_str(&body);
        ported.push('\n');
    }
    let start = source
        .find("bool OpenClipboardRetry(")
        .expect("drop/data declarations");
    source.insert_str(start, DECLARATIONS);
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
    fs::write(
        output.join("notex_reference_windows_drop_data.inc"),
        original,
    )
    .expect("drop/data reference");
    fs::write(output.join("notex_windows_drop_data_adapter.inc"), ported)
        .expect("drop/data adapter");
}
const DECLARATIONS: &str = r#"
static_assert(DATA_E_FORMATETC==static_cast<HRESULT>(0x80040064u));
using NotexWindowsDropDataCall=bool (*)(void *,int,Sci::Position,Sci::Position *) noexcept;
extern "C" HRESULT notex_windows_drop_data(void *,NotexWindowsDropDataCall,int,PDWORD) noexcept;
extern "C" bool notex_windows_open_clipboard(void *,bool (*)(void *,int,DWORD) noexcept) noexcept;
"#;
const CALLBACK: &str = r#"
const auto native=[](void *opaque,int op,Sci::Position a,Sci::Position *reply)noexcept{
 auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;
 try{auto &d=c.d;switch(op){
 case 0:*reply=d.EffectFromState(c.keys);break;
 case 1:*reply=d.dragDropEnabled;break;
 case 2:*reply=c.source!=nullptr;break;
 case 3:d.SetDragPosition(SelectionPosition(Sci::invalidPosition));break;
 case 4:{FORMATETC format;notex_windows_format_fill(&format,CF_UNICODETEXT);*reply=c.source->GetData(&format,&c.medium);break;}
 case 5:*reply=c.medium.hGlobal!=nullptr;break;
 case 6:c.locked.emplace(c.medium.hGlobal);break;
 case 7:*reply=c.locked->ptr!=nullptr;break;
 case 8:c.text=d.EncodeWString(static_cast<const wchar_t *>(c.locked->ptr));break;
 case 9:c.locked->Unlock();c.locked.reset();break;
 case 10: ::ReleaseStgMedium(&c.medium);break;
 case 11:*reply=c.text.empty();break;
 case 12:{FORMATETC format;notex_windows_format_fill(&format,d.cfColumnSelect);*reply=c.source->QueryGetData(&format);break;}
 case 13:c.client={c.screen.x,c.screen.y};::ScreenToClient(d.MainHWND(),&c.client);break;
 case 14:c.position=d.SPositionFromLocation(PointFromPOINT(c.client),false,false,d.UserVirtualSpace());break;
 case 15:d.DropAt(c.position,c.text,(a&1)!=0,(a&2)!=0);break;
 case 20:*reply=SupportedFormat(c.input);break;
 case 21:c.output->tymed=TYMED_HGLOBAL;break;
 case 22:d.CopyToGlobal(c.global,d.drag);break;
 case 23:*reply=static_cast<bool>(c.global);break;
 case 24:c.output->hGlobal=c.global.Unlock();break;
 case 25:c.output->hGlobal={};break;
 case 26:c.output->pUnkForRelease=nullptr;break;
 }return true;}catch(...){c.failure=std::current_exception();return false;}
};
"#;
