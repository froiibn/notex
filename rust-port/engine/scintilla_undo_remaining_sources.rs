use std::{fs,path::{Path,PathBuf}};
fn rename_identifier(source:&str,name:&str,renamed:&str)->String{let mut result=String::new();let mut from=0;let identifier=|byte:u8|byte.is_ascii_alphanumeric()||byte==b'_';for(index,_)in source.match_indices(name){let end=index+name.len();if(index==0||!identifier(source.as_bytes()[index-1]))&&(end==source.len()||!identifier(source.as_bytes()[end])){result.push_str(&source[from..index]);result.push_str(renamed);from=end;}}result.push_str(&source[from..]);result}
pub fn prepare_reference(repository:&Path,output:&Path)->PathBuf{
 let original=repository.join("scintilla/src/UndoHistory.cxx");let header=repository.join("scintilla/src/UndoHistory.h");for file in[&original,&header]{println!("cargo:rerun-if-changed={}",file.display());}
 let mut source=fs::read_to_string(original).unwrap().replace("\r\n","\n");let mut header=fs::read_to_string(header).unwrap().replace("\r\n","\n").replace("UNDOHISTORY_H","NOTEX_ORIGINAL_UNDO_REMAINING_H");
 for name in["UndoHistory","UndoActions","UndoActionType","ScaledVector","ScrapStack","SizeMax","VectorTruncate","ReadValue","WriteValue","ElementForValue","coalesceFlag"]{let renamed=format!("NotexOriginal{name}");source=rename_identifier(&source,name,&renamed);header=rename_identifier(&header,name,&renamed);}
 source=source.replace("\"NotexOriginalUndoHistory::","\"UndoHistory::").replace("#include \"CellBuffer.h\"",&format!("#include \"{}\"",repository.join("scintilla/src/CellBuffer.h").to_string_lossy().replace('\\',"/")));fs::write(output.join("NotexOriginalUndoHistory.h"),header).unwrap();let generated=output.join("notex_reference_undo_remaining.cxx");fs::write(&generated,source).unwrap();generated
}
fn replace(source:&mut String,signature:&str,changed:&str)->String{let start=source.find(signature).expect("original remaining undo policy");let brace=start+source[start..].find('{').unwrap();let mut depth=0;let mut end=0;for(offset,byte)in source.as_bytes()[brace..].iter().enumerate(){match byte{b'{'=>depth+=1,b'}'=>{depth-=1;if depth==0{end=brace+offset+1;break;}},_=>{}}}assert!(end>brace);let original=source[start..end].to_owned();source.replace_range(start..end,changed);original}
pub fn header(repository:&Path,output:&Path){
 let path=repository.join("scintilla/src/UndoHistory.h");println!("cargo:rerun-if-changed={}",path.display());let mut source=fs::read_to_string(path).unwrap().replace("\r\n","\n");
 for(before,after)in[("size_t size = 1;","size_t size = static_cast<size_t>(NotexUndoDefault(2));"),("size_t maxValue = UINT8_MAX;","size_t maxValue = static_cast<size_t>(NotexUndoDefault(3));"),("size_t current = 0;","size_t current = static_cast<size_t>(NotexUndoDefault(0));"),("int currentAction = 0;","int currentAction = static_cast<int>(NotexUndoDefault(0));"),("int undoSequenceDepth = 0;","int undoSequenceDepth = static_cast<int>(NotexUndoDefault(0));"),("int savePoint = 0;","int savePoint = static_cast<int>(NotexUndoDefault(0));"),("int tentativePoint = -1;","int tentativePoint = static_cast<int>(NotexUndoDefault(1));")]{assert!(source.contains(before));source=source.replace(before,after);}
 let marker="namespace Scintilla::Internal {";let at=source.find(marker).unwrap()+marker.len();source.insert_str(at,"\nextern \"C\" intptr_t notex_undo_remaining_default(unsigned)noexcept;\nconstexpr intptr_t NotexUndoDefault(unsigned slot)noexcept{if(!__builtin_is_constant_evaluated())return notex_undo_remaining_default(slot);return slot==1?-1:slot==2?1:slot==3?255:0;}\n");fs::write(output.join("UndoHistory.h"),source).unwrap();
}
pub fn postprocess(generated:&Path,manifest:&Path,output:&Path){
 let mut source=fs::read_to_string(generated).unwrap().replace("\r\n","\n");for name in["actions","scraps","history"]{let file=manifest.join(format!("engine/undo_{name}_remaining_callback.inc"));println!("cargo:rerun-if-changed={}",file.display());fs::copy(file,output.join(format!("notex_undo_{name}_remaining_callback.inc"))).unwrap();}
 let mut reference=String::new();for(signature,owner,kind,input,text,result)in[
  ("void UndoActions::Truncate(",0,0,"{static_cast<ptrdiff_t>(length)}","nullptr",""),
  ("void UndoActions::PushBack()",0,1,"{}","nullptr",""),
  ("void UndoActions::Clear()",0,2,"{}","nullptr",""),
  ("void UndoActions::Create(",0,3,"{static_cast<ptrdiff_t>(index),static_cast<int>(at_),position_,lenData_,mayCoalesce_}","nullptr",""),
  ("bool UndoActions::AtStart(",0,4,"{static_cast<ptrdiff_t>(index)}","nullptr","return result.a!=0;"),
  ("size_t UndoActions::LengthTo(",0,5,"{static_cast<ptrdiff_t>(index)}","nullptr","return static_cast<size_t>(result.a);"),
  ("void ScrapStack::Clear()",1,0,"{}","nullptr",""),
  ("const char *ScrapStack::Push(",1,1,"{static_cast<ptrdiff_t>(length)}","text","return reinterpret_cast<const char*>(result.a);"),
  ("void ScrapStack::SetCurrent(",1,2,"{static_cast<ptrdiff_t>(position)}","nullptr",""),
  ("void ScrapStack::MoveForward(",1,3,"{static_cast<ptrdiff_t>(length)}","nullptr",""),
  ("void ScrapStack::MoveBack(",1,4,"{static_cast<ptrdiff_t>(length)}","nullptr",""),
  ("const char *ScrapStack::CurrentText()",1,5,"{}","nullptr","return reinterpret_cast<const char*>(result.a);"),
  ("const char *ScrapStack::TextAt(",1,6,"{static_cast<ptrdiff_t>(position)}","nullptr","return reinterpret_cast<const char*>(result.a);"),
  ("UndoHistory::UndoHistory()",2,0,"{}","nullptr",""),
  ("int UndoHistory::PreviousAction()",2,1,"{}","nullptr","return static_cast<int>(result.a);"),
  ("void UndoHistory::BeginUndoAction(",2,2,"{mayCoalesce}","nullptr",""),
  ("void UndoHistory::EndUndoAction()",2,3,"{}","nullptr",""),
  ("bool UndoHistory::AfterUndoSequenceStart()",2,4,"{}","nullptr","return result.a!=0;"),
  ("void UndoHistory::DropUndoSequence()",2,5,"{}","nullptr",""),
  ("void UndoHistory::DeleteUndoHistory()",2,6,"{}","nullptr",""),
  ("void UndoHistory::SetSavePoint(int",2,7,"{action}","nullptr",""),
  ("void UndoHistory::SetSavePoint()",2,8,"{}","nullptr",""),
  ("bool UndoHistory::IsSavePoint()",2,9,"{}","nullptr","return result.a!=0;"),
  ("bool UndoHistory::BeforeSavePoint()",2,10,"{}","nullptr","return result.a!=0;"),
  ("bool UndoHistory::PreviousBeforeSavePoint()",2,11,"{}","nullptr","return result.a!=0;"),
  ("bool UndoHistory::BeforeReachableSavePoint()",2,12,"{}","nullptr","return result.a!=0;"),
  ("bool UndoHistory::AfterSavePoint()",2,13,"{}","nullptr","return result.a!=0;"),
  ("void UndoHistory::SetDetachPoint(",2,14,"{action}","nullptr",""),
  ("int UndoHistory::DetachPoint()",2,15,"{}","nullptr","return static_cast<int>(result.a);"),
  ("bool UndoHistory::AfterDetachPoint()",2,16,"{}","nullptr","return result.a!=0;"),
  ("bool UndoHistory::AfterOrAtDetachPoint()",2,17,"{}","nullptr","return result.a!=0;"),
  ("intptr_t UndoHistory::Delta(",2,18,"{action}","nullptr","return result.a;"),
  ("bool UndoHistory::Validate(",2,19,"{lengthDocument}","nullptr","return result.a!=0;"),
  ("void UndoHistory::SetCurrent(",2,20,"{action,lengthDocument}","nullptr",""),
  ("int UndoHistory::Type(",2,21,"{action}","nullptr","return static_cast<int>(result.a);"),
  ("std::string_view UndoHistory::Text(",2,22,"{action}","nullptr","return {reinterpret_cast<const char*>(result.d),static_cast<size_t>(result.e)};"),
  ("void UndoHistory::PushUndoActionType(",2,23,"{type,position}","nullptr",""),
  ("void UndoHistory::ChangeLastUndoActionText(",2,24,"{static_cast<ptrdiff_t>(length)}","text",""),
  ("void UndoHistory::SetTentative(",2,25,"{action}","nullptr",""),
  ("void UndoHistory::TentativeStart()",2,26,"{}","nullptr",""),
  ("void UndoHistory::TentativeCommit()",2,27,"{}","nullptr",""),
  ("bool UndoHistory::TentativeActive()",2,28,"{}","nullptr","return result.a!=0;"),
  ("int UndoHistory::TentativeSteps()",2,29,"{}","nullptr","return static_cast<int>(result.a);"),
  ("bool UndoHistory::CanUndo()",2,30,"{}","nullptr","return result.a!=0;"),
  ("Action UndoHistory::GetUndoStep()",2,31,"{}","nullptr","return Action{static_cast<ActionType>(result.a),result.b!=0,result.c,reinterpret_cast<const char*>(result.d),result.e};"),
  ("void UndoHistory::CompletedUndoStep()",2,32,"{}","nullptr",""),
  ("bool UndoHistory::CanRedo()",2,33,"{}","nullptr","return result.a!=0;"),
  ("Action UndoHistory::GetRedoStep()",2,34,"{}","nullptr","return Action{static_cast<ActionType>(result.a),result.b!=0,result.c,reinterpret_cast<const char*>(result.d),result.e};"),
  ("void UndoHistory::CompletedRedoStep()",2,35,"{}","nullptr","")
 ]{let start=source.find(signature).unwrap();let brace=start+source[start..].find('{').unwrap();let name=["actions","scraps","history"][owner];let changed=format!("{}\n const char*const notexText={text};\n#include \"notex_undo_{name}_remaining_callback.inc\"\n const NotexUndoRemainingValue input{input};NotexUndoRemainingValue result;notex_undo_remaining(&context,{owner},{kind},&input,&result,callback);if(context.failure)std::rethrow_exception(context.failure);{result}\n}}\n",&source[start..brace+1]);reference.push_str(&replace(&mut source,signature,&changed));reference.push('\n');}
 let changed="UndoActionType::UndoActionType()noexcept:at(static_cast<ActionType>(notex_undo_remaining_default(0))),mayCoalesce(notex_undo_remaining_default(0)!=0){}";reference.push_str(&replace(&mut source,"UndoActionType::UndoActionType()",changed));
 fs::write(output.join("notex_reference_undo_remaining.inc"),reference).unwrap();if source.matches("VectorTruncate(").count()==1{replace(&mut source,"template <typename T>\nvoid VectorTruncate(","");}let at=source.find("namespace Scintilla::Internal {").unwrap()+"namespace Scintilla::Internal {".len();source.insert_str(at,"\nstruct NotexUndoRemainingValue{ptrdiff_t a=0,b=0,c=0,d=0,e=0,f=0;};static_assert(sizeof(NotexUndoRemainingValue)==48);\nextern \"C\" bool notex_undo_remaining(void*,unsigned,unsigned,const NotexUndoRemainingValue*,NotexUndoRemainingValue*,bool(*)(void*,unsigned,NotexUndoRemainingValue*)noexcept)noexcept;\nextern \"C\" intptr_t notex_undo_remaining_default(unsigned)noexcept;\n");source.insert_str(0,"#include <exception>\n");fs::write(generated,source).unwrap();
}
