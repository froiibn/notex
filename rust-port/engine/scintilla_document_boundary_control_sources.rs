use std::{fs,path::Path};
pub fn replace(source:&mut String,manifest:&Path,output:&Path){
 let mut reference=String::new();
 for signature in ["void Document::StyleToAdjustingLineDuration(","void SCI_METHOD Document::ChangeLexerState(","void Document::SetViewState(","ViewStateShared Document::GetViewState("]{
 let first=source.find(signature).unwrap_or_else(||panic!("final document boundary {signature}"));let end=first+source[first..].find("\n}\n").unwrap()+2;reference.push_str(&source[first..end]);reference.push('\n');source.replace_range(first..end,"");}
 fs::write(output.join("notex_reference_document_boundary_control.inc"),reference).unwrap();
 let abi=r#"#ifndef NOTEX_DOCUMENT_BOUNDARY_CONTROL_ABI
#define NOTEX_DOCUMENT_BOUNDARY_CONTROL_ABI
#include <cstddef>
#include <cstdint>
struct NotexDocumentBoundaryRequest{intptr_t position,start,end,length;const void*state;bool found;double duration;};
extern "C" int notex_document_boundary_next(int,size_t*,NotexDocumentBoundaryRequest*)noexcept;
extern "C" intptr_t notex_document_lexer_change_length(intptr_t,intptr_t)noexcept;
#endif
"#;
 fs::write(output.join("notex_document_boundary_control_abi.h"),abi).unwrap();
 let adapter=fs::read_to_string(manifest.join("engine/scintilla_document_boundary_control_adapter.inc")).unwrap();
 fs::write(output.join("notex_document_boundary_control_adapter.inc"),&adapter).unwrap();source.push_str(&adapter);
}
