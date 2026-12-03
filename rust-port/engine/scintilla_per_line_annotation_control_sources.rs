use std::{fs,path::Path};
pub fn replace(source:&mut String,manifest:&Path,output:&Path){
 let mut reference=String::new();for signature in ["bool LineAnnotation::Empty()","void LineAnnotation::InsertLine(","void LineAnnotation::InsertLines(","void LineAnnotation::RemoveLine(","bool LineAnnotation::MultipleStyles(","int LineAnnotation::Style(","const char *LineAnnotation::Text(","const unsigned char *LineAnnotation::Styles(","int LineAnnotation::Length(","int LineAnnotation::Lines("]{
 let first=source.find(signature).unwrap_or_else(||panic!("per-line annotation {signature}"));let end=first+source[first..].find("\n}\n").unwrap()+2;reference.push_str(&source[first..end]);reference.push('\n');source.replace_range(first..end,"");}
 fs::write(output.join("notex_reference_per_line_annotation_control.inc"),reference).unwrap();
 let adapter=fs::read_to_string(manifest.join("engine/scintilla_per_line_annotation_control_adapter.inc")).unwrap();fs::write(output.join("notex_per_line_annotation_control_adapter.inc"),&adapter).unwrap();source.push_str(&adapter);
}
