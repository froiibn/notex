use std::{fs,path::{Path,PathBuf}};
// Only entry points are rewritten. Freestanding notex_* helpers and derived
// property/word-list setters have independent owners and generators.
pub fn generate(input:&Path,manifest:&Path,out:&Path)->PathBuf {
 let basename=input.file_name().unwrap().to_str().unwrap();
 let mut family=basename.trim_end_matches(".cxx");
 for prefix in ["notex_derived_","notex_span_","notex_keyword_","notex_policy_","notex_"]{while let Some(rest)=family.strip_prefix(prefix){family=rest;}}
 // Nested generated prefixes can occur in either ownership-preserving order.
 loop {let old=family;for prefix in ["derived_","span_","keyword_","policy_","notex_"]{if let Some(rest)=family.strip_prefix(prefix){family=rest;break;}}if old==family{break;}}
 family=family.trim_end_matches("_lexer_bridge").trim_end_matches("_lexer");
 if family.as_bytes().first().is_none_or(|c|*c<b'a'||*c>b'm'){return input.to_path_buf();}
 let mut source=fs::read_to_string(input).unwrap().replace("\r\n","\n");let ranges=entries(&source);let mut changed=false;let mut cases=String::new();let mut original_cases=String::new();let mut manifest_rows=String::new();
 for (ordinal,(start,open,end)) in ranges.into_iter().enumerate().rev(){
  let signature=&source[start..open];let original=&source[open+1..end];let mut body=original.to_owned();
  rewrite(&mut body,family);
  if body!=original {
   let fixture_sig=fixture_signature(signature,ordinal);
   let old_fixture=original.replace(" flags, this,"," flags, static_cast<LexerCPP*>(nullptr),");let new_fixture=body.replace(" flags, this,"," flags, static_cast<LexerCPP*>(nullptr),");original_cases.insert_str(0,&format!("{fixture_sig}{{{old_fixture}}}\n"));cases.insert_str(0,&format!("{fixture_sig}{{{new_fixture}}}\n"));
   manifest_rows.insert_str(0,&format!("{family}\t{ordinal}\t{}\n",signature.trim().replace('\n'," ")));
   source.replace_range(open+1..end,&body);changed=true;
  }
 }
 if !changed{return input.to_path_buf();}
 if family=="haskell"{let begin=source.find("static unsigned HaskellFlags(").unwrap();let open=begin+source[begin..].find('{').unwrap();let end=matching(&source,open,b'{',b'}');fs::write(out.join("notex_reference_lexer_front_haskell_flags.inc"),&source[begin..end+1]).unwrap();assert_eq!(source.matches("HaskellFlags(").count(),1);source.replace_range(begin..end+1,"");}
 {
 let file = "lexer_front_controllers_ffi.h";fs::copy(manifest.join("engine").join(file),out.join(format!("notex_{file}"))).unwrap();}
 let abi=manifest.join("engine/lexer_tail_controllers_ffi.h");println!("cargo:rerun-if-changed={}",abi.display());fs::copy(abi,out.join("notex_lexer_tail_controllers_ffi.h")).unwrap();
 source.insert_str(0,"#include \"notex_lexer_front_controllers_ffi.h\"\n#include <array>\n#include \"notex_lexer_tail_controllers_ffi.h\"\n#include \"notex_native_lexer_policy_ffi.h\"\n");
 fs::write(out.join(format!("notex_reference_lexer_front_{family}.inc")),original_cases).unwrap();fs::write(out.join(format!("notex_lexer_front_{family}.inc")),cases).unwrap();fs::write(out.join(format!("notex_lexer_front_{family}.tsv")),manifest_rows).unwrap();
 let path=out.join(format!("notex_front_{basename}"));fs::write(&path,source).unwrap();path
}
fn rewrite(body:&mut String,family:&str){
 // Controller decisions are pure Rust; native reads/storage and SDK call order stay exact.
 for(old,new)in[
 ("start>size||length<0||static_cast<Sci_PositionU>(length)>size-start","!notex_lexer_adapter_valid_range(start,length,size,true)"),
 ("length>=0&&start<=size&&static_cast<Sci_PositionU>(length)<=size-start","notex_lexer_adapter_valid_range(start,length,size,true)"),
 ("start<=size&&length>=0&&static_cast<Sci_PositionU>(length)<=size-start","notex_lexer_adapter_valid_range(start,length,size,true)"),
 ("start>size||length<=0||static_cast<Sci_PositionU>(length)>size-start","!notex_lexer_adapter_valid_range(start,length,size,false)"),
 ("styler.GetPropertyInt(\"fold.at.else\",0)==1","notex_lexer_front_equal(styler.GetPropertyInt(\"fold.at.else\",0),1)"),
 ("options.foldComment&&options.foldCommentMultiline","notex_lexer_front_both(options.foldComment,options.foldCommentMultiline)"),
 ("options.specialParameter.empty()?BASH_SPECIAL_PARAMETER:std::string_view(options.specialParameter)","notex_lexer_front_view(options.specialParameter,BASH_SPECIAL_PARAMETER)"),
 ("options.commentChar.empty()?commentChar:options.commentChar.front()","static_cast<char>(notex_lexer_front_first(options.commentChar.data(),options.commentChar.size(),commentChar))"),
 ("(options.foldQuotes?1u:0u)|(options.foldCompact?2u:0u)","notex_lexer_tail_pack(std::array<unsigned,2>{options.foldQuotes,options.foldCompact}.data(),2)"),
 ("(options.highlightTypeannotation?1u:0u)|(options.highlightLexerror?2u:0u)","notex_lexer_tail_pack(std::array<unsigned,2>{options.highlightTypeannotation,options.highlightLexerror}.data(),2)"),
 ("initial==SCE_CIL_STRINGEOL","notex_lexer_front_equal(initial,SCE_CIL_STRINGEOL)"),
 ]{normalized(body,old,new);}
 if family=="haskell"{normalized(body,"HaskellFlags(options)",&pack(&["options.magicHash","options.allowQuotes","options.implicitParams","options.highlightSafe","options.cpp","options.stylingWithinPreprocessor","options.fold","options.foldComment","options.foldCompact","options.foldImports"].map(str::to_owned)));}
 for(old,new)in[
 ("style==SCE_AVS_COMMENTBLOCK||style==SCE_AVS_COMMENTBLOCKN?", "notex_lexer_tail_style_in(style,std::array<int,2>{SCE_AVS_COMMENTBLOCK,SCE_AVS_COMMENTBLOCKN}.data(),2)?"),
 ("style==SCE_AVS_COMMENTLINE?SCE_AVS_DEFAULT:style", "notex_lexer_tail_style(style,std::array<int,1>{SCE_AVS_COMMENTLINE}.data(),1,SCE_AVS_DEFAULT)"),
 ("accessor.LevelAt(line)&SC_FOLDLEVELNUMBERMASK","notex_lexer_front_mask(accessor.LevelAt(line),SC_FOLDLEVELNUMBERMASK)"),
 ("end-first","notex_lexer_tail_subtract(end,first)"),
 ("end-origin","notex_lexer_tail_subtract(end,origin)"),
 ("origin-1","notex_lexer_tail_previous(origin,2)"),
 ("start>0?styler.StyleAt(start-1):SCE_CMAKE_DEFAULT","notex_lexer_tail_has_previous(static_cast<ptrdiff_t>(start))?styler.StyleAt(notex_lexer_tail_previous(static_cast<ptrdiff_t>(start),2)):SCE_CMAKE_DEFAULT"),
 ]{normalized(body,old,new);}
 if family=="json"{normalized(body,"if(start<=size&&length>=0)","const auto policyCount=notex_lexer_tail_registry(start,length,size);if(policyCount!=static_cast<size_t>(-1))");normalized(body,"std::min(static_cast<Sci_PositionU>(length),size-start)","policyCount");}
 if family=="d"{let begin=body.find("static_cast<unsigned int>((options.fold");if let Some(begin)=begin{let end=begin+body[begin..].find(",\n        options.foldExplicitStart").unwrap();body.replace_range(begin..end,"notex_lexer_front_d_flags(std::array<unsigned,8>{options.fold,options.foldSyntaxBased,options.foldComment,options.foldCommentMultiline,options.foldCommentExplicit,options.foldExplicitAnywhere,options.foldCompact,options.foldAtElse}.data(),options.foldAtElseInt)");}}
 if family=="asm"{normalized(body,"(options.fold?1:0)|(options.foldSyntaxBased?2:0)|(options.foldCommentMultiline?4:0)|(options.foldCommentExplicit?8:0)|(options.foldExplicitAnywhere?16:0)|(options.foldCompact?32:0)",&pack(&["options.fold","options.foldSyntaxBased","options.foldCommentMultiline","options.foldCommentExplicit","options.foldExplicitAnywhere","options.foldCompact"].map(str::to_owned)));}
 if family=="baan"{normalized(body,"WordList*words[9];unsignedflags=0;for(unsignedi=0;i<9;i++){words[i]=lists[i];if(lists[i]->kwAbridged)flags|=1U<<i;if(lists[i]->kwHasSection)flags|=1U<<(i+9);}","WordList*words[9];const unsigned flags=notex_lexer_front_baan(lists,words,+[](const void*value,unsigned slot,void*target)noexcept->unsigned{auto*const*source=static_cast<WordListAbridged*const*>(value);static_cast<WordList**>(target)[slot]=source[slot];return notex_lexer_front_baan_item(source[slot]->kwAbridged,source[slot]->kwHasSection);});");}
 if family=="html"{let begin=body.find("const unsigned flags").unwrap();let end=begin+body[begin..].find("const HtmlLexConfig config").unwrap();body.replace_range(begin..end,"const unsigned policyInputs[]={isXml,isPHPScript,options.caseSensitive,options.allowScripts,options.isMako,options.isDjango,options.allowASPinXML,options.allowASPinHTML,options.foldHTML,options.fold,options.foldHTMLPreprocessor,options.foldCompact,options.foldComment,options.foldHeredoc,options.foldXmlAtTagOpen};const unsigned flags=notex_lexer_front_html_flags(policyInputs);\n");normalized(body,"static_cast<int>(isXml?options.allowPHPinXML:options.allowPHPinHTML)","notex_lexer_front_choose(isXml,static_cast<int>(options.allowPHPinXML),static_cast<int>(options.allowPHPinHTML))");}

 // Raw SDK option fields are read in C++; Rust owns all shifts and bit unions.
 let mut from=0;
 while let Some(at)=body[from..].find("flags"){
  let at=from+at;let Some(equal)=body[at..].find('=')else{break};let equal=at+equal;
  if body[at+5..equal].trim().is_empty(){
   let end=equal+body[equal..].find(';').unwrap();let expression=&body[equal+1..end];
   if expression.contains("options.")&&family!="rust"&&family!="cpp"&&family!="html"&&family!="d"{
    let options=option_fields(expression);validate_pack(expression,&options);let packed=pack(&options);
    body.replace_range(equal+1..end,&packed);from=equal+1+packed.len();continue;
   }
  }
  from=at+5;if from>=body.len(){break;}
 }
 if family=="rust"&&body.contains("const unsigned flags"){
  let start=body.find("const unsigned flags").unwrap();let end=start+body[start..].find("notex_rust_fold(").unwrap();
  body.replace_range(start..end,"const unsigned policyInputs[]={static_cast<unsigned>(options.foldSyntaxBased),static_cast<unsigned>(options.foldComment),static_cast<unsigned>(options.foldCommentMultiline),static_cast<unsigned>(options.foldCommentExplicit),static_cast<unsigned>(options.foldExplicitAnywhere),static_cast<unsigned>(options.foldCompact),static_cast<unsigned>(options.foldAtElse),0,0};NotexCppFold policyResult{};notex_cpp_fold_flags(policyInputs,options.foldExplicitStart.c_str(),options.foldExplicitStart.size(),options.foldExplicitEnd.c_str(),options.foldExplicitEnd.size(),&policyResult);const RustFoldOptions foldOptions{policyResult.flags,policyResult.start,policyResult.end};\n");
 }
 let progress="(options.fold?1:0)|(options.foldSyntaxBased?2:0)|(options.foldComment?4:0)|(options.foldCommentMultiline?8:0)|(options.foldCompact?16:0)";
 if family=="progress"{normalized(body,progress,&pack(&["options.fold","options.foldSyntaxBased","options.foldComment","options.foldCommentMultiline","options.foldCompact"].map(str::to_owned)));}
 // Preserve native statement order and short-circuit getters: split the
 // fold-disabled early return before evaluating the independent range gate.
 for flag in ["options.fold","fold"]{
  let old=format!("if(!{flag}||!");
  let new=format!("if(!notex_lexer_tail_truth({flag}))return;if(!");normalized(body,&old,&new);
  normalized(body,&format!("if(!{flag})"),&format!("if(!notex_lexer_tail_truth({flag}))"));
  normalized(body,&format!("if({flag})"),&format!("if(notex_lexer_tail_truth({flag}))"));
 }
 normalized(body,"if(!styler.GetPropertyInt(\"fold\")||!","if(!notex_lexer_tail_truth(styler.GetPropertyInt(\"fold\")))return;if(!");
 normalized(body,"||!length)","||!notex_lexer_tail_nonzero_length(length))");
 // Expressions in SDK argument lists retain the native evaluation order.
 let mut offset=0;
 while let Some(at)=body[offset..].find("GetPropertyInt("){
  let at=offset+at;let mut begin=at;while begin>0&&matches!(body.as_bytes()[begin-1],b'a'..=b'z'|b'A'..=b'Z'|b'0'..=b'9'|b'_'|b'.'|b'>'|b'-'){begin-=1;}
  let open=at+"GetPropertyInt".len();let end=matching(body,open,b'(',b')');let mut tail=end+1;while tail<body.len()&&body.as_bytes()[tail].is_ascii_whitespace(){tail+=1;}
  if body[tail..].starts_with("!="){
   let mut zero=tail+2;while zero<body.len()&&body.as_bytes()[zero].is_ascii_whitespace(){zero+=1;}
   if body[zero..].starts_with('0'){let replacement=format!("notex_lexer_tail_truth({})",&body[begin..end+1]);body.replace_range(begin..zero+1,&replacement);offset=begin+replacement.len();continue;}
  }
  offset=end+1;
 }
 for(old,new)in[
 ("static_cast<Sci_Position>(start)+length","static_cast<Sci_Position>(notex_lexer_tail_end(start,length))"),
 ("first+length","static_cast<Sci_Position>(notex_lexer_tail_end(first,length))"),
 ("start+length","notex_lexer_tail_end(start,length)"),
 ("length<0||start>size||static_cast<Sci_PositionU>(length)>size-start","!notex_lexer_adapter_valid_range(start,length,size,true)"),
 ("position<0||position>end","!notex_lexer_tail_position_valid(position,end)"),
 ("end-position","notex_lexer_tail_subtract(end,position)"),
 ("accessor.GetLine(start)-1","notex_lexer_tail_previous(accessor.GetLine(start),2)"),
 ("start==0","notex_lexer_tail_at_start(start)"),
 ("(styler.GetLineState(line)&1)!=0","notex_lexer_tail_attribute(styler.GetLineState(line))"),
 ("if(line>0)--line;","line=notex_lexer_tail_previous(line,0);"),
 ]{normalized(body,old,new);}
 if family=="registry"{
  normalized(body,"if(start<=size&&length>=0)","const auto policyCount=notex_lexer_tail_registry(start,length,size);if(policyCount!=static_cast<size_t>(-1))");
  normalized(body,"std::min(static_cast<Sci_PositionU>(length),size-start)","policyCount");
 }
 for (old,var,tests,fallback)in[
 ("initial==SCE_B_STRINGEOL||initial==SCE_B_COMMENT||initial==SCE_B_PREPROCESSOR","initial","SCE_B_STRINGEOL,SCE_B_COMMENT,SCE_B_PREPROCESSOR","SCE_B_DEFAULT"),
 ("style==SCE_SORCUS_STRINGEOL","style","SCE_SORCUS_STRINGEOL","SCE_SORCUS_DEFAULT"),
 ]{let assignment=format!("if({old}){var}={fallback};");let count=tests.split(',').count();normalized(body,&assignment,&format!("{var}=notex_lexer_tail_style({var},std::array<int,{count}>{{{tests}}}.data(),{count},{fallback});"));}
 for(old,var,tests,fallback)in[
 ("style==SCE_TOML_STRINGEOL?SCE_TOML_DEFAULT:style","style","SCE_TOML_STRINGEOL","SCE_TOML_DEFAULT"),
 ("style==SCE_SN_STRINGEOL?SCE_SN_CODE:style","style","SCE_SN_STRINGEOL","SCE_SN_CODE"),
 ("style==SCE_POV_COMMENTLINE||style==SCE_POV_STRINGEOL?SCE_POV_DEFAULT:style","style","SCE_POV_COMMENTLINE,SCE_POV_STRINGEOL","SCE_POV_DEFAULT"),
 ("initial==SCE_REBOL_COMMENTLINE?SCE_REBOL_DEFAULT:initial","initial","SCE_REBOL_COMMENTLINE","SCE_REBOL_DEFAULT"),
 ]{let n=tests.split(',').count();normalized(body,old,&format!("notex_lexer_tail_style({var},std::array<int,{n}>{{{tests}}}.data(),{n},{fallback})"));}
 normalized(body,"style==SCE_POV_COMMENT?","notex_lexer_tail_style_in(style,std::array<int,1>{SCE_POV_COMMENT}.data(),1)?");
 normalized(body,"initial==SCE_REBOL_BRACEDSTRING||initial==SCE_REBOL_COMMENTBLOCK?","notex_lexer_tail_style_in(initial,std::array<int,2>{SCE_REBOL_BRACEDSTRING,SCE_REBOL_COMMENTBLOCK}.data(),2)?");
 normalized(body,"line>0?styler.GetLineState(line-1):SCE_PO_DEFAULT","notex_lexer_tail_has_previous(line)?styler.GetLineState(notex_lexer_tail_previous(line,1)):SCE_PO_DEFAULT");
 normalized(body,"if(!property||!*property||std::sscanf(property,\"%p\",&address)!=1)","if(!notex_lexer_tail_text_present(property))return;if(!notex_lexer_tail_parse_ok(std::sscanf(property,\"%p\",&address)))");
 normalized(body,"if(!markings||!markings->_markings)","if(!notex_lexer_tail_pointer(markings))return;if(!notex_lexer_tail_pointer(markings->_markings))");
}
fn pack(fields:&[String])->String {format!("notex_lexer_tail_pack(std::array<unsigned,{}>{{{}}}.data(),{})",fields.len(),fields.iter().map(|field|format!("static_cast<unsigned>({field})")).collect::<Vec<_>>().join(","),fields.len())}
fn validate_pack(expression:&str,fields:&[String]){
 let flat=expression.split_whitespace().collect::<String>();
 let plain=fields.iter().enumerate().map(|(i,s)|if i==0{s.clone()}else{format!("({s}<<{i})")}).collect::<Vec<_>>().join("|");
 let cast=fields.iter().enumerate().map(|(i,s)|if i==0{format!("unsigned({s})")}else{format!("(unsigned({s})<<{i})")}).collect::<Vec<_>>().join("|");
 let ternary=fields.iter().enumerate().map(|(i,s)|format!("({s}?{}u:0u)",1u32<<i)).collect::<Vec<_>>().join("|");
 let ternary_int=ternary.replace("u:",":").replace("0u)","0)");
 assert!(!fields.is_empty()&&fields.len()<=32&&[plain,cast,ternary,ternary_int].contains(&flat),"review changed lexer option-bit schema: {expression}");
}
fn option_fields(expression:&str)->Vec<String>{let mut result=Vec::new();let mut offset=0;while let Some(at)=expression[offset..].find("options."){let start=offset+at;let end=start+expression[start..].bytes().take_while(|b|b.is_ascii_alphanumeric()||*b==b'.'||*b==b'_').count();result.push(expression[start..end].to_owned());offset=end;}result}
fn matching(source:&str,open:usize,left:u8,right:u8)->usize{let mut level=1;let mut end=open+1;while level>0{if source.as_bytes()[end]==left{level+=1}else if source.as_bytes()[end]==right{level-=1}end+=1;}end-1}
fn entries(source:&str)->Vec<(usize,usize,usize)>{let mut result=Vec::new();let mut offset=0;while let Some(at)=source[offset..].find("Sci_PositionU start"){let at=offset+at;offset=at+1;let Some(paren)=source[..at].rfind('(')else{continue};let start=source[..paren].rfind('\n').map_or(0,|x|x+1);let head=&source[start..paren];if !head.contains("void ")||head.contains("notex_")||!(head.contains("Lex")||head.contains("Fold")||head.contains("Colourise")||head.contains("Run")){continue;}let close=matching(source,paren,b'(',b')');let Some(brace)=source[close..].find('{')else{continue};let brace=close+brace;if source[close..brace].contains(';'){continue;}let end=matching(source,brace,b'{',b'}');result.push((start,brace,end));offset=end+1;}result}
fn fixture_signature(signature:&str,index:usize)->String{let open=signature.find('(').unwrap();let close=matching(signature,open,b'(',b')');format!("void Case{index}{}",signature[open..close+1].replace("Scintilla::IDocument","IDocument"))}
fn normalized(source:&mut String,needle:&str,replacement:&str)->usize{let mut count=0;loop{let mut text=Vec::new();let mut offsets=Vec::new();for(index,byte)in source.bytes().enumerate(){if !byte.is_ascii_whitespace(){text.push(byte);offsets.push(index);}}let Some(start)=text.windows(needle.len()).position(|part|part==needle.as_bytes())else{break};let end=start+needle.len()-1;source.replace_range(offsets[start]..offsets[end]+1,replacement);count+=1;}count}
