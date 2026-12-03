use std::{fs,path::Path};
pub fn replace(source:&mut String,manifest:&Path,output:&Path){
 for name in ["editor_paint_ffi.h","editor_paint_callback.inc"]{let file=manifest.join("engine").join(name);println!("cargo:rerun-if-changed={}",file.display());fs::copy(file,output.join(format!("notex_{name}"))).unwrap();}
 let mut reference=String::new();let mut methods=String::new();
 for(signature,kind,input,surface,area,format,style,text,returns)in[
  ("void Editor::PaintSelMargin(",0,"{}","surfaceWindow","&rc","nullptr","0","nullptr",false),
  ("void Editor::RefreshPixMaps(",1,"{}","surfaceWindow","nullptr","nullptr","0","nullptr",false),
  ("void Editor::Paint(",2,"{}","surfaceWindow","&rcArea","nullptr","0","nullptr",false),
  ("Sci::Position Editor::FormatRange(",3,"{static_cast<ptrdiff_t>(iMessage),static_cast<ptrdiff_t>(wParam),lParam,static_cast<ptrdiff_t>(Message::FormatRange)}","nullptr","nullptr","PtrFromSPtr(lParam)","0","nullptr",true),
  ("long Editor::TextWidth(",4,"{}","nullptr","nullptr","nullptr","style","text",true),
  ("void Editor::SetVerticalScrollPos()",5,"{}","nullptr","nullptr","nullptr","0","nullptr",false),
  ("void Editor::ChangeScrollBars()",6,"{}","nullptr","nullptr","nullptr","0","nullptr",false),
  ("void Editor::ChangeSize()",7,"{}","nullptr","nullptr","nullptr","0","nullptr",false),
 ]{
  let start=source.find(signature).expect("original editor paint controller");let brace=start+source[start..].find('{').unwrap();let end=brace+source[brace..].find("\n}").unwrap()+2;
  reference.push_str(&source[start..end]);reference.push('\n');
  let returned=if returns{"return result;"}else{"static_cast<void>(result);"};
  let body=format!("\n Surface*const notexSurface={surface};const PRectangle*const notexArea={area};void*const notexFormat={format};const uptr_t notexStyle={style};const char*const notexText={text};\n#include \"notex_editor_paint_callback.inc\"\n const NotexPaintValue input{input};const auto result=notex_editor_paint(&context,{kind},&input,callback);if(context.failure)std::rethrow_exception(context.failure);{returned}\n");
  let method=format!("{}{}\n}}\n",&source[start..brace+1],body);source.replace_range(start..end,&method);methods.push_str(&method);
 }
 fs::write(output.join("notex_reference_editor_paint.inc"),reference).unwrap();fs::write(output.join("notex_editor_paint_methods.inc"),methods).unwrap();
 let at=source.find("void Editor::PaintSelMargin(").unwrap();source.insert_str(at,"#include \"notex_editor_paint_ffi.h\"\n");source.insert_str(0,"#include <exception>\n");
}
