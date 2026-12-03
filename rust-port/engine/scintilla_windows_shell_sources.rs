use std::{fs, path::Path};
pub fn postprocess(path: &Path, output: &Path) {
    let mut source = fs::read_to_string(path).unwrap();
    replace(&mut source, output);
    fs::write(path, source).unwrap();
}
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, kind, context, callback, parameter, result) in [
        (
            "void ScintillaWin::NotifyFocus(bool focus)",
            0,
            "struct Context{ScintillaWin &d;std::exception_ptr failure;};Context context{*this,{}};",
            FOCUS,
            "focus",
            "",
        ),
        (
            "void ScintillaWin::NotifyDoubleClick(Point pt, KeyMod modifiers)",
            1,
            "struct Context{ScintillaWin &d;Point point;KeyMod modifiers;std::exception_ptr failure;};Context context{*this,pt,modifiers,{}};",
            DOUBLE,
            "static_cast<int>(modifiers)",
            "",
        ),
        (
            "void ScintillaWin::CreateCallTipWindow(PRectangle)",
            2,
            "struct Context{ScintillaWin &d;std::exception_ptr failure;};Context context{*this,{}};",
            CREATE,
            "0",
            "",
        ),
        (
            "bool ScintillaWin::Unregister() noexcept",
            3,
            "struct Context{std::exception_ptr failure;};Context context{};",
            UNREGISTER,
            "0",
            "return result!=0;",
        ),
    ] {
        let first = source.find(signature).unwrap();
        let last = first + source[first..].find("\n}\n").unwrap() + 2;
        original.push_str(&source[first..last]);
        original.push('\n');
        let body = format!(
            "{signature}{{\n{context}\n{callback}\nconst auto result=notex_windows_shell(&context,native,{kind},{parameter});if(context.failure)std::rethrow_exception(context.failure);{result}\n}}"
        );
        source.replace_range(first..last, &body);
        ported.push_str(&body);
        ported.push('\n');
    }
    let first = source.find("class ReverseArrowCursor {").unwrap();
    let last = first + source[first..].find("\n};").unwrap() + 3;
    original.push_str(&source[first..last]);
    original.push('\n');
    let load = source.find("\tHCURSOR Load(UINT dpi) noexcept {").unwrap();
    let end = load + source[load..].find("\n\t}\n").unwrap() + 3;
    source.replace_range(load..end, CURSOR_LOAD);
    let first = source.find("class ReverseArrowCursor {").unwrap();
    let last = first + source[first..].find("\n};").unwrap() + 3;
    ported.push_str(&source[first..last]);
    ported.push('\n');
    let signature = "void ScintillaWin::AddToPopUp(const char *label, int cmd, bool enabled)";
    let first = source.find(signature).unwrap();
    let last = first + source[first..].find("\n}\n").unwrap() + 2;
    original.push_str(&source[first..last]);
    original.push('\n');
    let body = format!(
        "{signature}{{const auto plan=notex_windows_menu_plan(static_cast<unsigned char>(label[0]),cmd,enabled);::AppendMenuA(static_cast<HMENU>(popup.GetID()),plan.flags,plan.command,plan.separator?\"\":label);}}"
    );
    source.replace_range(first..last, &body);
    ported.push_str(&body);
    ported.push('\n');
    let first = source.find("class ReverseArrowCursor {").unwrap();
    source.insert_str(first, DECLARATIONS);
    fs::write(output.join("notex_reference_windows_shell.inc"), original).unwrap();
    fs::write(output.join("notex_windows_shell_adapter.inc"), ported).unwrap();
}
const DECLARATIONS: &str = r#"
using NotexWindowsShellCall=bool (*)(void *,int,ptrdiff_t,ptrdiff_t *)noexcept;
extern "C" ptrdiff_t notex_windows_shell(void *,NotexWindowsShellCall,int,ptrdiff_t)noexcept;
struct NotexWindowsMenuPlan{UINT flags;UINT_PTR command;bool separator;};
extern "C" NotexWindowsMenuPlan notex_windows_menu_plan(unsigned char,int,bool)noexcept;
static_assert(MF_SEPARATOR==0x800&&MF_STRING==0&&(MF_DISABLED|MF_GRAYED)==3&&static_cast<int>(FocusChange::Setfocus)==512&&static_cast<int>(FocusChange::Killfocus)==256&&static_cast<int>(KeyMod::Shift)==1&&offsetof(NotexWindowsMenuPlan,command)==8&&offsetof(NotexWindowsMenuPlan,separator)==16);
"#;
const FOCUS: &str = r#"
const auto native=+[](void *opaque,int op,ptrdiff_t a,ptrdiff_t *reply)noexcept{auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;try{auto &d=c.d;switch(op){
 case 0:*reply=d.commandEvents;break;case 1: ::SendMessage(::GetParent(d.MainHWND()),WM_COMMAND,MAKEWPARAM(d.GetCtrlID(),a),reinterpret_cast<LPARAM>(d.MainHWND()));break;case 2:d.Editor::NotifyFocus(a!=0);break;
 }return true;}catch(...){c.failure=std::current_exception();return false;}};
