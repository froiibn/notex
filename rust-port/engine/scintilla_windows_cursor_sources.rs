use std::{fs, path::Path};
pub fn postprocess(path: &Path, output: &Path) {
    let mut source = fs::read_to_string(path).unwrap();
    replace(&mut source, output);
    fs::write(path, source).unwrap();
}
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, kind) in [
        ("void ScintillaWin::DisplayCursor(Window::Cursor c)", 0),
        ("Window::Cursor ScintillaWin::ContextCursor(Point pt)", 1),
        (
            "sptr_t ScintillaWin::ShowContextMenu(unsigned int iMessage, uptr_t wParam, sptr_t lParam)",
            2,
        ),
        ("void ScintillaWin::GetMouseParameters() noexcept", 3),
        ("bool ScintillaWin::PaintContains(PRectangle rc)", 4),
    ] {
        let first = source.find(signature).unwrap();
        let last = first + source[first..].find("\n}\n").unwrap() + 2;
        original.push_str(&source[first..last]);
        original.push('\n');
        let pt = if kind == 1 { "pt" } else { "Point{}" };
        let rect = if kind == 4 { "rc" } else { "PRectangle{}" };
        let (message, wparam, lparam) = if kind == 2 {
            ("iMessage", "wParam", "lParam")
        } else {
            ("0", "0", "0")
        };
        let parameter = if kind == 0 {
            "static_cast<int>(c)"
        } else {
            "0"
        };
        let result = match kind {
            1 => "return static_cast<Window::Cursor>(result);",
            2 => "return result;",
            4 => "return result!=0;",
            _ => "",
        };
        let callback = if kind == 4 {
            CALLBACK.to_owned()
        } else {
            CALLBACK.replace(
                "case 29:reply->value=BoundsContains(d.rcPaint,d.hRgnUpdate,c.rectangle);break;",
                "",
            )
        };
        let body = format!(
            "{signature}{{\nstatic_assert(static_cast<int>(DragDrop::dragging)==2&&static_cast<int>(PaintState::painting)==1);\nstruct Context{{ScintillaWin &d;Point pt,client,screen;PRectangle rectangle;POINT point;unsigned int message;uptr_t wParam;sptr_t lParam;std::exception_ptr failure;}};Context context{{*this,{pt},Point{{}},Point{{}},{rect},{{}},{message},{wparam},{lparam},{{}}}};\n{callback}\nconst auto result=notex_windows_cursor(&context,native,{kind},{parameter});if(context.failure)std::rethrow_exception(context.failure);{result}\n}}"
        );
        source.replace_range(first..last, &body);
        ported.push_str(&body);
        ported.push('\n');
    }
    let signature = "KeyMod ScintillaWin::MouseModifiers(uptr_t wParam) noexcept";
    let first = source.find(signature).unwrap();
    let last = first + source[first..].find("\n}\n").unwrap() + 2;
    original.push_str(&source[first..last]);
    original.push('\n');
    let body = format!(
        "{signature}{{return static_cast<KeyMod>(notex_windows_mouse_modifiers(wParam,KeyboardIsKeyDown(VK_MENU)));}}"
    );
    source.replace_range(first..last, &body);
    ported.push_str(&body);
    ported.push('\n');
    let first = source.find("void ScintillaWin::DisplayCursor(").unwrap();
    source.insert_str(first, DECLARATIONS);
    fs::write(output.join("notex_reference_windows_cursor.inc"), original).unwrap();
    fs::write(output.join("notex_windows_cursor_adapter.inc"), ported).unwrap();
}
const DECLARATIONS: &str = r#"
struct NotexWindowsCursorReply{ptrdiff_t value;double x,y;};
using NotexWindowsCursorCall=bool (*)(void *,int,ptrdiff_t,NotexWindowsCursorReply *)noexcept;
extern "C" ptrdiff_t notex_windows_cursor(void *,NotexWindowsCursorCall,int,ptrdiff_t)noexcept;
extern "C" int notex_windows_mouse_modifiers(uintptr_t,bool)noexcept;
static_assert(static_cast<int>(CursorShape::Normal)==-1&&static_cast<int>(Window::Cursor::reverseArrow)==7&&static_cast<int>(Window::Cursor::text)==1&&static_cast<int>(Window::Cursor::arrow)==2&&static_cast<int>(Window::Cursor::up)==3&&static_cast<int>(Window::Cursor::hand)==8&&MK_SHIFT==4&&MK_CONTROL==8&&static_cast<int>(KeyMod::Shift)==1&&static_cast<int>(KeyMod::Ctrl)==2&&static_cast<int>(KeyMod::Alt)==4&&WHEEL_PAGESCROLL==0xffffffffu);
"#;
const CALLBACK: &str = r#"
const auto native=+[](void *opaque,int op,ptrdiff_t a,NotexWindowsCursorReply *reply)noexcept{
 auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;try{auto &d=c.d;switch(op){
 case 0:reply->value=static_cast<int>(d.cursorMode);break;case 1:reply->value=d.dpi;break;case 2:reply->x=d.deviceScaleFactor;break;
 case 3: ::SetCursor(d.reverseArrowCursor.Load(static_cast<UINT>(a)));break;case 30:d.wMain.SetCursor(static_cast<Window::Cursor>(a));break;
 case 4:reply->value=static_cast<int>(d.inDragDrop);break;case 5:reply->value=d.PointInSelMargin(c.pt);break;case 6:reply->value=static_cast<int>(d.GetMarginCursor(c.pt));break;
 case 7:reply->value=d.dragDropEnabled;break;case 8:reply->value=d.SelectionEmpty();break;case 9:reply->value=d.PointInSelection(c.pt);break;
 case 19:reply->value=d.PointIsHotspot(c.pt);break;case 20:reply->value=d.hoverIndicatorPos;break;case 21:reply->value=d.PositionFromLocation(c.pt,true,true);break;
 case 10:c.screen=PointFromLParam(c.lParam);c.point=POINTFromLParam(c.lParam);reply->x=c.point.x;reply->y=c.point.y;break;
 case 11:c.client=d.PointMainCaret();c.point=POINTFromPoint(c.client);break;case 12: ::ClientToScreen(d.MainHWND(),&c.point);break;
 case 13:c.screen=PointFromPOINT(c.point);break;case 14: ::ScreenToClient(d.MainHWND(),&c.point);break;case 15:c.client=PointFromPOINT(c.point);break;
 case 16:reply->value=d.ShouldDisplayPopup(c.client);break;case 17:d.ContextMenu(c.screen);break;case 18:reply->value=::DefWindowProc(d.MainHWND(),c.message,c.wParam,c.lParam);break;
 case 22:d.reverseArrowCursor.Invalidate();break;case 23: ::SystemParametersInfo(SPI_GETWHEELSCROLLLINES,0,&d.linesPerScroll,0);break;
 case 24:reply->value=::SystemParametersInfo(SPI_GETWHEELSCROLLCHARS,0,&d.charsPerScroll,0);break;case 25:reply->value=d.linesPerScroll;break;
 case 26:d.charsPerScroll=static_cast<unsigned int>(a);break;case 27: ::SystemParametersInfo(SPI_GETMOUSEVANISH,0,&d.typingWithoutCursor,0);break;
 case 28:reply->value=static_cast<int>(d.paintState);break;case 29:reply->value=BoundsContains(d.rcPaint,d.hRgnUpdate,c.rectangle);break;
 }return true;}catch(...){c.failure=std::current_exception();return false;}
};
"#;
