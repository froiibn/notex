use std::{fs,path::Path};
pub fn replace(source:&mut String,manifest:&Path,output:&Path){
 let mut reference=String::new();
 for signature in [
  "const char *LexState::DescribeWordListSets()",
  "int LexState::GetIdentifier() const",
  "const char *LexState::GetName() const",
  "void *LexState::PrivateCall(int operation, void *pointer)",
  "const char *LexState::PropertyNames()",
  "TypeProperty LexState::PropertyType(const char *name)",
  "const char *LexState::DescribeProperty(const char *name)",
  "const char *LexState::PropGet(const char *key) const",
  "LineEndType LexState::LineEndTypesSupported()",
  "int LexState::AllocateSubStyles(int styleBase, int numberStyles)",
  "int LexState::SubStylesStart(int styleBase)",
  "int LexState::SubStylesLength(int styleBase)",
  "int LexState::StyleFromSubStyle(int subStyle)",
  "int LexState::PrimaryStyleFromStyle(int style)",
  "int LexState::DistanceToSecondaryStyles()",
  "const char *LexState::GetSubStyleBases()",
  "int LexState::NamedStyles()",
  "const char *LexState::NameOfStyle(int style)",
  "const char *LexState::TagsOfStyle(int style)",
  "const char *LexState::DescriptionOfStyle(int style)",
  "void LexState::SetWordList(int n, const char *wl)",
  "void LexState::PropSet(const char *key, const char *val)",
  "void LexState::SetIdentifiers(int style, const char *identifiers)",
  "void LexState::FreeSubStyles()",
  "int LexState::PropGetInt(const char *key, int defaultValue) const",
] {
  let first=source.find(signature).expect("LexState method");let end=first+source[first..].find("\n}\n").expect("LexState method end")+2;
  reference.push_str(&source[first..end]);reference.push('\n');source.replace_range(first..end,"");
 }
 fs::write(output.join("notex_reference_lex_state.inc"),reference).unwrap();
 let file=manifest.join("engine/lex_state_adapter.inc");println!("cargo:rerun-if-changed={}",file.display());let adapter=fs::read_to_string(file).unwrap();fs::write(output.join("notex_lex_state_adapter.inc"),&adapter).unwrap();source.push_str(&adapter);source.insert_str(0,"#include <exception>\n");
}
