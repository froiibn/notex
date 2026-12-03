use std::{fs,path::Path};
pub fn replace(source:&mut String,manifest:&Path,output:&Path){
 for name in ["editor_surface_geometry_ffi.h","editor_surface_geometry_callback.inc"]{let file=manifest.join("engine").join(name);println!("cargo:rerun-if-changed={}",file.display());fs::copy(file,output.join(format!("notex_{name}"))).unwrap();}
 let mut reference=String::new();let mut methods=String::new();
 for(signature,kind,input,sid,selection,returned)in[
  ("std::unique_ptr<Surface> Editor::CreateMeasurementSurface()",0,"{}","nullptr","nullptr","return std::move(context.result);"),
  ("std::unique_ptr<Surface> Editor::CreateDrawingSurface(",1,"{technologyOpt.has_value(),static_cast<int>(technologyOpt.value_or(Technology::Default))}","sid","nullptr","return std::move(context.result);"),
  ("Sci::Line Editor::WrapCount(",2,"{line}","nullptr","nullptr","return result.a;"),
  ("Point Editor::LocationFromPosition(SelectionPosition",3,"{0,0,static_cast<int>(pe)}","nullptr","&pos","return Point(result.x,result.y);"),
  ("int Editor::XFromPosition(",4,"{}","nullptr","&sp","return static_cast<int>(result.a);"),
  ("SelectionPosition Editor::SPositionFromLocation(",5,"{(canReturnInvalid?1:0)|(charPosition?2:0)|(virtualSpace?4:0),0,0,0,pt.x,pt.y}","nullptr","nullptr","return SelectionPosition(result.a,result.b);"),
  ("SelectionPosition Editor::SPositionFromLineX(",6,"{lineDoc,x}","nullptr","nullptr","return SelectionPosition(result.a,result.b);"),
  ("Sci::Line Editor::LineFromLocation(",7,"{0,0,0,0,pt.x,pt.y}","nullptr","nullptr","return result.a;"),
  ("Sci::Line Editor::DisplayFromPosition(",8,"{pos}","nullptr","nullptr","return result.a;"),
  ("Range Editor::RangeDisplayLine(",9,"{lineVisible}","nullptr","nullptr","return Range(result.a,result.b);"),
  ("Sci::Position Editor::StartEndDisplayLine(",10,"{pos,start}","nullptr","nullptr","return result.a;"),
 ]{
  let start=source.find(signature).expect("original surface/geometry");let brace=start+source[start..].find('{').unwrap();let end=brace+source[brace..].find("\n}").unwrap()+2;
  reference.push_str(&source[start..end]);reference.push('\n');
  let body=format!("\n const SurfaceID notexSID={sid};const SelectionPosition*const notexSelection={selection};\n#include \"notex_editor_surface_geometry_callback.inc\"\n const NotexSurfaceGeometryValue input{input};NotexSurfaceGeometryValue result;notex_editor_surface_geometry(&context,{kind},&input,&result,callback);if(context.failure)std::rethrow_exception(context.failure);{returned}\n");
  let method=format!("{}{}\n}}\n",&source[start..brace+1],body);source.replace_range(start..end,&method);methods.push_str(&method);
 }
 fs::write(output.join("notex_reference_editor_surface_geometry.inc"),reference).unwrap();fs::write(output.join("notex_editor_surface_geometry_methods.inc"),methods).unwrap();
 let at=source.find("Point Editor::LocationFromPosition(SelectionPosition").unwrap();source.insert_str(at,"#include \"notex_editor_surface_geometry_ffi.h\"\n");source.insert_str(0,"#include <exception>\n");
}
