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
        ("bool ScintillaWin::HasCaretSizeChanged() const noexcept", 0),
        ("BOOL ScintillaWin::CreateSystemCaret()", 1),
        ("BOOL ScintillaWin::DestroySystemCaret() noexcept", 2),
        ("void ScintillaWin::UpdateSystemCaret()", 3),
        (
            "void ScintillaWin::ScrollText(Sci::Line /* linesToMove */)",
            4,
        ),
    ] {
        let first = source.find(signature).unwrap();
        let last = first + source[first..].find("\n}\n").unwrap() + 2;
        original.push_str(&source[first..last]);
        original.push('\n');
        let me = if kind == 0 {
            "*const_cast<ScintillaWin *>(this)"
        } else {
            "*this"
        };
        let result = if kind < 3 { "return result;" } else { "" };
        let body = format!(
            "{signature}{{\nstruct Context{{ScintillaWin &d;std::vector<BYTE> bits;std::exception_ptr failure;}};Context context{{{me},{{}},{{}}}};\n{CALLBACK}\nconst int result=notex_windows_caret(&context,native,{kind});if(context.failure)std::rethrow_exception(context.failure);{result}\n}}"
        );
        source.replace_range(first..last, &body);
        ported.push_str(&body);
        ported.push('\n');
    }
    let at = source.find("void ScintillaWin::ScrollText(").unwrap();
    source.insert_str(at, DECLARATIONS);
    fs::write(output.join("notex_reference_windows_caret.inc"), original).unwrap();
    fs::write(output.join("notex_windows_caret_adapter.inc"), ported).unwrap();
}
const DECLARATIONS: &str = r#"
struct NotexWindowsCaretReply{ptrdiff_t value;double x,y;};
using NotexWindowsCaretCall=bool (*)(void *,int,ptrdiff_t,ptrdiff_t,NotexWindowsCaretReply *)noexcept;
extern "C" int notex_windows_caret(void *,NotexWindowsCaretCall,int)noexcept;
static_assert(static_cast<int>(Technology::Default)==0);
"#;
const CALLBACK: &str = r#"
const auto native=+[](void *opaque,int op,ptrdiff_t a,ptrdiff_t b,NotexWindowsCaretReply *reply)noexcept{
 auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;try{auto &d=c.d;switch(op){
 case 0:reply->value=d.vs.caret.width;break;case 1:reply->value=d.sysCaretWidth;break;case 2:reply->value=d.vs.lineHeight;break;case 3:reply->value=d.sysCaretHeight;break;
 case 4:d.sysCaretWidth=static_cast<int>(a);break;case 5:d.sysCaretHeight=static_cast<int>(a);break;
 case 6:{std::vector<BYTE> allocated(static_cast<size_t>(a));c.bits=std::move(allocated);break;}
 case 7:reply->value=reinterpret_cast<ptrdiff_t>(::CreateBitmap(d.sysCaretWidth,d.sysCaretHeight,1,1,c.bits.data()));break;
 case 8:d.sysCaretBitmap=reinterpret_cast<HBITMAP>(a);break;
 case 9:reply->value=::CreateCaret(d.MainHWND(),d.sysCaretBitmap,d.sysCaretWidth,d.sysCaretHeight);break;
 case 10:reply->value=static_cast<int>(d.technology);break;case 11: ::ShowCaret(d.MainHWND());break;
 case 12: ::HideCaret(d.MainHWND());break;case 13:reply->value=::DestroyCaret();break;
 case 14:reply->value=d.sysCaretBitmap!=nullptr;break;case 15: ::DeleteObject(d.sysCaretBitmap);break;
 case 16:reply->value=d.hasFocus;break;case 17:reply->value=d.pdoc->TentativeActive();break;
 case 18:reply->value=d.HasCaretSizeChanged();break;case 19:d.DestroySystemCaret();break;case 20:d.CreateSystemCaret();break;
 case 21:{const Point point=d.PointMainCaret();reply->x=point.x;reply->y=point.y;break;}
 case 22: ::SetCaretPos(static_cast<int>(a),static_cast<int>(b));break;
 case 23:d.Redraw();break;case 24:d.UpdateSystemCaret();break;
 }return true;}catch(...){c.failure=std::current_exception();return false;}
};
"#;
