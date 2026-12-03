use std::{fs,path::Path};
pub fn replace(source:&mut String,manifest:&Path,output:&Path){
 let mut reference=String::new();for signature in ["void LineLevels::InsertLine(","void LineLevels::InsertLines(","void LineLevels::ExpandLevels(","int LineLevels::SetLevel(","int LineLevels::GetLevel(","Scintilla::FoldLevel LineLevels::GetFoldLevel(","void LineState::InsertLine(","void LineState::InsertLines(","void LineState::RemoveLine(","int LineState::SetLineState(","int LineState::GetLineState("]{
 let first=source.find(signature).unwrap_or_else(||panic!("per-line int {signature}"));let end=first+source[first..].find("\n}\n").unwrap()+2;reference.push_str(&source[first..end]);reference.push('\n');source.replace_range(first..end,"");}
 fs::write(output.join("notex_reference_per_line_int_control.inc"),reference).unwrap();
 let adapter=fs::read_to_string(manifest.join("engine/scintilla_per_line_int_control_adapter.inc")).unwrap();fs::write(output.join("notex_per_line_int_control_adapter.inc"),&adapter).unwrap();source.push_str(&adapter);
}
