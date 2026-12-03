use std::{fs,path::Path};
fn replace(source:&mut String,signature:&str,changed:&str)->String{let start=source.find(signature).expect("original GDI state policy");let brace=start+source[start..].find('{').unwrap();let mut depth=0;let mut end=0;for(offset,byte)in source.as_bytes()[brace..].iter().enumerate(){match byte{b'{'=>depth+=1,b'}'=>{depth-=1;if depth==0{end=brace+offset+1;break;}},_=>{}}}assert!(end>brace);let original=source[start..end].to_owned();source.replace_range(start..end,changed);original}
pub fn postprocess(generated:&Path,manifest:&Path,output:&Path){
 let mut source=fs::read_to_string(generated).unwrap().replace("\r\n","\n");
 let support_start=source.find("constexpr Supports SupportsGDI[]").unwrap();let support_end=support_start+source[support_start..].find("\n};").unwrap()+3;fs::write(output.join("notex_reference_windows_gdi_supports.inc"),&source[support_start..support_end]).unwrap();
 let mut pristine=source.clone();let quality=replace(&mut pristine,"constexpr BYTE Win32MapFontQuality(","");fs::write(output.join("notex_reference_windows_gdi_quality.inc"),quality).unwrap();
 let ffi=manifest.join("engine/windows_gdi_state_ffi.inc");let callback=manifest.join("engine/windows_gdi_state_callback.inc");for file in [&ffi,&callback]{println!("cargo:rerun-if-changed={}",file.display());}
 fs::copy(&callback,output.join("notex_windows_gdi_state_callback.inc")).unwrap();let at=source.find("constexpr BYTE Win32MapFontQuality(").unwrap();source.insert_str(at,&fs::read_to_string(ffi).unwrap());
 let signature="constexpr BYTE Win32MapFontQuality(";let start=source.find(signature).unwrap();let brace=start+source[start..].find('{').unwrap();source.insert_str(brace+1,"\n if(!__builtin_is_constant_evaluated())return static_cast<BYTE>(notex_windows_gdi_font_quality(static_cast<unsigned>(extraFontFlag)));\n");
 let log=replace(&mut source,"void SetLogFont(","void SetLogFont(LOGFONTW&lf,const char*faceName,CharacterSet characterSet,XYPOSITION size,FontWeight weight,bool italic,FontQuality quality){lf=LOGFONTW();NotexGDILogFont value;notex_windows_gdi_log_font(std::lround(size),static_cast<int>(weight),static_cast<int>(characterSet),italic,static_cast<unsigned>(quality),&value);lf.lfHeight=value.height;lf.lfWeight=value.weight;lf.lfItalic=static_cast<BYTE>(value.italic);lf.lfCharSet=static_cast<BYTE>(value.charset);lf.lfQuality=static_cast<BYTE>(value.quality);UTF16FromUTF8(faceName,lf.lfFaceName,LF_FACESIZE);}");fs::write(output.join("notex_reference_windows_gdi_log_font.inc"),log).unwrap();
 source=source.replace("SurfaceGDI() noexcept = default;","SurfaceGDI()noexcept{logPixelsY=notex_windows_gdi_default_dpi();}");
 source=source.replace("if (hfont)\n\t\t\t::DeleteObject(hfont);","if(notex_windows_gdi_font_owned(reinterpret_cast<uintptr_t>(hfont)))::DeleteObject(hfont);");
 let clone=replace(&mut source,"[[nodiscard]] HFONT HFont()",r#"[[nodiscard]] HFONT HFont()const noexcept override{
 struct Context{const FontGDI&font;LOGFONTW data{};HFONT result{};}context{*this};
 const auto call=[](void*opaque,unsigned operation,ptrdiff_t*out)noexcept{auto&state=*static_cast<Context*>(opaque);switch(operation){case 0:*out=::GetObjectW(state.font.hfont,sizeof(state.data),&state.data);break;case 1:state.result=::CreateFontIndirectW(&state.data);break;}return true;};
 notex_windows_gdi_font_copy(&context,call);return context.result;
}"#);fs::write(output.join("notex_reference_windows_gdi_font_copy.inc"),clone).unwrap();
 let mut reference=String::new();let mut methods=String::new();
 for(signature,kind,input,compatible,window,sid,mode,font,returned)in[
  ("SurfaceGDI::SurfaceGDI(HDC",0,"{width,height,logPixelsY_}","hdcCompatible","nullptr","nullptr","mode_","nullptr",""),
  ("void SurfaceGDI::Clear()",1,"{}","nullptr","nullptr","nullptr","{}","nullptr",""),
  ("int SurfaceGDI::SupportsFeature(",2,"{static_cast<int>(feature)}","nullptr","nullptr","nullptr","{}","nullptr","return static_cast<int>(result);"),
  ("bool SurfaceGDI::Initialised()",3,"{}","nullptr","nullptr","nullptr","{}","nullptr","return result!=0;"),
  ("void SurfaceGDI::Init(WindowID",4,"{}","nullptr","wid","nullptr","{}","nullptr",""),
  ("void SurfaceGDI::Init(SurfaceID",5,"{}","nullptr","wid","sid","{}","nullptr",""),
  ("void SurfaceGDI::PenColour(",6,"{static_cast<unsigned>(fore.AsInteger()),0,0,0,widthStroke}","nullptr","nullptr","nullptr","{}","nullptr",""),
  ("void SurfaceGDI::BrushColour(",7,"{static_cast<unsigned>(back.AsInteger())}","nullptr","nullptr","nullptr","{}","nullptr",""),
  ("void SurfaceGDI::SetFont(",8,"{}","nullptr","nullptr","nullptr","{}","font_",""),
  ("int SurfaceGDI::PixelDivisions()",9,"{}","nullptr","nullptr","nullptr","{}","nullptr","return static_cast<int>(result);")
 ]{
  let start=source.find(signature).expect("original GDI state member");let brace=start+source[start..].find('{').unwrap();let end=brace+source[brace..].find("\n}").unwrap()+2;reference.push_str(&source[start..end]);reference.push('\n');
  let body=format!("\n const HDC notexCompatible={compatible};const WindowID notexWindow={window};const SurfaceID notexSID={sid};const SurfaceMode notexMode={mode};const Font*const notexFont={font};\n#include \"notex_windows_gdi_state_callback.inc\"\n const NotexGDIStateValue input{input};const auto result=notex_windows_gdi_state(&context,{kind},&input,callback);if(context.failure)std::rethrow_exception(context.failure);{returned}\n");
  let method=format!("{}{}\n}}\n",&source[start..brace+1],body);source.replace_range(start..end,&method);methods.push_str(&method);
 }
 fs::write(output.join("notex_reference_windows_gdi_state.inc"),reference).unwrap();fs::write(output.join("notex_windows_gdi_state_methods.inc"),methods).unwrap();
 for(signature,name)in[("constexpr BYTE Win32MapFontQuality(","quality"),("void SetLogFont(","log_font"),("[[nodiscard]] HFONT HFont()","font_copy")]{let mut fixture=source.clone();let body=replace(&mut fixture,signature,"");fs::write(output.join(format!("notex_windows_gdi_{name}_adapter.inc")),body).unwrap();}
 source.insert_str(0,"#include <exception>\n");fs::write(generated,source).unwrap();
}
