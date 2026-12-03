use std::{fs, path::Path};
pub fn postprocess(path: &Path, output: &Path) {
    let mut source = fs::read_to_string(path).expect("Windows source before scroll");
    replace(&mut source, output);
    fs::write(path, source).expect("Windows scroll source");
}
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, kind) in [
        (
            "void ScintillaWin::ChangeScrollPos(int barType, Sci::Position pos)",
            0,
        ),
        (
            "bool ScintillaWin::ChangeScrollRange(int nBar, int nMin, int nMax, UINT nPage) noexcept",
            1,
        ),
        (
            "bool ScintillaWin::ModifyScrollBars(Sci::Line nMax, Sci::Line nPage)",
            2,
        ),
        ("void ScintillaWin::ScrollMessage(WPARAM wParam)", 3),
        (
            "void ScintillaWin::HorizontalScrollMessage(WPARAM wParam)",
            4,
        ),
    ] {
        let start = source.find(signature).expect("Windows scroll method");
        let end = start
            + source[start..]
                .find("\n}\n")
                .expect("Windows scroll method end")
            + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        let bar = match kind {
            0 => "barType",
            1 => "nBar",
            4 => "SB_HORZ",
            _ => "SB_VERT",
        };
        let mask = match kind {
            0 => "SIF_POS",
            1 => "SIF_PAGE|SIF_RANGE",
            3 => "SIF_ALL",
            4 => "SIF_TRACKPOS",
            _ => "0",
        };
        let args = match kind {
            0 => "pos,0,0",
            1 => "nMin,nMax,nPage",
            2 => "nMax,nPage,0",
            _ => "static_cast<Sci::Position>(wParam),0,0",
        };
        let ret = if kind == 1 || kind == 2 {
            "return changed;"
        } else {
            ""
        };
        let body = format!(
            "{signature} {{\nstruct Context {{ScintillaWin &d;int bar;SCROLLINFO info;std::exception_ptr failure;}};\nContext context{{*this,{bar},{{sizeof(SCROLLINFO),{mask},0,0,0,0,0}},{{}}}};\n{CALLBACK}\nconst bool changed=notex_windows_scroll_control(&context,native,{kind},{args});\nif(context.failure)std::rethrow_exception(context.failure);\n{ret}\n}}"
        );
        source.replace_range(start..end, &body);
        ported.push_str(&body);
        ported.push('\n');
    }
    let start = source
        .find("void ScintillaWin::ChangeScrollPos(")
        .expect("Windows scroll declarations");
    source.insert_str(start, DECLARATIONS);
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
    fs::write(output.join("notex_reference_windows_scroll.inc"), original)
        .expect("Windows scroll reference");
    fs::write(output.join("notex_windows_scroll_adapter.inc"), ported)
        .expect("Windows scroll adapter");
}
const DECLARATIONS: &str = r#"
static_assert(SB_HORZ==0&&SB_VERT==1&&SB_LINEUP==0&&SB_LINEDOWN==1&&SB_PAGEUP==2&&SB_PAGEDOWN==3&&SB_THUMBPOSITION==4&&SB_THUMBTRACK==5&&SB_TOP==6&&SB_BOTTOM==7);
struct NotexWindowsScrollReply {Sci::Position value,a,b,c;double width;};
using NotexWindowsScrollCall=bool (*)(void *,int,int,Sci::Position,Sci::Position,Sci::Position,NotexWindowsScrollReply *) noexcept;
extern "C" bool notex_windows_scroll_control(void *,NotexWindowsScrollCall,int,Sci::Position,Sci::Position,Sci::Position) noexcept;
"#;
const CALLBACK: &str = r#"
const auto native=[](void *opaque,int op,int bar,Sci::Position a,Sci::Position b,Sci::Position v,NotexWindowsScrollReply *reply)noexcept{
 auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;
 try{auto &d=c.d;switch(op){
 case 0:reply->value=d.IsVisible();break;
 case 1:reply->value=d.GetScrollInfo(c.bar,&c.info);break;
 case 2:reply->value=c.info.nPos;break;
 case 3:d.DwellEnd(true);break;
 case 4:c.info.nPos=static_cast<int>(a);d.SetScrollInfo(c.bar,&c.info,TRUE);break;
 case 5:reply->a=c.info.nMin;reply->b=c.info.nMax;reply->c=c.info.nPage;break;
 case 6:c.info.nMin=static_cast<int>(a);c.info.nMax=static_cast<int>(b);c.info.nPage=static_cast<unsigned int>(v);d.SetScrollInfo(c.bar,&c.info,TRUE);break;
 case 7:reply->value=d.verticalScrollBarVisible;break;
 case 8:reply->value=d.ChangeScrollRange(bar,static_cast<int>(a),static_cast<int>(b),static_cast<unsigned int>(v));break;
 case 9:{const auto range=d.GetHorizontalScrollRange();reply->a=range.pageWidth;reply->b=range.documentWidth;break;}
 case 10:reply->value=d.scrollWidth;break;
 case 11:d.HorizontalScrollTo(static_cast<int>(a));break;
 case 12:reply->value=d.topLine;break;
 case 13:reply->value=d.LinesToScroll();break;
 case 14:reply->value=d.MaxScrollPos();break;
 case 15:d.ScrollTo(a);break;
 case 16:reply->value=d.xOffset;break;
 case 17:reply->width=d.GetTextRectangle().Width();break;
 case 18:d.HorizontalScrollToClamped(static_cast<int>(a));break;
 case 19:reply->value=c.info.nTrackPos;break;
 }return true;}catch(...){c.failure=std::current_exception();return false;}
};
"#;
