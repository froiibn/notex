use std::{fs,path::{Path,PathBuf}};
pub fn generate(input:&Path,manifest:&Path,out:&Path)->PathBuf{let mut source=fs::read_to_string(input).unwrap().replace("\r\n","\n");let original=source.clone();for file in["lexer_span_ffi.h","lexer_span_callback.inc","lexer_span_marks.inc","native_lexer_policy_ffi.h"]{let p=manifest.join("engine").join(file);println!("cargo:rerun-if-changed={}",p.display());fs::copy(p,out.join(format!("notex_{file}"))).unwrap();}
for(name,marker,kind,styler,text,styles,args,ret)in[
("json_read","notex_json_read(",0,"styler","text","styles","start,count,styleCount,0",""),
("registry_read","notex_registry_read(",0,"styler","text","styles","start,count,styleCount,0",""),
("toml_read","notex_toml_read(",0,"styler","text","nullptr","start,count,0,0",""),
("props_read","notex_props_read(",1,"styler","text","styles","start,count,0,0",""),
("powershell_read","notex_powershell_read(",2,"styler","text","styles","start,count,0,0",""),
("r_read","notex_r_read(",3,"styler","text","styles","start,count,0,0",""),
("batch_read","notex_batch_read(",4,"styler","text","nullptr","start,count,0,0",""),
("diff_read","notex_diff_read(",4,"styler","text","nullptr","start,count,0,0",""),
("make_read","notex_make_read(",4,"styler","text","nullptr","start,count,0,0",""),
("yaml_read","notex_yaml_read(",4,"styler","text","nullptr","start,count,0,0",""),
("html_range","notex_html_range(",5,"styler","reinterpret_cast<unsigned char*>(output)","nullptr","static_cast<size_t>(start),static_cast<size_t>(end),capacity,0","return static_cast<size_t>(result);"),
]{if range(&source,marker).is_some(){let body=body(kind,styler,text,styles,"nullptr","nullptr",args,ret);replace(&mut source,out,name,marker,&body);}}
for(name,marker,styler,mode,args)in[
("batch_colour","notex_batch_colour_to(","styler",0,"static_cast<size_t>(end),0,0,style"),
("props_colour","notex_props_colour_to(","styler",0,"static_cast<size_t>(end),0,0,style"),
("make_colour","notex_make_colour_to(","styler",0,"static_cast<size_t>(end),0,0,style"),
("inno_colour","notex_inno_colour(","styler",0,"static_cast<size_t>(end),0,0,style"),
("yaml_colour","notex_yaml_colour_to(","styler",0,"static_cast<size_t>(end),0,0,style"),
("bullant_colour","notex_bullant_paint(","accessor",0,"static_cast<size_t>(end),0,0,style"),
("lisp_colour","notex_lisp_paint(","accessor",0,"static_cast<size_t>(end),0,0,style"),
("plm_colour","notex_plm_paint(","accessor",0,"static_cast<size_t>(end),0,0,style"),
("crontab_colour","notex_crontab_style(","accessor",1,"static_cast<size_t>(end),0,1,style"),
("maxima_colour","notex_maxima_style(","accessor",1,"static_cast<size_t>(end),0,1,style"),
("rust_colour","notex_rust_colour(","accessor",2,"static_cast<size_t>(end),0,2,style"),
("cmake_colour","notex_cmake_colour_to(","styler",3,"static_cast<size_t>(end),0,3,style"),
("diff_colour","notex_diff_colour_to(","styler",3,"static_cast<size_t>(end),0,3,style"),
("gui4cli_colour","notex_gui4cli_paint(","accessor",4,"context->currentPos,static_cast<size_t>(offset),4,style"),
]{let _=mode;if range(&source,marker).is_some(){let body=body(6,styler,"nullptr","nullptr","nullptr","nullptr",args,"");replace(&mut source,out,name,marker,&body);}}
for(name,marker,kind,styler,args,ret)in[
("sml_white","notex_caml_white_end(",7,"accessor","static_cast<size_t>(end),0,SCE_CAML_WHITE,SCE_CAML_STRING","return static_cast<int>(result);"),
("cpp_character","notex_cpp_character(",8,"accessor","static_cast<size_t>(position),0,0,0","return static_cast<int>(result);"),
("batch_start","notex_batch_start(",10,"styler","position,0,0,0",""),
("plain_end","notex_plain_end(",13,"document","position,0,0,0","")]{if range(&source,marker).is_some(){let width=if kind==8{"width"}else{"nullptr"};let body=body(kind,styler,"nullptr","nullptr",width,"nullptr",args,ret);replace(&mut source,out,name,marker,&body);}}
if range(&source,"notex_sml_paint(").is_some(){let body=body(11,"accessor","nullptr","nullptr","nullptr","context","static_cast<size_t>(end),static_cast<size_t>(next),0,context->state","");replace(&mut source,out,"sml_paint","notex_sml_paint(",&body);}
if range(&source,"notex_search_result_mark_count(").is_some(){let body="\n#include \"notex_lexer_span_marks.inc\"\nconst auto result=notex_lexer_span(&context,9,static_cast<size_t>(line),SC_SEARCHRESULT_LINEBUFFERMAXLENGTH-1,0,0,callback);if(context.failure)std::rethrow_exception(context.failure);return result;\n";replace(&mut source,out,"search_marks","notex_search_result_mark_count(",body);}
if range(&source,"notex_rust_keyword(").is_some(){let body="\nconst auto lookup=+[](const void*opaque,int slot,const char*word)noexcept{return static_cast<const WordList*>(opaque)[slot].InList(word);};return notex_lexer_span_keyword(text,NUM_RUST_KEYWORD_LISTS,SCE_RUST_WORD,SCE_RUST_IDENTIFIER,words,lookup);\n";replace(&mut source,out,"rust_keyword","notex_rust_keyword(",body);}
if source==original{return input.to_path_buf();}source.insert_str(0,"#include \"notex_lexer_span_ffi.h\"\n");let generated=out.join(format!("notex_span_{}",input.file_name().unwrap().to_str().unwrap()));fs::write(&generated,source).unwrap();generated}
#[expect(clippy::too_many_arguments, reason = "Generated ABI call names are kept explicit to audit native pointer roles")]
fn body(kind:u32,styler:&str,text:&str,styles:&str,width:&str,context:&str,args:&str,ret:&str)->String{let change=if context=="nullptr"{"void(*notexChange)(void*,int)noexcept=nullptr;"}else{"auto notexChange=+[](void*cursor,int value)noexcept{static_cast<StyleContext*>(cursor)->ChangeState(value);};"};format!("\n auto*notexStyler={styler};unsigned char*notexText={text};unsigned char*notexStyles={styles};ptrdiff_t*notexWidth={width};void*notexContext={context};{change}\n#include \"notex_lexer_span_callback.inc\"\n const auto result=notex_lexer_span(&operation,{kind},{args},callback);if(operation.failure)std::rethrow_exception(operation.failure);{ret}\n")}
fn replace(source:&mut String,out:&Path,name:&str,marker:&str,body:&str){let(start,open,end)=range(source,marker).unwrap();fs::write(out.join(format!("notex_reference_lexer_span_{name}.inc")),&source[start..end+1]).unwrap();fs::write(out.join(format!("notex_lexer_span_{name}_body.inc")),body).unwrap();source.replace_range(open+1..end,body);}
fn range(source:&str,marker:&str)->Option<(usize,usize,usize)>{let at=source.find(marker)?;let start=source[..at].rfind('\n').map_or(0,|x|x+1);let open=at+source[at..].find('{')?;let mut end=open+1;let mut depth=1;let b=source.as_bytes();while depth>0{if b[end]==b'{'{depth+=1;}else if b[end]==b'}'{depth-=1;}end+=1;}Some((start,open,end-1))}
