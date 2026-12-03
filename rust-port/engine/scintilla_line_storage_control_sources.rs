use std::{fs,path::{Path,PathBuf}};
fn remove(source:&mut String,signature:&str)->String{let first=source.find(signature).unwrap();let end=first+source[first..].find("\n}\n").unwrap()+2;let result=source[first..end].to_owned();source.replace_range(first..end,"");result}
pub fn prepare(manifest:&Path,output:&Path)->[PathBuf;2]{
 let mut markers=fs::read_to_string(manifest.join("engine/scintilla_line_markers.cxx")).unwrap().replace("\r\n","\n");
 let adapter=fs::read_to_string(manifest.join("engine/scintilla_line_storage_control_adapter.inc")).unwrap();
 let at=markers.find("constexpr MarkerOperations operations{").unwrap();markers.insert_str(at,&format!("{adapter}\n"));
 let replacements=[
 ("\t\treturn Edit(state, [&](MarkerStorage &slots) {\n\t\t\tif (!slots[line])\n\t\t\t\tslots[line] = std::make_unique<MarkerHandleSet>();\n\t\t\tslots[line]->CombineWith(slots[line + 1].get());\n\t\t\tslots[line + 1].reset();\n\t\t});","\t\treturn RunSlot(0,state,line);"),
 ("\t\treturn Edit(state, [&](MarkerStorage &slots) {\n\t\t\tif (!slots[line])\n\t\t\t\tslots[line] = std::make_unique<MarkerHandleSet>();\n\t\t\tslots[line]->InsertHandle(handle, marker);\n\t\t});","\t\treturn RunSlot(1,state,line,handle,marker);"),
 ("\t\treturn Edit(state, [&](MarkerStorage &slots) {\n\t\t\t*changed = slots[line]->RemoveNumber(number, all);\n\t\t\tif (slots[line]->Empty())\n\t\t\t\tslots[line].reset();\n\t\t});","\t\treturn RunSlot(2,state,line,0,number,all,changed);"),
 ("\t\treturn Edit(state, [&](MarkerStorage &slots) {\n\t\t\tslots[line]->RemoveHandle(handle);\n\t\t\tif (slots[line]->Empty())\n\t\t\t\tslots[line].reset();\n\t\t});","\t\treturn RunSlot(3,state,line,handle);")];
 let signatures=["bool Merge(void*state,Line line)","bool Insert(void*state,Line line,int handle,int marker)","bool RemoveNumber(void*state,Line line,int number,bool all,bool*changed)","bool RemoveHandle(void*state,Line line,int handle)"];
 let reference=replacements.iter().zip(signatures).map(|((old,_),signature)|format!("{signature}{{\n{old}\n}}\n")).collect::<String>();
 fs::write(output.join("notex_reference_marker_slot_control.inc"),reference).unwrap();
 fs::write(output.join("notex_marker_slot_control_methods.inc"),&adapter).unwrap();
 for(old,new)in replacements{assert!(markers.contains(old));markers=markers.replace(old,new);}
 let mut levels=fs::read_to_string(manifest.join("engine/scintilla_line_levels.cxx")).unwrap().replace("\r\n","\n");
 let mut reference=String::new();for signature in ["void LineLevels::RemoveLine(","Sci::Line LineLevels::GetFoldParent("]{reference.push_str(&remove(&mut levels,signature));reference.push('\n');}
 fs::write(output.join("notex_reference_before_line_level_control.inc"),reference).unwrap();
 let adapter=fs::read_to_string(manifest.join("engine/scintilla_line_level_control_adapter.inc")).unwrap();fs::write(output.join("notex_line_level_control_methods.inc"),&adapter).unwrap();let at=levels.rfind("\n}\n").unwrap();levels.insert_str(at,&adapter);levels.insert_str(0,"#include \"scintilla_ffi_exceptions.h\"\n");
 let paths=[output.join("notex_scintilla_line_markers.cxx"),output.join("notex_scintilla_line_levels.cxx")];for(path,source)in paths.iter().zip([markers,levels]){fs::write(path,source).unwrap();}paths
}
