use std::{fs,path::Path};
fn replace(source:&mut String,signature:&str,replacement:&str)->String{
 let start=source.find(signature).expect("original editor header policy");
 let brace=start+source[start..].find('{').unwrap();let mut depth=0;let mut end=0;
 for(offset,byte)in source.as_bytes()[brace..].iter().enumerate(){match byte{b'{'=>depth+=1,b'}'=>{depth-=1;if depth==0{end=brace+offset+1;break;}},_=>{}}}
 assert!(end>brace);let original=source[start..end].to_owned();source.replace_range(start..end,replacement);original
}
pub fn header(repository:&Path,manifest:&Path,output:&Path){
 let path=repository.join("scintilla/src/Editor.h");println!("cargo:rerun-if-changed={}",path.display());
 let mut source=fs::read_to_string(path).unwrap().replace("\r\n","\n");
 let mut work=source[source.find("class WorkNeeded {").unwrap()..].to_owned();let work_end=work.find("\n};").unwrap()+3;work.truncate(work_end);
 fs::write(output.join("notex_reference_work_needed.inc"),&work).unwrap();
 let changed=r#"class WorkNeeded {
public:
 enum WorkItems items;Sci::Position upTo;
 WorkNeeded()noexcept{Reset();}
 void Reset()noexcept{NotexEditorHeaderPair value;notex_editor_work_needed(false,0,0,0,0,&value);items=static_cast<WorkItems>(value.b);upTo=value.a;}
 void Need(WorkItems requested,Sci::Position position)noexcept{NotexEditorHeaderPair value;notex_editor_work_needed(true,static_cast<int>(items),upTo,static_cast<int>(requested),position,&value);upTo=value.a;items=static_cast<WorkItems>(value.b);}
}"#;
 replace(&mut source,"class WorkNeeded {",changed);
 let mut pending=source[source.find("struct WrapPending {").unwrap()..].to_owned();let end=pending.find("\n};").unwrap()+3;pending.truncate(end);
 fs::write(output.join("notex_reference_wrap_pending.inc"),&pending).unwrap();
 let changed=r#"struct WrapPending {
 enum{lineLarge=0x7ffffff};Sci::Line start,end;
 WrapPending()noexcept{Reset();}
 void Reset()noexcept{NotexEditorHeaderPair value;notex_editor_wrap_pending(0,0,0,0,0,&value);start=value.a;end=value.b;}
 void Wrapped(Sci::Line line)noexcept{NotexEditorHeaderPair value;notex_editor_wrap_pending(1,start,end,line,0,&value);start=value.a;}
 bool NeedsWrap()const noexcept{NotexEditorHeaderPair value;notex_editor_wrap_pending(2,start,end,0,0,&value);return value.changed!=0;}
 bool AddRange(Sci::Line first,Sci::Line last)noexcept{NotexEditorHeaderPair value;notex_editor_wrap_pending(3,start,end,first,last,&value);start=value.a;end=value.b;return value.changed!=0;}
}"#;
 replace(&mut source,"struct WrapPending {",changed);
 let appearance=manifest.join("engine/editor_set_appearance.inc");let ffi=manifest.join("engine/editor_policy_header_ffi.inc");
 for file in [&appearance,&ffi]{println!("cargo:rerun-if-changed={}",file.display());}
 let native=fs::read_to_string(appearance).unwrap();
 let original=replace(&mut source,"bool SetAppearance(",&native);fs::write(output.join("notex_reference_set_appearance.inc"),original).unwrap();
 for(signature,name,changed)in [
 ("Point PointFromParameters(","point_parameters","Point PointFromParameters(Scintilla::uptr_t wParam,Scintilla::sptr_t lParam)const noexcept{double point[2];notex_editor_point_parameters(wParam,lParam,vs.ExternalMarginWidth(),point);return Point(point[0],point[1]);}"),
 ("static constexpr std::optional<FoldLevel> OptionalFoldLevel(","optional_fold","static constexpr std::optional<FoldLevel> OptionalFoldLevel(Scintilla::sptr_t value){if(!__builtin_is_constant_evaluated()){int level=0;if(notex_editor_optional_fold(value,&level))return static_cast<FoldLevel>(level);return std::nullopt;}if(value>=0)return static_cast<FoldLevel>(value);return std::nullopt;}"),
 ("bool operator==(const XYScrollPosition &other)","scroll_equal","bool operator==(const XYScrollPosition &other)const noexcept{return notex_editor_scroll_equal(xOffset,topLine,other.xOffset,other.topLine);}"),
 ("constexpr XYScrollOptions operator|(","scroll_or","constexpr XYScrollOptions operator|(XYScrollOptions a,XYScrollOptions b)noexcept{if(!__builtin_is_constant_evaluated())return static_cast<XYScrollOptions>(notex_editor_scroll_or(static_cast<int>(a),static_cast<int>(b)));return static_cast<XYScrollOptions>(static_cast<int>(a)|static_cast<int>(b));}")
 ]{let original=replace(&mut source,signature,changed);fs::write(output.join(format!("notex_reference_{name}.inc")),original).unwrap();fs::write(output.join(format!("notex_{name}_adapter.inc")),changed).unwrap();}
 let marker="namespace Scintilla::Internal {";let at=source.find(marker).unwrap()+marker.len();let ffi=fs::read_to_string(ffi).unwrap();source.insert_str(at,&format!("\n{ffi}\n"));source.insert_str(0,"#include <exception>\n");
 fs::write(output.join("Editor.h"),source).unwrap();
 fs::write(output.join("notex_work_needed_adapter.inc"),extract(&fs::read_to_string(output.join("Editor.h")).unwrap(),"class WorkNeeded {")).unwrap();
 fs::write(output.join("notex_wrap_pending_adapter.inc"),extract(&fs::read_to_string(output.join("Editor.h")).unwrap(),"struct WrapPending {")).unwrap();
}
fn extract(source:&str,signature:&str)->String{let start=source.find(signature).unwrap();let end=start+source[start..].find("\n};").unwrap()+3;source[start..end].to_owned()}
