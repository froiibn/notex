use std::{fs, path::Path};
pub fn postprocess(path: &Path, output: &Path) {
    let mut source = fs::read_to_string(path).expect("Windows source before drag");
    replace(&mut source, output);
    fs::write(path, source).expect("Windows drag source");
}
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, kind) in [
        ("void ScintillaWin::StartDrag()", 0),
        (
            "STDMETHODIMP ScintillaWin::DragEnter(LPDATAOBJECT pIDataSource, DWORD grfKeyState,\n                                     POINTL, PDWORD pdwEffect)",
            1,
        ),
        (
            "STDMETHODIMP ScintillaWin::DragOver(DWORD grfKeyState, POINTL pt, PDWORD pdwEffect)",
            2,
        ),
        ("STDMETHODIMP ScintillaWin::DragLeave()", 3),
    ] {
        let start = source
            .find(signature)
            .expect("Windows drag lifecycle method");
        let end = start
            + source[start..]
                .find("\n}\n")
                .expect("Windows drag lifecycle end")
            + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        let pointer = if kind == 1 { "pIDataSource" } else { "nullptr" };
        let keys = if kind == 1 || kind == 2 {
            "grfKeyState"
        } else {
            "0"
        };
        let point = if kind == 2 { "pt" } else { "{0,0}" };
        let effect = if kind == 1 || kind == 2 {
            "pdwEffect"
        } else {
            "nullptr"
        };
        let check = if kind < 2 {
            "if(context.failure)std::rethrow_exception(context.failure);"
        } else {
            "if(context.failure)errorStatus=static_cast<Status>(notex_windows_drag_failure_status());"
        };
        let ret = if kind == 0 { "" } else { "return result;" };
        let body = format!(
            "{signature} {{\nstruct Context {{ScintillaWin &d;LPDATAOBJECT source;DWORD keys;POINTL screen;POINT client;SelectionPosition position;DWORD effect;std::exception_ptr failure;}};\nContext context{{*this,{pointer},{keys},{point},{{}},{{}},0,{{}}}};\n{CALLBACK}\nconst HRESULT result=notex_windows_drag_lifecycle(&context,native,{kind},{effect});\n{check}\n{ret}\n}}"
        );
        source.replace_range(start..end, &body);
        ported.push_str(&body);
        ported.push('\n');
    }
    let start = source
        .find("void ScintillaWin::StartDrag()")
        .expect("Windows drag declarations");
    source.insert_str(start, DECLARATIONS);
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
    fs::write(output.join("notex_reference_windows_drag.inc"), original)
        .expect("Windows drag reference");
    fs::write(output.join("notex_windows_drag_adapter.inc"), ported).expect("Windows drag adapter");
}
const DECLARATIONS: &str = r#"
static_assert(DROPEFFECT_NONE==0&&DROPEFFECT_COPY==1&&DROPEFFECT_MOVE==2&&DRAGDROP_S_DROP==0x40100&&E_FAIL==static_cast<HRESULT>(0x80004005u)&&E_POINTER==static_cast<HRESULT>(0x80004003u)&&static_cast<int>(Status::Failure)==1);
struct NotexWindowsDragReply {Sci::Position value;DWORD effect;};
using NotexWindowsDragCall=bool (*)(void *,int,Sci::Position,NotexWindowsDragReply *) noexcept;
extern "C" HRESULT notex_windows_drag_lifecycle(void *,NotexWindowsDragCall,int,PDWORD) noexcept;
extern "C" int notex_windows_drag_failure_status() noexcept;
"#;
const CALLBACK: &str = r#"
const auto native=[](void *opaque,int op,Sci::Position a,NotexWindowsDragReply *reply)noexcept{
 auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;
 try{auto &d=c.d;switch(op){
 case 0:d.inDragDrop=DragDrop::dragging;break;
 case 1:d.dropWentOutside=true;break;
 case 2:reply->value=::DoDragDrop(&d.dob,&d.ds,static_cast<DWORD>(a),&c.effect);reply->effect=c.effect;break;
 case 3:reply->value=d.dropWentOutside;break;
 case 4:d.ClearSelection();break;
 case 5:d.inDragDrop=DragDrop::none;break;
 case 6:d.SetDragPosition(SelectionPosition(Sci::invalidPosition));break;
 case 7:reply->value=d.dragDropEnabled;break;
 case 8:reply->value=c.source!=nullptr;break;
 case 9:{FORMATETC format={CF_UNICODETEXT,nullptr,DVASPECT_CONTENT,-1,TYMED_HGLOBAL};reply->value=c.source->QueryGetData(&format);break;}
 case 10:d.hasOKText=a!=0;break;
 case 11:reply->effect=d.EffectFromState(c.keys);break;
 case 12:reply->value=d.hasOKText;break;
 case 13:reply->value=d.pdoc->IsReadOnly();break;
 case 14:c.client={c.screen.x,c.screen.y};::ScreenToClient(d.MainHWND(),&c.client);break;
 case 15:c.position=d.SPositionFromLocation(PointFromPOINT(c.client),false,false,d.UserVirtualSpace());break;
 case 16:d.SetDragPosition(c.position);break;
 }return true;}catch(...){c.failure=std::current_exception();return false;}
};
"#;
