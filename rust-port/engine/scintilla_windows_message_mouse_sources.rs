use std::{fs, path::Path};
pub fn postprocess(path: &Path, output: &Path) {
    let mut source = fs::read_to_string(path).unwrap();
    replace(&mut source, output);
    fs::write(path, source).unwrap();
}
pub fn replace(source: &mut String, output: &Path) {
    let signature =
        "sptr_t ScintillaWin::MouseMessage(unsigned int iMessage, uptr_t wParam, sptr_t lParam)";
    let first = source.find(signature).unwrap();
    let last = first + source[first..].find("\n}\n").unwrap() + 2;
    fs::write(
        output.join("notex_reference_windows_message_mouse.inc"),
        &source[first..last],
    )
    .unwrap();
    source.replace_range(first..last, REPLACEMENT);
    fs::write(
        output.join("notex_windows_message_mouse_adapter.inc"),
        REPLACEMENT,
    )
    .unwrap();
}
const REPLACEMENT: &str = r#"
struct NotexWindowsMessageMouseReply{ptrdiff_t value;double real;};
using NotexWindowsMessageMouseCall=bool (*)(void *,int,ptrdiff_t,NotexWindowsMessageMouseReply *)noexcept;
extern "C" ptrdiff_t notex_windows_message_mouse(void *,NotexWindowsMessageMouseCall,unsigned int,uintptr_t)noexcept;
static_assert(WM_LBUTTONDOWN==0x201&&WM_LBUTTONUP==0x202&&WM_RBUTTONDOWN==0x204&&WM_MBUTTONDOWN==0x207&&WM_MOUSEMOVE==0x200&&WM_MOUSELEAVE==0x2a3&&WM_MOUSEWHEEL==0x20a&&WM_MOUSEHWHEEL==0x20e&&MK_SHIFT==4&&MK_CONTROL==8&&static_cast<int>(Wrap::None)==0&&static_cast<int>(Message::ZoomIn)==2333&&static_cast<int>(Message::ZoomOut)==2334);
sptr_t ScintillaWin::MouseMessage(unsigned int iMessage,uptr_t wParam,sptr_t lParam){
 struct Context{ScintillaWin &d;unsigned int message;uptr_t wParam;sptr_t lParam;Point point;std::optional<IMContext> imc;std::exception_ptr failure;};Context context{*this,iMessage,wParam,lParam,PointFromLParam(lParam),{},{}};
 const auto native=+[](void *opaque,int op,ptrdiff_t a,NotexWindowsMessageMouseReply *reply)noexcept{
  auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;try{auto &d=c.d;switch(op){
   case 0:c.imc.emplace(d.MainHWND());reply->value=static_cast<bool>(*c.imc);break;case 1:c.imc->Notify(true);break;case 2:c.imc.reset();break;
   case 3: ::SetFocus(d.MainHWND());break;
   case 4:d.ButtonDownWithModifiers(PointFromLParam(c.lParam),::GetMessageTime(),d.MouseModifiers(c.wParam));break;
   case 5:d.ButtonUpWithModifiers(PointFromLParam(c.lParam),::GetMessageTime(),d.MouseModifiers(c.wParam));break;
   case 6:reply->value=d.PointInSelection(c.point);break;case 7:d.CancelModes();break;
   case 8:d.SetEmptySelection(d.PositionFromLocation(PointFromLParam(c.lParam)));break;
   case 9:d.RightButtonDownWithModifiers(c.point,::GetMessageTime(),d.MouseModifiers(c.wParam));break;
   case 10:d.cursorIsHidden=false;break;case 11:reply->value=d.ptMouseLast!=c.point;break;
   case 12:d.SetTrackMouseLeaveEvent(a!=0);break;case 13:d.ButtonMoveWithModifiers(c.point,::GetMessageTime(),d.MouseModifiers(c.wParam));break;case 14:d.MouseLeave();break;
   case 15:reply->value=::DefWindowProc(d.MainHWND(),c.message,c.wParam,c.lParam);break;
   case 16:reply->value=d.mouseWheelCaptures;break;
   case 17:{RECT rectangle;GetWindowRect(d.MainHWND(),&rectangle);reply->value=PtInRect(&rectangle,POINTFromLParam(c.lParam));break;}
   case 18:reply->value=d.ac.Active();break;case 19: ::SendMessage(HwndFromWindow(*(d.ac.lb)),c.message,c.wParam,c.lParam);break;
   case 20:reply->value=static_cast<int>(d.vs.wrap.state);break;case 21:reply->value=d.charsPerScroll;break;
   case 22:reply->value=(a?d.horizontalWheelDelta:d.verticalWheelDelta).Accumulate(c.wParam);break;
   case 23:reply->value=(a?d.horizontalWheelDelta:d.verticalWheelDelta).Actions();break;
   case 24:reply->real=d.vs.aveCharWidth;break;case 25:reply->value=d.xOffset;break;case 26:d.HorizontalScrollToClamped(static_cast<int>(a));break;
   case 27:reply->value=d.linesPerScroll;break;case 28:reply->value=d.LinesOnScreen();break;case 29:d.KeyCommand(static_cast<Message>(a));break;
   case 30:reply->value=d.topLine;break;case 31:d.ScrollTo(a);break;
  }return true;}catch(...){c.failure=std::current_exception();return false;}
 };
 const auto result=notex_windows_message_mouse(&context,native,iMessage,wParam);if(context.failure)std::rethrow_exception(context.failure);return result;
}
"#;
