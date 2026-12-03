use std::{fs,path::{Path,PathBuf}};
pub fn generate(input:&Path,manifest:&Path,out:&Path)->PathBuf{let mut source=fs::read_to_string(input).unwrap().replace("\r\n","\n");let old=source.clone();
for file in ["lexer_front_helpers_ffi.h","lexer_front_helpers_callback.inc"]{let path=manifest.join("engine").join(file);println!("cargo:rerun-if-changed={}",path.display());fs::copy(path,out.join(format!("notex_{file}"))).unwrap();}
for(name,marker,body)in[
("eiffel_indent","int notex_eiffel_indent(",r#"int flags=0;return accessor->IndentAmount(line,&flags,[](Accessor&document,Sci_Position position,Sci_Position length){auto*notexDocument=&document;
#include "notex_lexer_front_helpers_callback.inc"
const auto result=notex_lexer_front_comment(&operation,0,position,length,callback);if(operation.failure)std::rethrow_exception(operation.failure);return result;});"#),
("yaml_comment","int notex_yaml_comment(",r#"auto*notexDocument=styler;
#include "notex_lexer_front_helpers_callback.inc"
const auto result=notex_lexer_front_comment(&operation,1,line,0,callback);if(operation.failure)std::rethrow_exception(operation.failure);return result;"#),
("metapost_word","bool notex_metapost_word(",r#"const auto lookup=+[](const void*opaque,int slot,const char*word)noexcept{return static_cast<WordList*const*>(opaque)[slot]->InList(word);};return notex_lexer_front_metapost(words,index,KEYWORDSET_MAX,reinterpret_cast<const char*>(token),lookup);"#),
]{if let Some((start,open,end))=range(&source,marker){fs::write(out.join(format!("notex_reference_lexer_front_helper_{name}.inc")),&source[start..=end]).unwrap();fs::write(out.join(format!("notex_lexer_front_helper_{name}_body.inc")),body).unwrap();source.replace_range(open+1..end,&format!("\n{body}\n"));}}
let old_expression="accessor.GetPropertyInt(\"lexer.metapost.comment.process\", 0) == 1";
if source.contains(old_expression){let(_,open,end)=range(&source,"void LexMetapost(").unwrap();let original_body=source[open+1..end].to_owned();let new_body=original_body.replace(old_expression,"notex_lexer_front_property_one(accessor.GetPropertyInt(\"lexer.metapost.comment.process\",0))");fs::write(out.join("notex_reference_lexer_front_helper_metapost_entry.inc"),format!("void HelperEntry(Sci_PositionU start,Sci_Position length,int,WordList*words[],Accessor&accessor){{{original_body}}}")).unwrap();fs::write(out.join("notex_lexer_front_helper_metapost_entry.inc"),format!("void HelperEntry(Sci_PositionU start,Sci_Position length,int,WordList*words[],Accessor&accessor){{{new_body}}}")).unwrap();source.replace_range(open+1..end,&new_body);}
if source==old{return input.to_path_buf();}source.insert_str(0,"#include <exception>\n#include \"notex_lexer_front_helpers_ffi.h\"\n");let path=out.join(format!("notex_front_helpers_{}",input.file_name().unwrap().to_str().unwrap()));fs::write(&path,source).unwrap();path}
fn range(source:&str,marker:&str)->Option<(usize,usize,usize)>{let start=source.find(marker)?;let open=start+source[start..].find('{')?;let mut depth=1;let mut end=open+1;while depth>0{if source.as_bytes()[end]==b'{'{depth+=1}else if source.as_bytes()[end]==b'}'{depth-=1}end+=1;}Some((start,open,end-1))}
