use std::{fs,path::{Path,PathBuf}};
#[derive(Clone,Debug)]struct Method{start:usize,open:usize,end:usize,name:String,head:String,body:String}
fn methods(source:&str)->Vec<Method>{let mut result=Vec::new();for name in["WordListSet","PropertySet"]{let marker=format!("{name}(");let mut from=0;while let Some(found)=source[from..].find(&marker){let at=from+found;from=at+marker.len();if at>0&&(source.as_bytes()[at-1]==b'.'||source.as_bytes()[at-1].is_ascii_alphanumeric()||source.as_bytes()[at-1]==b'_'){continue;}let start=source[..at].rfind('\n').map_or(0,|p|p+1);let mut depth=1;let mut close=at+marker.len();while depth>0&&close<source.len(){match source.as_bytes()[close]{b'('=>depth+=1,b')'=>depth-=1,_=>{}}close+=1;}if depth!=0{continue;}let Some(after)=source[close..].find(['{',';'])else{continue};let open=close+after;if source.as_bytes()[open]!=b'{'{continue;}let mut depth=1;let mut end=open+1;while depth>0&&end<source.len(){match source.as_bytes()[end]{b'{'=>depth+=1,b'}'=>depth-=1,_=>{}}end+=1;}if depth!=0{continue;}let head=source[start..open].to_owned();let body=source[open+1..end-1].to_owned();if head.contains("LexerCPP::")||body.contains("notex_derived_lexer_"){continue;}result.push(Method{start,open,end,name:name.to_owned(),head,body});from=end;}}result.sort_by_key(|m|m.start);result}
fn clean(source:&str)->String{let mut out=String::new();let bytes=source.as_bytes();let mut at=0;while at<bytes.len(){if bytes[at..].starts_with(b"/*")&& let Some(end)=source[at+2..].find("*/"){at+=end+4;continue;}
if bytes[at..].starts_with(b"//"){if let Some(end)=source[at..].find('\n'){at+=end;continue;}break;}out.push(bytes[at]as char);at+=1;}out}
fn parameter(head:&str,name:&str,index:usize)->String{let marker=format!("{name}(");let start=head.find(&marker).unwrap()+marker.len();let params=&head[start..head.rfind(')').unwrap()];let part=params.split(',').nth(index).unwrap().trim();part.split(|c:char|!c.is_ascii_alphanumeric()&&c!='_').rfind(|s|!s.is_empty()).unwrap_or("").to_owned()}
fn word_body(method:&Method)->String{
 let body=clean(&method.body);let flat=body.split_whitespace().collect::<String>();let index=parameter(&method.head,"WordListSet",0);let value=parameter(&method.head,"WordListSet",1);let abridged=body.contains("WordListAbridged");let candidate=body.contains("wlNew")||body.contains("WordList updated;");let clear=body.contains(".Clear()");let hook=body.contains("notex_verilog_definitions");let mode=if clear{2}else if abridged{4}else if hook{3}else if candidate{1}else{0};let lowered=flat.contains("Set(wl,true)")||flat.contains("Set(wordList,true)");let list_type=if abridged{"WordListAbridged"}else{"WordList"};
 let mut slots=Vec::new();for case in body.split("case ").skip(1){let Some(colon)=case.find(':')else{continue};let Ok(key)=case[..colon].trim().parse::<i32>()else{continue};let section=case[colon+1..].split("case ").next().unwrap();let Some(address)=section.find('&')else{continue};let end=address+1+section[address+1..].find(';').unwrap();let field=section[address+1..end].trim().to_owned();let lower=lowered||section.contains("lowerCase = true");slots.push((key,field,lower));}
 let (storage,select,table,count,mode)=if !slots.is_empty(){let pointers=slots.iter().map(|(_,name,_)|format!("&{name}")).collect::<Vec<_>>().join(",");let table=slots.iter().map(|(key,_,lower)|format!("{{{key},{}}}",u32::from(*lower))).collect::<Vec<_>>().join(",");(format!("NotexList*const lists[]={{{pointers}}};constexpr NotexDerivedLexerSlot slots[]={{{table}}};"),"lists[slot]".to_owned(),"slots".to_owned(),"std::size(slots)".to_owned(),mode)}else{
  let array=if body.contains("keywords[n]"){"keywords"}else if body.contains("words["){"words"}else if body.contains("directives.Set("){"directives"}else{panic!("unrecognized derived word setter {}",method.head)};
  if array=="directives"{("NotexList*const lists[]={&directives};".to_owned(),"lists[slot]".to_owned(),"nullptr".to_owned(),"1".to_owned(),mode)}else{(String::new(),format!("&{array}[slot]"),"nullptr".to_owned(),format!("std::size({array})"),mode|if lowered{256}else{0})}
 };
 let extra=if abridged{"case 6:state.selected->kwAbridged=*value!=0;break;case 7:state.selected->kwHasSection=*value!=0;break;"}else if hook{"case 8:notex_verilog_definitions(state.hook,state.text);break;"}else{""};let hook_field=if hook{"void*hook;"}else{""};let hook_init=if hook{",rustState"}else{""};let comparison="*state.selected!=*state.candidate";
 format!(r#"
 using NotexList={list_type};{storage}
 const auto select=[&](size_t slot)->NotexList*{{return {select};}};
 struct Context{{decltype(select)&select;const char*text;{hook_field}NotexList*selected=nullptr;std::optional<NotexList>candidate;std::exception_ptr failure;}}context{{select,{value}{hook_init}}};
 const auto callback=+[](void*opaque,unsigned operation,intptr_t*value)noexcept{{auto&state=*static_cast<Context*>(opaque);try{{switch(operation){{case 0:state.selected=state.select(static_cast<size_t>(*value));break;case 1:*value=state.selected->Set(state.text,*value!=0);break;case 2:state.candidate.emplace();break;case 3:*value=state.candidate->Set(state.text);break;case 4:*value={comparison};break;case 5:state.selected->Clear();break;{extra}}}return true;}}catch(...){{state.failure=std::current_exception();return false;}}}};
 const auto result=notex_derived_lexer_words(&context,{mode},{index},{table},{count},{value},callback);if(context.failure)std::rethrow_exception(context.failure);return static_cast<Sci_Position>(result);
"#)
}
fn property_body(method:&Method)->String{let body=clean(&method.body);if body.trim()=="return -1;"{return "return static_cast<Sci_Position>(notex_derived_lexer_property(nullptr,2,nullptr,nullptr,+[](void*,unsigned,intptr_t*)noexcept{return false;}));".to_owned();}
 let key=parameter(&method.head,"PropertySet",0);let value=parameter(&method.head,"PropertySet",1);
 if body.contains("highlightAllUN")||body.contains("std::string_view(key)"){let extra=if body.contains("highlightAllUN"){"case 1:state.owner->highlightAllUN=*value!=0;break;"}else{""};let mode=if body.contains("highlightAllUN"){3}else{4};return format!(r#"
 auto*const notexOwner=this;struct Context{{decltype(notexOwner)owner;}}context{{this}};const auto callback=+[](void*opaque,unsigned operation,intptr_t*value)noexcept{{auto&state=*static_cast<Context*>(opaque);switch(operation){{case 0:state.owner->fold=*value!=0;break;{extra}}}return true;}};
 return static_cast<Sci_Position>(notex_derived_lexer_property(&context,{mode},{key},{value},callback));
"#);}
 let at=body.find(".PropertySet(").expect("derived option PropertySet call");let prefix=&body[..at];let receiver=prefix.split(|c:char|!c.is_ascii_alphanumeric()&&c!='_').rfind(|s|!s.is_empty()).unwrap();let mode=if body.split_whitespace().collect::<String>()==format!("return{receiver}.PropertySet(&options,{key},{value});"){1}else{0};
 format!(r#"
 const auto setter=[&](){{return {receiver}.PropertySet(&options,{key},{value});}};struct Context{{decltype(setter)&setter;std::exception_ptr failure;}}context{{setter}};
 const auto callback=+[](void*opaque,unsigned,intptr_t*value)noexcept{{auto&state=*static_cast<Context*>(opaque);try{{*value=state.setter();return true;}}catch(...){{state.failure=std::current_exception();return false;}}}};
 const auto result=notex_derived_lexer_property(&context,{mode},{key},{value},callback);if(context.failure)std::rethrow_exception(context.failure);return static_cast<Sci_Position>(result);
"#)
}
pub fn generate(input:&Path,manifest:&Path,output:&Path)->PathBuf{
 let mut source=fs::read_to_string(input).unwrap().replace("\r\n","\n");let found=methods(&source);if found.is_empty(){return input.to_path_buf();}let ffi=manifest.join("engine/lexer_derived_properties_ffi.h");println!("cargo:rerun-if-changed={}",ffi.display());fs::copy(ffi,output.join("notex_derived_lexer_properties_ffi.h")).unwrap();let basename=input.file_name().unwrap().to_string_lossy().into_owned();
 for(index,method)in found.iter().enumerate().rev(){let body=if method.name=="WordListSet"{word_body(method)}else{property_body(method)};fs::write(output.join(format!("notex_reference_derived_{basename}_{index}.inc")),&source[method.start..method.end]).unwrap();fs::write(output.join(format!("notex_derived_{basename}_{index}_body.inc")),&body).unwrap();source.replace_range(method.open+1..method.end-1,&body);}
 source.insert_str(0,"#include \"notex_derived_lexer_properties_ffi.h\"\n#include <optional>\n#include <exception>\n#include <iterator>\n");let generated=output.join(format!("notex_properties_{basename}"));fs::write(&generated,source).unwrap();generated
}
fn array_length(source:&str,name:&str)->usize{
 for line in source.lines(){if !line.contains("WordList"){continue;}let marker=format!("{name}[");if let Some(start)=line.find(&marker){let rest=&line[start+marker.len()..];let value=rest[..rest.find(']').unwrap()].trim();if let Ok(count)=value.parse(){return count;}for definition in source.lines(){if let Some(at)=definition.find(value){let rest=&definition[at+value.len()..];if let Some(equal)=rest.find('='){let digits=rest[equal+1..].trim().chars().take_while(|c|c.is_ascii_digit()).collect::<String>();if !digits.is_empty(){return digits.parse().unwrap();}}}}}
  if line.contains("std::array<WordList,")&&line.contains(&format!("> {name}")){let start=line.find(',').unwrap()+1;return line[start..line.find('>').unwrap()].trim().parse().unwrap();}
 }panic!("array field size {name}")
}
/// Produce independent original-body fixtures. Only mechanical field declarations
/// and method signatures are synthesized; expected decisions remain unedited C++.
pub fn prepare_tests(repository:&Path,manifest:&Path,output:&Path)->PathBuf{
 let mut inputs=fs::read_dir(manifest.join("engine")).unwrap().map(|e|e.unwrap().path()).filter(|p|p.file_name().unwrap().to_string_lossy().ends_with("_lexer.cxx")).collect::<Vec<_>>();for name in["asm","baan","escseq","hollywood","nix","progress","zig","errorlist","markdown","cpp","html","python","rust"]{let path=output.join(format!("notex_{name}_lexer.cxx"));if path.exists(){inputs.push(path);}}inputs.sort();let mut profiles=String::new();let mut calls=String::new();let mut profile=0;
 for path in inputs{let source=fs::read_to_string(&path).unwrap().replace("\r\n","\n");for method in methods(&source){let word=method.name=="WordListSet";let body=clean(&method.body);let mut fields:Vec<(String,usize)>=Vec::new();let mut receiver=String::new();
  if word{
   for part in body.split('&').skip(1){let text=part.trim_start();let name=text.chars().take_while(|c|c.is_ascii_alphanumeric()||*c=='_').collect::<String>();if name.is_empty()||!part.contains(';'){continue;}let suffix=&text[name.len()..];if suffix.starts_with('['){let count=array_length(&source,&name);if !fields.iter().any(|(n,_)|n==&name){fields.push((name,count));}}else if suffix.trim_start().starts_with(';')&&!fields.iter().any(|(n,_)|n==&name){fields.push((name,0));}}
   for name in["keywords","words"]{if body.contains(&format!("{name}["))&&!fields.iter().any(|(n,_)|n==name){fields.push((name.to_owned(),array_length(&source,name)));}}
   if body.contains("directives.Set("){fields.push(("directives".to_owned(),0));}
  }else if let Some(at)=body.find(".PropertySet("){receiver=body[..at].split(|c:char|!c.is_ascii_alphanumeric()&&c!='_').rfind(|s|!s.is_empty()).unwrap().to_owned();}
  let mut declarations=String::new();let mut initial=String::new();let mut snapshot=String::new();let mut id=0;
  for(name,count)in&fields{if *count==0{declarations.push_str(&format!("DerivedWordList {name};"));initial.push_str(&format!("{name}.initial(seed,{id});"));snapshot.push_str(&format!("out.push_back({name}.state());"));id+=1;}else{declarations.push_str(&format!("std::array<DerivedWordList,{count}> {name};"));for index in 0..*count{initial.push_str(&format!("{name}[{index}].initial(seed,{id});"));snapshot.push_str(&format!("out.push_back({name}[{index}].state());"));id+=1;}}}
  if !receiver.is_empty(){declarations.push_str(&format!("DerivedPropertySetter {receiver};"));}
  let marker=format!("{}(",method.name);let start=method.head.find(&marker).unwrap()+marker.len();let args=&method.head[start..method.head.rfind(')').unwrap()];let signature=format!("Sci_Position {}({args})",method.name);let adapter=if word{word_body(&method)}else{property_body(&method)};
  let body=if word&&body.contains("== updated"){
   // CIL's former adapter compared implicit bool conversions rather than words.
   // Keep the independently extracted vendor comparison as this gate's oracle.
   let vendor=repository.join("lexilla/lexers/LexCIL.cxx");println!("cargo:rerun-if-changed={}",vendor.display());let source=fs::read_to_string(vendor).unwrap();let oracle=methods(&source).into_iter().find(|m|m.name=="WordListSet").unwrap();let mut body=oracle.body;
   for(before,after)in[("keywords3","words[2]"),("keywords2","words[1]"),("keywords","words[0]"),("n",&parameter(&method.head,"WordListSet",0)),("wl",&parameter(&method.head,"WordListSet",1))]{body=identifier(&body,before,after);}body
  }else{body};
  profiles.push_str(&format!(r#"
namespace NotexDerivedProfile{profile}{{
using WordList=DerivedWordList;using WordListAbridged=DerivedWordList;
constexpr int WORDLIST_SIZE=5,NUM_RUST_KEYWORD_LISTS=7;constexpr Sci_Position INVALID_POSITION=-1;
inline void notex_verilog_definitions(void*opaque,const char*text){{DerivedTrace::hit(8,0,text,true);++*static_cast<int*>(opaque);}}
struct Fields{{{declarations}DerivedOptions options;bool fold=false,highlightAllUN=false;int hooks=0;void*rustState=&hooks;static constexpr std::string_view highlight="lexer.edifact.highlight.un.all";
 void initial(unsigned seed){{{initial}options.value="";fold=seed&1;highlightAllUN=seed&2;}}
 std::vector<std::string>state()const{{std::vector<std::string>out;{snapshot}out.push_back(options.value);out.push_back(std::to_string(fold));out.push_back(std::to_string(highlightAllUN));out.push_back(std::to_string(hooks));return out;}}
}};
struct Original:Fields{{{signature}{{{body}}}}};
struct Port:Fields{{{signature}{{{adapter}}}}};
}}
"#));
  let invoke=if word{"[](auto&owner,int index,const char*,const char*value){return owner.WordListSet(index,value);}"}else{"[](auto&owner,int,const char*key,const char*value){return owner.PropertySet(key,value);}"};let unsafe_negative=method.head.contains("LexerFSharp::WordListSet");calls.push_str(&format!("if(const int result=DerivedRun<NotexDerivedProfile{profile}::Original,NotexDerivedProfile{profile}::Port>({profile},{word},{unsafe_negative},{invoke}))return result;\n"));profile+=1;
 }}
 profiles.push_str(&format!("\nstatic int NotexRunDerivedProfiles(){{{calls}std::printf(\"derived lexer property/wordlist profiles passed: {profile}\\n\");return 0;}}\n"));let generated=output.join("notex_derived_properties_profiles.inc");fs::write(&generated,profiles).unwrap();generated
}
fn identifier(source:&str,name:&str,renamed:&str)->String{let mut result=String::new();let mut from=0;let is_id=|b:u8|b.is_ascii_alphanumeric()||b==b'_';for(at,_)in source.match_indices(name){let end=at+name.len();if(at==0||!is_id(source.as_bytes()[at-1]))&&(end==source.len()||!is_id(source.as_bytes()[end])){result.push_str(&source[from..at]);result.push_str(renamed);from=end;}}result.push_str(&source[from..]);result}
