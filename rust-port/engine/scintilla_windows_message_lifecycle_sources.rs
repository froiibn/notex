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
        (
            "sptr_t ScintillaWin::FocusMessage(unsigned int iMessage, uptr_t wParam, sptr_t)",
            0,
        ),
        (
            "sptr_t ScintillaWin::IMEMessage(unsigned int iMessage, uptr_t wParam, sptr_t lParam)",
            1,
        ),
        (
            "sptr_t ScintillaWin::IdleMessage(unsigned int iMessage, uptr_t wParam, sptr_t lParam)",
            2,
        ),
    ] {
        let first = source.find(signature).unwrap();
        let last = first + source[first..].find("\n}\n").unwrap() + 2;
        original.push_str(&source[first..last]);
        original.push('\n');
        let lparam = if kind == 0 { "0" } else { "lParam" };
        let body = format!(
            "{signature}{{\nstruct Context{{ScintillaWin &d;unsigned int message;uptr_t wParam;sptr_t lParam;HWND self,other,calltip;std::optional<IMContext> imc;std::exception_ptr failure;}};Context context{{*this,iMessage,wParam,{lparam},{{}},{{}},{{}},{{}},{{}}}};\n{CALLBACK}\nconst auto result=notex_windows_message_lifecycle(&context,native,{kind},iMessage,wParam,{lparam});if(context.failure)std::rethrow_exception(context.failure);return result;\n}}"
        );
        source.replace_range(first..last, &body);
        ported.push_str(&body);
        ported.push('\n');
    }
    let first = source.find("sptr_t ScintillaWin::FocusMessage(").unwrap();
    source.insert_str(first, DECLARATIONS);
    fs::write(
        output.join("notex_reference_windows_message_lifecycle.inc"),
        original,
    )
    .unwrap();
    fs::write(
        output.join("notex_windows_message_lifecycle_adapter.inc"),
        ported,
    )
    .unwrap();
}
const DECLARATIONS: &str = r#"
using NotexWindowsMessageLifecycleCall=bool (*)(void *,int,ptrdiff_t,ptrdiff_t,ptrdiff_t *)noexcept;
extern "C" ptrdiff_t notex_windows_message_lifecycle(void *,NotexWindowsMessageLifecycleCall,int,unsigned int,uintptr_t,ptrdiff_t)noexcept;
static_assert(WM_KILLFOCUS==8&&WM_SETFOCUS==7&&WM_INPUTLANGCHANGE==0x51&&WM_INPUTLANGCHANGEREQUEST==0x50&&WM_IME_NOTIFY==0x282&&WM_IME_KEYDOWN==0x290&&VK_HANJA==0x19&&WM_IME_REQUEST==0x288&&IMR_RECONVERTSTRING==4&&IMR_DOCUMENTFEED==7&&WM_IME_STARTCOMPOSITION==0x10d&&WM_IME_ENDCOMPOSITION==0x10e&&WM_IME_COMPOSITION==0x10f&&WM_IME_SETCONTEXT==0x281&&ISC_SHOWUICOMPOSITIONWINDOW==0x80000000u&&SC_WIN_IDLE==5001&&SC_WORK_IDLE==5002&&WAIT_TIMEOUT==258&&static_cast<int>(IMEInteraction::Inline)==1);
"#;
const CALLBACK: &str = r#"
const auto native=+[](void *opaque,int op,ptrdiff_t a,ptrdiff_t,ptrdiff_t *reply)noexcept{
 auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;try{auto &d=c.d;switch(op){
  case 0:c.other=reinterpret_cast<HWND>(c.wParam);c.self=d.MainHWND();c.calltip=HwndFromWindow(d.ct.wCallTip);break;
  case 1:*reply=::IsChild(c.self,c.other);break;case 2:*reply=c.other==c.calltip;break;
  case 3:d.SetFocusState(a!=0);break;case 4:d.DestroySystemCaret();break;case 5:d.CreateSystemCaret();break;
  case 6:c.imc.emplace(d.MainHWND());*reply=static_cast<bool>(*c.imc);break;case 7:c.imc->Notify(true);break;
  case 8:*reply=::DefWindowProc(d.MainHWND(),c.message,c.wParam,a);break;case 9:d.ToggleHanja();break;
  case 10:*reply=d.ImeOnReconvert(c.lParam);break;case 11:*reply=d.ImeOnDocumentFeed(c.lParam);break;
  case 12:*reply=d.KoreanIME();break;case 13:*reply=static_cast<int>(d.imeInteraction);break;
  case 14:d.ImeStartComposition();break;case 15:d.ImeEndComposition();break;
  case 16:*reply=d.HandleCompositionInline(c.wParam,c.lParam);break;case 17:*reply=d.HandleCompositionWindowed(c.wParam,c.lParam);break;
  case 18:*reply=d.idler.state;break;case 19:*reply=MsgWaitForMultipleObjects(0,nullptr,0,0,QS_INPUT|QS_HOTKEY);break;
  case 20:*reply=d.Idle();break;case 21:*reply=GetTickCount();break;case 22:PostMessage(d.MainHWND(),SC_WIN_IDLE,a,0);break;
  case 23:d.SetIdle(false);break;case 24:d.IdleWork();break;
 }return true;}catch(...){c.failure=std::current_exception();return false;}
};
"#;
