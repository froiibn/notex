use std::{fs, path::Path};
pub fn postprocess(path: &Path, output: &Path) {
    let mut source = fs::read_to_string(path).unwrap();
    replace(&mut source, output);
    fs::write(path, source).unwrap();
}
pub fn replace(source: &mut String, output: &Path) {
    let signature = "sptr_t ScintillaWin::WndProc(Message iMessage, uptr_t wParam, sptr_t lParam)";
    let first = source.find(signature).unwrap();
    let last = first + source[first..].find("\n}\n").unwrap() + 2;
    fs::write(
        output.join("notex_reference_windows_wnd_proc.inc"),
        &source[first..last],
    )
    .unwrap();
    source.replace_range(first..last, REPLACEMENT);
    fs::write(
        output.join("notex_windows_wnd_proc_adapter.inc"),
        REPLACEMENT,
    )
    .unwrap();
}
const REPLACEMENT: &str = r#"
using NotexWindowsWndProcCall=bool (*)(void *,int,ptrdiff_t,ptrdiff_t *)noexcept;
extern "C" ptrdiff_t notex_windows_wnd_proc(void *,NotexWindowsWndProcCall,unsigned int,uintptr_t,ptrdiff_t)noexcept;
extern "C" int notex_windows_wnd_status(int,int)noexcept;
static_assert(WM_CREATE==1&&WM_COMMAND==0x111&&WM_PAINT==0xf&&WM_PRINTCLIENT==0x318&&WM_VSCROLL==0x115&&WM_HSCROLL==0x114&&WM_SIZE==5&&WM_TIMER==0x113&&WM_GETMINMAXINFO==0x24&&WM_SETCURSOR==0x20&&HTCLIENT==1&&WM_SETTINGCHANGE==0x1a&&WM_GETDLGCODE==0x87&&(DLGC_HASSETSEL|DLGC_WANTALLKEYS)==12&&WM_SYSCOLORCHANGE==0x15&&WM_DPICHANGED==0x2e0&&WM_DPICHANGED_AFTERPARENT==0x2e3&&WM_CONTEXTMENU==0x7b&&WM_ERASEBKGND==0x14&&WM_SETREDRAW==0xb&&WM_CAPTURECHANGED==0x215&&WM_MOVE==3&&WM_MOUSEACTIVATE==0x21&&WM_NCHITTEST==0x84&&WM_NCCALCSIZE==0x83&&WM_NCMOUSEMOVE==0xa0&&WM_NCLBUTTONDOWN==0xa1&&WM_SYSCOMMAND==0x112&&WM_WINDOWPOSCHANGING==0x46&&WM_NCPAINT==0x85&&WM_WINDOWPOSCHANGED==0x47&&WM_GETTEXTLENGTH==0xe&&WM_GETTEXT==0xd&&static_cast<int>(Status::BadAlloc)==2&&static_cast<int>(Status::Failure)==1);
sptr_t ScintillaWin::WndProc(Message iMessage,uptr_t wParam,sptr_t lParam){
 try{
  static_assert(idleTimerID==2&&fineTimerStart==3);
  struct Context{ScintillaWin &d;unsigned int message;Message mapped;uptr_t wParam;sptr_t lParam;POINT point;std::exception_ptr failure;};Context context{*this,static_cast<unsigned int>(iMessage),iMessage,wParam,lParam,{},{}};
  const auto native=+[](void *opaque,int op,ptrdiff_t a,ptrdiff_t *reply)noexcept{
   auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;try{auto &d=c.d;switch(op){
    case 0:d.ctrlID=::GetDlgCtrlID(HwndFromWindow(d.wMain));break;case 1:d.UpdateBaseElements();break;case 2:d.GetMouseParameters();break;case 3: ::RegisterDragDrop(d.MainHWND(),&d.dt);break;
    case 4:d.Command(static_cast<int>(a));break;case 5:*reply=d.WndPaint();break;case 6:*reply=d.IsCompatibleDC(reinterpret_cast<HDC>(c.wParam));break;
    case 7:*reply=::DefWindowProc(d.MainHWND(),c.message,c.wParam,c.lParam);break;case 8:d.FullPaintDC(reinterpret_cast<HDC>(c.wParam));break;
    case 9:d.ScrollMessage(c.wParam);break;case 10:d.HorizontalScrollMessage(c.wParam);break;case 11:d.SizeWindow();break;case 12:*reply=d.idler.state;break;
    case 13:SendMessage(d.MainHWND(),SC_WIN_IDLE,0,1);break;case 14:d.TickFor(static_cast<TickReason>(a));break;
    case 15:*reply=d.IdleMessage(c.message,c.wParam,c.lParam);break;case 16:*reply=d.MouseMessage(c.message,c.wParam,c.lParam);break;
    case 17:*reply=d.cursorIsHidden;break;case 18:*reply=::GetCursorPos(&c.point);break;case 19: ::ScreenToClient(d.MainHWND(),&c.point);break;
    case 20:d.DisplayCursor(d.ContextCursor(PointFromPOINT(c.point)));break;case 21:*reply=d.KeyMessage(c.message,c.wParam,c.lParam);break;
    case 22:*reply=static_cast<int>(d.technology);break;
    case 23:
#if defined(USE_D2D)
     *reply=d.UpdateRenderingParams(a!=0);
#endif
     break;
    case 24:d.InvalidateStyleRedraw();break;case 25:*reply=d.FocusMessage(c.message,c.wParam,c.lParam);break;case 26:d.InvalidateStyleData();break;
    case 27:d.dpi=static_cast<UINT>(a);break;case 28:d.reverseArrowCursor.Invalidate();break;case 29:*reply=DpiForWindow(d.wMain.GetID());break;case 30:*reply=d.dpi;break;
    case 31:*reply=d.ShowContextMenu(c.message,c.wParam,c.lParam);break;case 32:d.SetScrollBars();break;case 33:d.SetVerticalScrollPos();break;case 34:d.SetHorizontalScrollPos();break;
    case 35:d.capturedMouse=false;break;case 36:d.DropGraphics();break;case 37:d.Redraw();break;case 38:*reply=d.GetTextLength();break;case 39:*reply=d.GetText(c.wParam,c.lParam);break;
    case 40:*reply=d.IMEMessage(c.message,c.wParam,c.lParam);break;case 41:*reply=d.EditMessage(c.message,c.wParam,c.lParam);break;
    case 42:c.mapped=SciMessageFromEM(c.message);*reply=static_cast<int>(c.mapped);break;case 43:*reply=d.SciMessage(c.mapped,c.wParam,c.lParam);break;
    case 44:*reply=d.ScintillaBase::WndProc(c.mapped,c.wParam,c.lParam);break;
    case 45:
#if defined(USE_D2D)
     *reply=1;
#endif
     break;
    case 46:
#ifdef SCI_OWNREGEX
     *reply=1;
#endif
     break;
   }return true;}catch(...){c.failure=std::current_exception();return false;}
  };
  const auto result=notex_windows_wnd_proc(&context,native,context.message,wParam,lParam);if(context.failure)std::rethrow_exception(context.failure);return result;
 }catch(std::bad_alloc &){errorStatus=static_cast<Status>(notex_windows_wnd_status(0,0));}
 catch(const Failure &failure){errorStatus=static_cast<Status>(notex_windows_wnd_status(1,static_cast<int>(failure.status)));}
 catch(...){errorStatus=static_cast<Status>(notex_windows_wnd_status(2,0));}
 return 0;
}
"#;
