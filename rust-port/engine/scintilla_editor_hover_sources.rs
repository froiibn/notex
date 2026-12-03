use std::{fs, path::Path};
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, kind) in [
        ("bool Editor::PointInSelMargin(Point pt) const", 0),
        (
            "Window::Cursor Editor::GetMarginCursor(Point pt) const noexcept",
            1,
        ),
        ("bool Editor::PointIsHotspot(Point pt)", 2),
        (
            "void Editor::SetHoverIndicatorPosition(Sci::Position position)",
            3,
        ),
        ("void Editor::SetHoverIndicatorPoint(Point pt)", 4),
        ("void Editor::ClearHotSpotRange()", 5),
        ("void Editor::SetHotSpotRange(Point pt)", 6),
    ] {
        let first = source.find(signature).unwrap();
        let last = first + source[first..].find("\n}\n").unwrap() + 2;
        original.push_str(&source[first..last]);
        original.push('\n');
        let me = if kind < 2 {
            "*const_cast<Editor *>(this)"
        } else {
            "*this"
        };
        let point = if matches!(kind, 3 | 5) {
            "Point{}"
        } else {
            "pt"
        };
        let parameter = if kind == 3 { "position" } else { "0" };
        let result = match kind {
            0 | 2 => "return result!=0;",
            1 => "return static_cast<Window::Cursor>(result);",
            _ => "",
        };
        let body = format!(
            "{signature}{{\nstruct Context{{Editor &d;Point point;Sci::Position position;ForwardRange next;std::vector<const IDecoration *>::const_iterator current,end;std::exception_ptr failure;}};Context context{{{me},{point},0,{{}},{{}},{{}},{{}}}};\n{CALLBACK}\nconst auto result=notex_editor_hover(&context,native,{kind},{parameter},context.point.x,context.point.y);if(context.failure)std::rethrow_exception(context.failure);{result}\n}}"
        );
        source.replace_range(first..last, &body);
        ported.push_str(&body);
        ported.push('\n');
    }
    let first = source.find("bool Editor::PointInSelMargin(").unwrap();
    source.insert_str(first, DECLARATIONS);
    fs::write(output.join("notex_reference_editor_hover.inc"), original).unwrap();
    fs::write(output.join("notex_editor_hover_adapter.inc"), ported).unwrap();
}
const DECLARATIONS: &str = r#"
struct NotexEditorHoverReply{ptrdiff_t value,first,second;double real[4];};
using NotexEditorHoverCall=bool (*)(void *,int,ptrdiff_t,ptrdiff_t,NotexEditorHoverReply *)noexcept;
extern "C" ptrdiff_t notex_editor_hover(void *,NotexEditorHoverCall,int,ptrdiff_t,double,double)noexcept;
static_assert(static_cast<int>(Window::Cursor::reverseArrow)==7&&Sci::invalidPosition==-1);
"#;
const CALLBACK: &str = r#"
const auto native=+[](void *opaque,int op,ptrdiff_t a,ptrdiff_t b,NotexEditorHoverReply *reply)noexcept{
 auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;try{auto &d=c.d;switch(op){
  case 0:reply->value=d.vs.fixedColumnWidth;break;case 1:{const auto r=d.GetClientRectangle();reply->real[0]=r.left;reply->real[1]=r.top;reply->real[2]=r.right;reply->real[3]=r.bottom;break;}
  case 2:reply->value=d.vs.fixedColumnWidth;reply->first=d.vs.textStart;reply->second=d.vs.leftMarginWidth;break;case 3:reply->real[0]=d.GetVisibleOriginInMain().y;break;
  case 4:reply->value=d.vs.ms.size();break;case 5:reply->value=d.vs.ms[a].width;reply->first=static_cast<int>(d.vs.ms[a].cursor);break;
  case 6:reply->value=d.PositionIsHotspot(a);break;case 7:c.position=d.PositionFromLocation(c.point,a!=0,true);reply->value=c.position;break;
  case 8:reply->value=d.vs.indicatorsDynamic;break;case 9:reply->value=d.hoverIndicatorPos;break;case 10:d.hoverIndicatorPos=a;break;
  case 11:{const auto &view=d.pdoc->decorations->View();c.current=view.begin();c.end=view.end();break;}
  case 12:reply->value=c.current!=c.end;break;case 13:reply->value=(*c.current)->Indicator();break;case 14:reply->value=d.vs.indicators[a].IsDynamic();break;
  case 15:reply->value=d.pdoc->decorations->ValueAt(static_cast<int>(a),b);break;case 16:++c.current;break;case 17:d.Redraw();break;
  case 18:d.SetHoverIndicatorPosition(a);break;case 19:reply->first=d.hotspot.First();reply->second=d.hotspot.Last();break;
  case 20:d.InvalidateRange(d.hotspot);break;case 21:d.hotspot={};break;
  case 22:{const ForwardRange next(d.pdoc->ExtendStyleRange(c.position,-1,d.hotspotSingleLine),d.pdoc->ExtendStyleRange(c.position,1,d.hotspotSingleLine));c.next=next;reply->first=next.First();reply->second=next.Last();break;}
  case 23:d.hotspot=c.next;break;
 }return true;}catch(...){c.failure=std::current_exception();return false;}
};
"#;
