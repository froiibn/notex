use std::{fs,path::Path};
pub fn replace(source:&mut String,manifest:&Path,output:&Path){
 for name in ["editor_viewport_ffi.h","editor_viewport_callback.inc"]{let path=manifest.join("engine").join(name);println!("cargo:rerun-if-changed={}",path.display());fs::copy(path,output.join(format!("notex_{name}"))).unwrap();}
 let mut reference=String::new();let mut methods=String::new();
 for (signature,kind,input,result)in [
  ("void Editor::InvalidateStyleData()",0,"{}",""),
  ("void Editor::InvalidateStyleRedraw()",1,"{}",""),
  ("void Editor::RefreshStyleData()",2,"{}",""),
  ("PointDocument Editor::DocumentPointFromView(",3,"{0,0,ptView.x,ptView.y}","return PointDocument(Point(result.x,result.y));"),
  ("Sci::Line Editor::TopLineOfMain()",4,"{}","return result.a;"),
  ("Point Editor::ClientSize()",5,"{}","return Point(result.x,result.y);"),
  ("PRectangle Editor::GetTextRectangle()",6,"{}","return result.rect;"),
  ("Sci::Line Editor::LinesOnScreen()",7,"{}","return result.a;"),
  ("Sci::Line Editor::LinesToScroll()",8,"{}","return result.a;"),
  ("Sci::Line Editor::MaxScrollPos()",9,"{}","return result.a;"),
  ("void Editor::SetTopLine(",10,"{topLineNew}",""),
  ("bool Editor::AbandonPaint()",11,"{}","return result.a!=0;"),
  ("void Editor::RedrawRect(",12,"{0,0,0,0,rc}",""),
  ("void Editor::Redraw()",13,"{}",""),
  ("void Editor::RedrawSelMargin(",14,"{line,allAfter}",""),
  ("PRectangle Editor::RectangleFromRange(",15,"{r.First(),r.Last(),static_cast<double>(overlap)}","return result.rect;"),
  ("void Editor::InvalidateRange(Sci::Position",16,"{start,end}",""),
  ("Point Editor::GetVisibleOriginInMain()",17,"{}","return Point(result.x,result.y);"),
 ]{
  let start=source.find(signature).expect("original editor viewport method");
  let brace=start+source[start..].find('{').unwrap();
  let end=brace+source[brace..].find("\n}").unwrap()+2;
  reference.push_str(&source[start..end]);reference.push('\n');
  let body=format!("\n#include \"notex_editor_viewport_callback.inc\"\n const NotexViewportValue input{input};NotexViewportValue result;notex_editor_viewport(&context,{kind},&input,&result,callback);if(context.failure)std::rethrow_exception(context.failure);{result}\n");
  let method=format!("{}{}\n}}\n",&source[start..brace+1],body);methods.push_str(&method);
  source.replace_range(start..end,&method);
 }
 fs::write(output.join("notex_reference_editor_viewport.inc"),reference).unwrap();
 fs::write(output.join("notex_editor_viewport_methods.inc"),methods).unwrap();
 let at=source.find("void Editor::InvalidateStyleData()").unwrap();source.insert_str(at,"#include \"notex_editor_viewport_ffi.h\"\n");
}
