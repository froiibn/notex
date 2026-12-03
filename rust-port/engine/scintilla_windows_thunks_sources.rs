use std::{fs, path::Path};
pub fn postprocess(path: &Path, output: &Path) {
    let mut source = fs::read_to_string(path).unwrap();
    replace(&mut source, output);
    fs::write(path, source).unwrap();
}
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (head, kind) in [
        ("LRESULT CALLBACK ScintillaWin::SWndProc(", 0),
        ("LRESULT CALLBACK ScintillaWin::CTWndProc(", 1),
        ("LRESULT ScintillaWin::CTProcessMessage(", 2),
    ] {
        let first = source.find(head).unwrap();
        let last = first + source[first..].find("\n}\n").unwrap() + 2;
        let signature = &source[first..first + source[first..].find('{').unwrap()];
        original.push_str(&source[first..last]);
        original.push('\n');
        let initial = if kind == 2 {
            "this"
        } else {
            "static_cast<ScintillaWin *>(PointerFromWindow(hWnd))"
        };
        let body = format!(
            "{signature}{{\nstruct Context{{ScintillaWin *sci;HWND window;UINT message;WPARAM wParam;LPARAM lParam;POINT point;std::exception_ptr failure;}};Context context{{{initial},hWnd,iMessage,wParam,lParam,{{}},{{}}}};\n{CALLBACK}\nconst auto result=notex_windows_thunk(&context,native,{kind},iMessage);if(context.failure)std::rethrow_exception(context.failure);return result;\n}}"
        );
        source.replace_range(first..last, &body);
        ported.push_str(&body);
        ported.push('\n');
    }
    let first = source
        .find("LRESULT ScintillaWin::CTProcessMessage(")
        .unwrap();
    source.insert_str(first, DECLARATIONS);
    fs::write(output.join("notex_reference_windows_thunks.inc"), original).unwrap();
    fs::write(output.join("notex_windows_thunks_adapter.inc"), ported).unwrap();
}
const DECLARATIONS: &str = r#"
using NotexWindowsThunkCall=bool (*)(void *,int,ptrdiff_t *)noexcept;
extern "C" ptrdiff_t notex_windows_thunk(void *,NotexWindowsThunkCall,int,unsigned int)noexcept;
static_assert(WM_CREATE==1&&WM_NCDESTROY==0x82&&WM_PAINT==0xf&&WM_NCLBUTTONDOWN==0xa1&&WM_NCLBUTTONDBLCLK==0xa3&&WM_LBUTTONDOWN==0x201&&WM_SETCURSOR==0x20&&WM_NCHITTEST==0x84&&HTCAPTION==2&&static_cast<int>(Status::Failure)==1);
"#;
const CALLBACK: &str = r#"
const auto native=+[](void *opaque,int op,ptrdiff_t *reply)noexcept{
 auto &c=*static_cast<Context *>(opaque);
 if(op==5){c.failure=nullptr;return true;}if(c.failure&&op!=19)return false;
 try{switch(op){
  case 0:*reply=c.sci!=nullptr;break;
  case 1:{static std::once_flag once;std::call_once(once,Prepare);break;}
  case 2:c.sci=new ScintillaWin(c.window);break;case 3:SetWindowPointer(c.window,c.sci);break;
  case 4:*reply=c.sci->WndProc(static_cast<Message>(c.message),c.wParam,c.lParam);break;
  case 6:*reply=::DefWindowProc(c.window,c.message,c.wParam,c.lParam);break;
  case 7:c.sci->Finalise();break;case 8:delete c.sci;break;case 9:SetWindowPointer(c.window,nullptr);break;
  case 10:{CREATESTRUCT *created=static_cast<CREATESTRUCT *>(PtrFromSPtr(c.lParam));SetWindowPointer(c.window,created->lpCreateParams);break;}
  case 11:*reply=c.sci->CTProcessMessage(c.window,c.message,c.wParam,c.lParam);break;
  case 13:c.sci->CTPaint(c.window);break;
  case 14:c.point=POINTFromLParam(c.lParam);::ScreenToClient(c.window,&c.point);break;
  case 15:c.sci->ct.MouseClick(PointFromPOINT(c.point));break;case 16:c.sci->CallTipClick();break;
  case 17:c.sci->ct.MouseClick(PointFromLParam(c.lParam));break;
  case 18: ::SetCursor(::LoadCursor({},IDC_ARROW));break;case 19:c.sci->errorStatus=static_cast<Status>(1);break;
 }return true;}catch(...){c.failure=std::current_exception();return false;}
};
"#;
