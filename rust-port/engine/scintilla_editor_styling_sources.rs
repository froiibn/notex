use std::{fs,path::Path};
pub fn replace(source:&mut String,manifest:&Path,output:&Path){
 for name in ["editor_styling_ffi.h","editor_styling_callback.inc"]{let file=manifest.join("engine").join(name);println!("cargo:rerun-if-changed={}",file.display());fs::copy(file,output.join(format!("notex_{name}"))).unwrap();}
 let mut reference=String::new();let mut methods=String::new();
 for(signature,kind,input,returned)in[
  ("bool Editor::Idle()",0,"{}","return result.a!=0;"),("void Editor::TickFor(",1,"{static_cast<int>(reason)}",""),("void Editor::SetFocusState(",2,"{focusState}",""),
  ("Sci::Position Editor::PositionAfterArea(",3,"{0,0,0,0,0,0,rcArea}","return result.a;"),
  ("void Editor::StyleToPositionInView(",4,"{pos}",""),("Sci::Position Editor::PositionAfterMaxStyling(",5,"{posMax,scrolling}","return result.a;"),
  ("void Editor::StartIdleStyling(",6,"{truncatedLastStyling}",""),("void Editor::StyleAreaBounded(",7,"{scrolling,0,0,0,0,0,rcArea}",""),
  ("void Editor::IdleStyle()",8,"{}",""),("void Editor::IdleWork()",9,"{}",""),
  ("bool Editor::PaintContains(",10,"{0,0,0,0,0,0,rc}","return result.a!=0;"),("bool Editor::PaintContainsMargin()",11,"{}","return result.a!=0;"),
  ("void Editor::CheckForChangeOutsidePaint(",12,"{r.start,r.end}",""),("void Editor::SetBraceHighlight(",13,"{pos0,pos1,matchStyle}",""),
  ("void Editor::SetAnnotationHeights(",14,"{start,end}",""),("void Editor::SetAnnotationVisible(",15,"{static_cast<int>(visible)}",""),
  ("void Editor::SetEOLAnnotationVisible(",16,"{static_cast<int>(visible)}","")
 ]{
  let start=source.find(signature).expect("original styling controller");let brace=start+source[start..].find('{').unwrap();let end=brace+source[brace..].find("\n}").unwrap()+2;
  reference.push_str(&source[start..end]);reference.push('\n');
  let body=format!("\n#include \"notex_editor_styling_callback.inc\"\n const NotexStylingValue input{input};NotexStylingValue result;notex_editor_styling(&context,{kind},&input,&result,callback);if(context.failure)std::rethrow_exception(context.failure);{returned}\n");
  let method=format!("{}{}\n}}\n",&source[start..brace+1],body);source.replace_range(start..end,&method);methods.push_str(&method);
 }
 fs::write(output.join("notex_reference_editor_styling.inc"),reference).unwrap();fs::write(output.join("notex_editor_styling_methods.inc"),methods).unwrap();
 let at=source.find("bool Editor::Idle()").unwrap();source.insert_str(at,"#include \"notex_editor_styling_ffi.h\"\n");source.insert_str(0,"#include <exception>\n");
}
pub fn header(output:&Path){
 let path=output.join("Editor.h");let mut source=fs::read_to_string(&path).unwrap();let mut reference=String::new();let mut adapters=String::new();
 for(signature,changed)in[
  ("bool UserVirtualSpace()","bool UserVirtualSpace()const noexcept{return notex_editor_header_predicate(1,static_cast<int>(virtualSpaceOptions));}"),
  ("constexpr bool SynchronousStylingToVisible()","constexpr bool SynchronousStylingToVisible()const noexcept{if(!__builtin_is_constant_evaluated())return notex_editor_header_predicate(0,static_cast<int>(idleStyling));return idleStyling==Scintilla::IdleStyling::None||idleStyling==Scintilla::IdleStyling::AfterVisible;}"),
  ("static std::string_view ViewFromParams(","static std::string_view ViewFromParams(Scintilla::sptr_t pointer,Scintilla::uptr_t length)noexcept{const char*text=CharPtrFromSPtr(pointer);return std::string_view(text,notex_editor_view_length(reinterpret_cast<const unsigned char*>(text),length));}"),
  ("virtual bool SetIdle(bool)","virtual bool SetIdle(bool){return notex_editor_header_predicate(2,0);}")
 ]{
  let start=source.find(signature).expect("original editor semantic header helper");let brace=start+source[start..].find('{').unwrap();let mut depth=0;let mut end=0;for(offset,byte)in source.as_bytes()[brace..].iter().enumerate(){match byte{b'{'=>depth+=1,b'}'=>{depth-=1;if depth==0{end=brace+offset+1;break;}},_=>{}}}assert!(end>brace);
  reference.push_str(&source[start..end]);reference.push('\n');source.replace_range(start..end,changed);adapters.push_str(changed);adapters.push('\n');
 }
 let marker="namespace Scintilla::Internal {";let at=source.find(marker).unwrap()+marker.len();source.insert_str(at,"\nextern \"C\" bool notex_editor_header_predicate(unsigned,int)noexcept;\nextern \"C\" size_t notex_editor_view_length(const unsigned char*,size_t)noexcept;\n");
 fs::write(output.join("notex_reference_editor_styling_header.inc"),reference).unwrap();fs::write(output.join("notex_editor_styling_header_adapter.inc"),adapters).unwrap();fs::write(path,source).unwrap();
}
