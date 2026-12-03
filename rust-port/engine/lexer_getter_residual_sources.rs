use std::{fs,path::{Path,PathBuf}};
pub fn generate(input:&Path,manifest:&Path,out:&Path)->PathBuf{
 let name=input.file_name().unwrap().to_str().unwrap();let mut source=fs::read_to_string(input).unwrap().replace("\r\n","\n");let original=source.clone();
 let family=["pb","po","python","vb","edifact","verilog","visualprolog","x12"].into_iter().find(|f|name.ends_with(&format!("{f}_lexer.cxx"))||name.ends_with(&format!("{f}_lexer_bridge.cxx")));
 let Some(family)=family else{return input.to_path_buf()};
 match family{
 "pb"=>replace(&mut source,out,"pb_range","bool Valid(","size_t stage=0;ptrdiff_t reply=0;int operation;while((operation=notex_lexer_getter_range_next(&stage,start,length,reply))==2)reply=source.Length();return operation==1;"),
 "po"=>replace(&mut source,out,"po_range","bool IsValidRange(","return notex_lexer_adapter_valid_range(start,length,documentLength,true);"),
 "python"=>{
  replace(&mut source,out,"python_range","bool ValidRange(","return notex_lexer_adapter_valid_range(start,length,static_cast<Sci_PositionU>(size),true);");
  replace(&mut source,out,"python_comment","bool IsComment(","size_t stage=0;int reply=0,operation;while((operation=notex_lexer_getter_comment_next(&stage,length,reply,1))==2)reply=accessor[position];return operation==1;");
 },
 "vb"=>replace(&mut source,out,"vb_comment","int notex_vb_indent(","int flags=0;return accessor->IndentAmount(line,&flags,[](Accessor&styler,Sci_Position pos,Sci_Position length){size_t stage=0;int reply=0,operation;while((operation=notex_lexer_getter_comment_next(&stage,length,reply,0))==2)reply=styler[pos];return operation==1;});"),
 "edifact"=>{
  replace(&mut source,out,"edifact_describe","DescribeProperty(","constexpr const char*descriptions[]={nullptr,\"Whether to apply folding to document or not\",\"Whether to apply UN* highlighting to all UN segments, or just to UNH\"};return descriptions[notex_lexer_getter_property(name,reinterpret_cast<const unsigned char*>(highlight.data()),highlight.size())];");
  replace(&mut source,out,"edifact_get","PropertyGet(","const auto kind=notex_lexer_getter_property(name,reinterpret_cast<const unsigned char*>(highlight.data()),highlight.size());switch(notex_lexer_getter_value(kind,fold,highlightAllUN)){case 0:propertyValue.clear();break;case 1:propertyValue=\"1\";break;case 2:propertyValue=\"0\";break;}return propertyValue.c_str();");
 },
 "verilog"=>{
  replace(&mut source,out,"verilog_substyle","StyleFromSubStyle(","return notex_lexer_getter_substyle(subStyles.BaseStyle(MaskActive(subStyle)),subStyle,activeFlag);");
  replace(&mut source,out,"verilog_mask","static int MaskActive(","return notex_lexer_getter_mask(style,activeFlag);");
 },
 "visualprolog"=>{
  replace(&mut source,out,"visualprolog_class","LexicalClass getLexicalClass(","const auto read=+[](const void*opaque,size_t index)noexcept{return static_cast<const LexicalClass*>(opaque)[index].value;};const auto index=notex_lexer_getter_class(lexicalClasses,std::size(lexicalClasses),style,read);if(index==static_cast<size_t>(-1))return {style,\"\",\"unused\",\"\"};return lexicalClasses[index];");
  replace(&mut source,out,"visualprolog_named","NamedStyles(","const auto read=+[](const void*opaque,size_t index)noexcept{return static_cast<const LexicalClass*>(opaque)[index].value;};return notex_lexer_getter_named(lexicalClasses,std::size(lexicalClasses),read);");
 },
 "x12"=>replace(&mut source,out,"x12_describe","DescribeProperty(","constexpr const char*descriptions[]={\"\",\"Whether to apply folding to document or not\"};return descriptions[notex_lexer_getter_property(name,nullptr,0)];"),
 _=>unreachable!(),
 }
 assert!(source!=original,"review missing lexer getter {family}");
 let header=manifest.join("engine/lexer_getter_residual_ffi.h");println!("cargo:rerun-if-changed={}",header.display());fs::copy(header,out.join("notex_lexer_getter_residual_ffi.h")).unwrap();
 source.insert_str(0,"#include <iterator>\n#include \"notex_lexer_getter_residual_ffi.h\"\n#include \"notex_native_lexer_policy_ffi.h\"\n");let path=out.join(format!("notex_getters_{name}"));fs::write(&path,source).unwrap();path
}
fn replace(source:&mut String,out:&Path,name:&str,marker:&str,body:&str){
 let at=source.find(marker).unwrap_or_else(||panic!("lexer getter {name}"));let start=source[..at].rfind('\n').map_or(0,|p|p+1);let open=at+source[at..].find('{').unwrap();let end=matching(source,open);
 let original=source[start..end+1].replace(" override","");fs::write(out.join(format!("notex_reference_lexer_getter_{name}.inc")),original).unwrap();
 source.replace_range(open+1..end,body);let end=open+1+body.len();fs::write(out.join(format!("notex_lexer_getter_{name}.inc")),source[start..end+1].replace(" override","")).unwrap();
}
fn matching(source:&str,open:usize)->usize{let mut depth=1;let mut end=open+1;while depth>0{match source.as_bytes()[end]{b'{'=>depth+=1,b'}'=>depth-=1,_=>{}}end+=1;}end-1}
