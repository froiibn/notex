use std::{fs, path::Path};
pub fn postprocess(path: &Path, output: &Path) {
    let mut source = fs::read_to_string(path).expect("Windows source before runtime");
    replace(&mut source, output);
    fs::write(path, source).expect("Windows runtime source");
}
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, kind) in [
        (
            "void ScintillaWin::FineTickerStart(TickReason reason, int millis, int tolerance)",
            0,
        ),
        ("void ScintillaWin::FineTickerCancel(TickReason reason)", 1),
        ("bool ScintillaWin::SetIdle(bool on)", 2),
        (
            "void ScintillaWin::QueueIdleWork(WorkItems items, Sci::Position upTo)",
            3,
        ),
        ("void ScintillaWin::IdleWork()", 4),
        ("void ScintillaWin::SetMouseCapture(bool on)", 5),
        (
            "void ScintillaWin::SetTrackMouseLeaveEvent(bool on) noexcept",
            6,
        ),
        ("void ScintillaWin::HideCursorIfPreferred() noexcept", 7),
        ("void ScintillaWin::UpdateBaseElements()", 8),
    ] {
        let start = source.find(signature).expect("Windows runtime method");
        let end = start + source[start..].find("\n}\n").expect("Windows runtime end") + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        let reason = if kind < 2 {
            "reason"
        } else {
            "static_cast<TickReason>(0)"
        };
        let millis = if kind == 0 { "millis" } else { "0" };
        let tolerance = if kind == 0 { "tolerance" } else { "0" };
        let items = if kind == 3 {
            "items"
        } else {
            "static_cast<WorkItems>(0)"
        };
        let up_to = if kind == 3 { "upTo" } else { "0" };
        let parameter = if kind == 0 {
            "millis"
        } else if matches!(kind, 2 | 5 | 6) {
            "on"
        } else {
            "0"
        };
        let ret = if kind == 2 { "return result;" } else { "" };
        let body = format!(
            "{signature} {{\nstatic_assert(fineTimerStart==3&&idleTimerID==2);\nstruct Context {{ScintillaWin &d;TickReason reason;int millis,tolerance;WorkItems items;Sci::Position upTo;std::exception_ptr failure;}};Context context{{*this,{reason},{millis},{tolerance},{items},{up_to},{{}}}};\n{CALLBACK}\nconst bool result=notex_windows_runtime(&context,native,{kind},{parameter},{tolerance});\nif(context.failure)std::rethrow_exception(context.failure);\n{ret}\n}}"
        );
        source.replace_range(start..end, &body);
        ported.push_str(&body);
        ported.push('\n');
    }
    let start = source
        .find("void ScintillaWin::FineTickerStart(")
        .expect("runtime declarations");
    source.insert_str(start, DECLARATIONS);
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
    fs::write(output.join("notex_reference_windows_runtime.inc"), original)
        .expect("runtime reference");
    fs::write(output.join("notex_windows_runtime_adapter.inc"), ported).expect("runtime adapter");
}
const DECLARATIONS: &str = r#"
static_assert(SC_WORK_IDLE==5002&&TME_LEAVE==2&&HOVER_DEFAULT==0xffffffffu&&static_cast<int>(Element::List)==0&&static_cast<int>(Element::ListBack)==1&&static_cast<int>(Element::ListSelected)==2&&static_cast<int>(Element::ListSelectedBack)==3&&COLOR_WINDOWTEXT==8&&COLOR_WINDOW==5&&COLOR_HIGHLIGHTTEXT==14&&COLOR_HIGHLIGHT==13);
using NotexWindowsRuntimeCall=bool (*)(void *,int,size_t,size_t,size_t *) noexcept;
extern "C" bool notex_windows_runtime(void *,NotexWindowsRuntimeCall,int,ptrdiff_t,ptrdiff_t) noexcept;
"#;
const CALLBACK: &str = r#"
const auto native=[](void *opaque,int op,size_t a,size_t b,size_t *reply)noexcept{
 auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;
 try{auto &d=c.d;switch(op){
 case 0:d.FineTickerCancel(c.reason);break;
 case 1:*reply=d.SetCoalescableTimerFn!=nullptr;break;
 case 2:*reply=static_cast<size_t>(c.reason);break;
 case 3:*reply=d.SetCoalescableTimerFn(d.MainHWND(),a,c.millis,nullptr,c.tolerance);break;
 case 4:*reply=::SetTimer(d.MainHWND(),a,c.millis,nullptr);break;
 case 5:d.timers[static_cast<size_t>(c.reason)]=a;break;
 case 6:*reply=d.timers[static_cast<size_t>(c.reason)];break;
 case 7: ::KillTimer(d.MainHWND(),a);break;
 case 8:d.timers[static_cast<size_t>(c.reason)]=0;break;
 case 9:*reply=d.idler.state;break;
 case 10:*reply=::SetTimer(d.MainHWND(),idleTimerID,10,nullptr);break;
 case 11:d.idler.idlerID=reinterpret_cast<IdlerID>(a);break;
 case 12:*reply=reinterpret_cast<uptr_t>(d.idler.idlerID);break;
 case 14:d.idler.state=a!=0;break;
 case 15:d.Editor::QueueIdleWork(c.items,c.upTo);break;
 case 16:*reply=d.styleIdleInQueue;break;
 case 17:*reply=PostMessage(d.MainHWND(),SC_WORK_IDLE,0,0);break;
 case 18:d.styleIdleInQueue=a!=0;break;
 case 19:d.Editor::IdleWork();break;
 case 20:*reply=d.mouseDownCaptures;break;
 case 21: ::SetCapture(d.MainHWND());break;
 case 22: ::ReleaseCapture();break;
 case 23:d.capturedMouse=a!=0;break;
 case 24:*reply=d.trackedMouseLeave;break;
 case 25:{TRACKMOUSEEVENT event{};event.cbSize=sizeof(event);event.dwFlags=static_cast<DWORD>(a);event.hwndTrack=d.MainHWND();event.dwHoverTime=static_cast<DWORD>(b);TrackMouseEvent(&event);break;}
 case 26:d.trackedMouseLeave=a!=0;break;
 case 27:*reply=d.typingWithoutCursor!=0;break;
 case 28:*reply=d.cursorIsHidden;break;
 case 29: ::SetCursor({});break;
 case 30:d.cursorIsHidden=a!=0;break;
 case 31:*reply=d.vs.SetElementBase(static_cast<Element>(a),ColourFromSys(static_cast<int>(b)));break;
 case 32:d.Redraw();break;
 }return true;}catch(...){c.failure=std::current_exception();return false;}
};
"#;