"#;
const DOUBLE: &str = r#"
const auto native=+[](void *opaque,int op,ptrdiff_t a,ptrdiff_t *)noexcept{auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;try{auto &d=c.d;switch(op){
 case 3:d.ScintillaBase::NotifyDoubleClick(c.point,c.modifiers);break;case 4:{const POINT point=POINTFromPoint(c.point);::SendMessage(d.MainHWND(),WM_LBUTTONDBLCLK,a?MK_SHIFT:0,MAKELPARAM(point.x,point.y));break;}
 }return true;}catch(...){c.failure=std::current_exception();return false;}};
"#;
const CREATE: &str = r#"
const auto native=+[](void *opaque,int op,ptrdiff_t a,ptrdiff_t *reply)noexcept{auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;try{auto &d=c.d;switch(op){
 case 5:*reply=d.ct.wCallTip.Created();break;case 6:*reply=reinterpret_cast<ptrdiff_t>(::CreateWindow(callClassName,TEXT("ACallTip"),WS_POPUP,100,100,150,20,d.MainHWND(),{},GetWindowInstance(d.MainHWND()),&d));break;
 case 7:d.ct.wCallTip=reinterpret_cast<HWND>(a);break;case 8:d.ct.wDraw=reinterpret_cast<HWND>(a);break;
 }return true;}catch(...){c.failure=std::current_exception();return false;}};
"#;
const UNREGISTER: &str = r#"
const auto native=+[](void *opaque,int op,ptrdiff_t,ptrdiff_t *reply)noexcept{auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;try{switch(op){
 case 9:*reply=scintillaClassAtom!=0;break;case 10:*reply=::UnregisterClass(MAKEINTATOM(scintillaClassAtom),hInstance);break;case 11:scintillaClassAtom=0;break;
 case 12:*reply=callClassAtom!=0;break;case 13:*reply=::UnregisterClass(MAKEINTATOM(callClassAtom),hInstance);break;case 14:callClassAtom=0;break;
 }return true;}catch(...){c.failure=std::current_exception();return false;}};
"#;
const CURSOR_LOAD: &str = r#"
 HCURSOR Load(UINT dpi)noexcept{
  struct Context{ReverseArrowCursor &d;UINT dpi;};Context context{*this,dpi};
  const auto native=+[](void *opaque,int op,ptrdiff_t a,ptrdiff_t *reply)noexcept{auto &c=*static_cast<Context *>(opaque);switch(op){
   case 15:*reply=reinterpret_cast<ptrdiff_t>(c.d.cursor);break;case 16:*reply=c.d.valid;break;case 17: ::DestroyCursor(c.d.cursor);break;case 18:c.d.valid=true;break;
   case 19:*reply=reinterpret_cast<ptrdiff_t>(LoadReverseArrowCursor(c.dpi));break;case 20:c.d.cursor=reinterpret_cast<HCURSOR>(a);break;case 21:*reply=reinterpret_cast<ptrdiff_t>(::LoadCursor({},IDC_ARROW));break;
  }return true;};return reinterpret_cast<HCURSOR>(notex_windows_shell(&context,native,4,0));
 }
"#;
