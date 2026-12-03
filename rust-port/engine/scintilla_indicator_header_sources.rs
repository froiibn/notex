use std::{fs,path::{Path,PathBuf}};
const FFI:&str="extern \"C\" unsigned long long notex_indicator_default(unsigned)noexcept;\nextern \"C\" double notex_indicator_stroke_default()noexcept;\nextern \"C\" bool notex_indicator_header_compare(unsigned,int,unsigned,int,unsigned)noexcept;\nextern \"C\" bool notex_indicator_header_set_changed(unsigned,unsigned,unsigned)noexcept;\n";
fn replace(source:&mut String,signature:&str,changed:&str)->String{let start=source.find(signature).expect("original indicator policy");let brace=start+source[start..].find('{').unwrap();let mut depth=0;let mut end=0;for(offset,byte)in source.as_bytes()[brace..].iter().enumerate(){match byte{b'{'=>depth+=1,b'}'=>{depth-=1;if depth==0{end=brace+offset+1;break;}},_=>{}}}assert!(end>brace);let original=source[start..end].to_owned();source.replace_range(start..end,changed);original}
pub fn header(repository:&Path,output:&Path){
 let path=repository.join("scintilla/src/Indicator.h");println!("cargo:rerun-if-changed={}",path.display());let mut source=fs::read_to_string(path).unwrap().replace("\r\n","\n");
 let start=source.find("struct StyleAndColour {").unwrap();let end=source.rfind("\n}\n").unwrap();fs::write(output.join("notex_reference_indicator_header.inc"),&source[start..end]).unwrap();
 replace(&mut source,"StyleAndColour() noexcept", "StyleAndColour()noexcept:style(static_cast<Scintilla::IndicatorStyle>(notex_indicator_default(0))),fore(static_cast<int>(notex_indicator_default(1))){}");
 replace(&mut source,"bool operator==(const StyleAndColour &other)","bool operator==(const StyleAndColour&other)const noexcept{return notex_indicator_header_compare(0,static_cast<int>(style),static_cast<unsigned>(fore.AsInteger()),static_cast<int>(other.style),static_cast<unsigned>(other.fore.AsInteger()));}");
 replace(&mut source,"Indicator() noexcept", "Indicator()noexcept:under(notex_indicator_default(2)!=0),fillAlpha(static_cast<int>(notex_indicator_default(3))),outlineAlpha(static_cast<int>(notex_indicator_default(4))),attributes(static_cast<Scintilla::IndicFlag>(notex_indicator_default(5))){}");
 source=source.replace("XYPOSITION strokeWidth = 1.0f;","XYPOSITION strokeWidth = notex_indicator_stroke_default();");
 source=source.replace("attributes(Scintilla::IndicFlag::None)","attributes(static_cast<Scintilla::IndicFlag>(notex_indicator_default(5)))");
 replace(&mut source,"bool IsDynamic()","bool IsDynamic()const noexcept{return notex_indicator_header_compare(1,static_cast<int>(sacNormal.style),static_cast<unsigned>(sacNormal.fore.AsInteger()),static_cast<int>(sacHover.style),static_cast<unsigned>(sacHover.fore.AsInteger()));}");
 replace(&mut source,"bool OverridesTextFore()","bool OverridesTextFore()const noexcept{return notex_indicator_header_compare(2,static_cast<int>(sacNormal.style),0,static_cast<int>(sacHover.style),0);}");
 let at=source.find("struct StyleAndColour {").unwrap();source.insert_str(at,FFI);fs::write(output.join("Indicator.h"),&source).unwrap();let end=source.rfind("\n}\n").unwrap();fs::write(output.join("notex_indicator_header_adapter.inc"),&source[at..end]).unwrap();
}
pub fn adapter(repository:&Path,manifest:&Path,output:&Path)->PathBuf{
 let path=manifest.join("engine/scintilla_indicator.cxx");println!("cargo:rerun-if-changed={}",path.display());let mut source=fs::read_to_string(path).unwrap().replace("\r\n","\n");
 let mut original=fs::read_to_string(repository.join("scintilla/src/Indicator.cxx")).unwrap().replace("\r\n","\n");let mut reference=String::new();let mut methods=String::new();
 for(signature,changed)in[
 ("bool Indicator::SetStyle(","bool Indicator::SetStyle(Scintilla::IndicatorStyle style)noexcept{const bool changed=notex_indicator_header_set_changed(static_cast<unsigned>(sacNormal.style),static_cast<unsigned>(sacHover.style),static_cast<unsigned>(style));sacNormal.style=style;sacHover.style=style;return changed;}"),
 ("bool Indicator::SetFore(","bool Indicator::SetFore(ColourRGBA fore)noexcept{const bool changed=notex_indicator_header_set_changed(static_cast<unsigned>(sacNormal.fore.AsInteger()),static_cast<unsigned>(sacHover.fore.AsInteger()),static_cast<unsigned>(fore.AsInteger()));sacNormal.fore=fore;sacHover.fore=fore;return changed;}")
 ]{replace(&mut source,signature,changed);reference.push_str(&replace(&mut original,signature,""));reference.push('\n');methods.push_str(changed);methods.push('\n');}
 fs::write(output.join("notex_reference_indicator_header_setters.inc"),reference).unwrap();fs::write(output.join("notex_indicator_header_setters_adapter.inc"),methods).unwrap();let output=output.join("notex_scintilla_indicator.cxx");fs::write(&output,source).unwrap();output
}
