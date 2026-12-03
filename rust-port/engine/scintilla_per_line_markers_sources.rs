use std::{fs,path::Path};
fn extract(source:&mut String,signature:&str)->String{let first=source.find(signature).unwrap_or_else(||panic!("per-line markers {signature}"));let end=first+source[first..].find("\n}\n").unwrap()+2;let result=source[first..end].to_owned();source.replace_range(first..end,"");result}
pub fn replace(source:&mut String,manifest:&Path,output:&Path){
 let mut reference=String::new();for signature in ["int MarkerHandleSet::MarkValue()","bool MarkerHandleSet::Contains(","MarkerHandleNumber const *MarkerHandleSet::GetMarkerHandleNumber(","void MarkerHandleSet::RemoveHandle(","bool MarkerHandleSet::RemoveNumber(","Sci::Line LineMarkers::LineFromHandle(","int LineMarkers::HandleFromLine(","int LineMarkers::NumberFromLine(","int LineMarkers::MarkValue(","Sci::Line LineMarkers::MarkerNext("]{reference.push_str(&extract(source,signature));reference.push('\n');}
 fs::write(output.join("notex_reference_per_line_markers.inc"),reference).unwrap();
 let adapter=fs::read_to_string(manifest.join("engine/scintilla_per_line_markers_adapter.inc")).unwrap();fs::write(output.join("notex_per_line_markers_adapter.inc"),&adapter).unwrap();source.push_str(&adapter);
 let header=fs::read_to_string(manifest.parent().unwrap().join("scintilla/src/PerLine.h")).unwrap().replace("\r\n","\n");let first=header.find("struct MarkerHandleNumber {").unwrap();let last=header.find("\nclass LineLevels ").unwrap();let classes=header[first..last].replace("class MarkerHandleSet {","struct MarkerHandleSet {").replace("class LineMarkers : public PerLine {","struct LineMarkers {").replace(" override","");
 fs::write(output.join("notex_per_line_marker_classes.inc"),classes).unwrap();
 let mut original=fs::read_to_string(manifest.parent().unwrap().join("scintilla/src/PerLine.cxx")).unwrap().replace("\r\n","\n");let mut typed=String::new();for signature in ["MarkerHandleSet::MarkerHandleSet()","bool MarkerHandleSet::Empty()","bool MarkerHandleSet::InsertHandle(","void MarkerHandleSet::CombineWith("]{typed.push_str(&extract(&mut original,signature));typed.push('\n');}
 fs::write(output.join("notex_per_line_marker_typed_methods.inc"),typed).unwrap();
}
