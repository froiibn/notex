use std::{fs,path::Path};
pub fn replace(source:&mut String,manifest:&Path,output:&Path){
 for name in ["editor_caret_view_ffi.h","editor_caret_view_callback.inc"]{let file=manifest.join("engine").join(name);println!("cargo:rerun-if-changed={}",file.display());fs::copy(file,output.join(format!("notex_{name}"))).unwrap();}
 let mut reference=String::new();let mut methods=String::new();
 for(signature,kind,input,start,previous,policies,range,returned)in[
  ("void Editor::MoveCaretInsideView(",0,"{ensureVisible}","nullptr","nullptr","nullptr","nullptr",""),
  ("void Editor::SetXYScroll(",1,"{newXY.xOffset,newXY.topLine}","nullptr","nullptr","nullptr","nullptr",""),
  ("void Editor::ScrollRange(",2,"{}","nullptr","nullptr","nullptr","&range",""),
  ("void Editor::EnsureCaretVisible(",3,"{useMargin,vert,horiz}","nullptr","nullptr","nullptr","nullptr",""),
  ("void Editor::ShowCaretAtCurrentPosition()",4,"{}","nullptr","nullptr","nullptr","nullptr",""),
  ("void Editor::DropCaret()",5,"{}","nullptr","nullptr","nullptr","nullptr",""),
  ("void Editor::CaretSetPeriod(",6,"{period}","nullptr","nullptr","nullptr","nullptr",""),
  ("void Editor::InvalidateCaret()",7,"{}","nullptr","nullptr","nullptr","nullptr",""),
  ("void Editor::MovedCaret(",8,"{ensureVisible}","&newPos","&previousPos","&policies","nullptr",""),
  ("SelectionPosition Editor::PositionUpOrDown(",9,"{spStart.Position(),spStart.VirtualSpace(),direction,lastX}","&spStart","nullptr","nullptr","nullptr","return SelectionPosition(result.a,result.b);"),
 ]{
  let start_offset=source.find(signature).expect("original caret/view method");let brace=start_offset+source[start_offset..].find('{').unwrap();let end=brace+source[brace..].find("\n}").unwrap()+2;
  reference.push_str(&source[start_offset..end]);reference.push('\n');
  let body=format!("\n const SelectionPosition*const notexStart={start};const SelectionPosition*const notexPrevious={previous};const CaretPolicies*const notexPolicies={policies};const SelectionRange*const notexRange={range};\n#include \"notex_editor_caret_view_callback.inc\"\n const NotexCaretViewValue input{input};NotexCaretViewValue result;notex_editor_caret_view(&context,{kind},&input,&result,callback);if(context.failure)std::rethrow_exception(context.failure);{returned}\n");
  let method=format!("{}{}\n}}\n",&source[start_offset..brace+1],body);source.replace_range(start_offset..end,&method);methods.push_str(&method);
 }
 fs::write(output.join("notex_reference_editor_caret_view.inc"),reference).unwrap();fs::write(output.join("notex_editor_caret_view_methods.inc"),methods).unwrap();
 let at=source.find("void Editor::MovedCaret(").unwrap();source.insert_str(at,"#include \"notex_editor_caret_view_ffi.h\"\n");source.insert_str(0,"#include <exception>\n");
}
