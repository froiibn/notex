use std::{fs,path::Path};
fn replace(source:&mut String,signature:&str,changed:&str)->String{let start=source.find(signature).expect("original D2D state policy");let brace=start+source[start..].find('{').unwrap();let mut depth=0;let mut end=0;for(offset,byte)in source.as_bytes()[brace..].iter().enumerate(){match byte{b'{'=>depth+=1,b'}'=>{depth-=1;if depth==0{end=brace+offset+1;break;}},_=>{}}}assert!(end>brace);let original=source[start..end].to_owned();source.replace_range(start..end,changed);original}
pub fn postprocess(generated:&Path,manifest:&Path,output:&Path){
 let mut source=fs::read_to_string(generated).unwrap().replace("\r\n","\n");let callback=manifest.join("engine/windows_d2d_state_callback.inc");let ffi=manifest.join("engine/windows_d2d_state_ffi.inc");for file in [&callback,&ffi]{println!("cargo:rerun-if-changed={}",file.display());}fs::copy(callback,output.join("notex_windows_d2d_state_callback.inc")).unwrap();
 let at=source.find("constexpr D2D1_TEXT_ANTIALIAS_MODE DWriteMapFontQuality(").unwrap();source.insert_str(at,&fs::read_to_string(ffi).unwrap());let start=source.find("constexpr D2D1_TEXT_ANTIALIAS_MODE DWriteMapFontQuality(").unwrap();let brace=start+source[start..].find('{').unwrap();source.insert_str(brace+1,"if(!__builtin_is_constant_evaluated())return static_cast<D2D1_TEXT_ANTIALIAS_MODE>(notex_windows_d2d_quality(static_cast<unsigned>(extraFontFlag)));\n");
 source=source.replace("SurfaceD2D() noexcept = default;","SurfaceD2D()noexcept{clipsActive=notex_windows_d2d_default(0);fontQuality=static_cast<FontQuality>(notex_windows_d2d_default(1));logPixelsY=notex_windows_d2d_default(2);deviceScaleFactor=notex_windows_d2d_default(3);}");
 let mut reference=String::new();let mut methods=String::new();
 for(signature,kind,input,compatible,window,sid,mode,scale,result)in[
  ("SurfaceD2D::SurfaceD2D(ID2D1RenderTarget",0,"{width,height,logPixelsY_}","pRenderTargetCompatible","nullptr","nullptr","mode_","nullptr",""),
  ("void SurfaceD2D::Clear()",1,"{}","nullptr","nullptr","nullptr","{}","nullptr",""),
  ("void SurfaceD2D::SetScale(",2,"{}","nullptr","wid","nullptr","{}","nullptr",""),
  ("int SurfaceD2D::SupportsFeature(",3,"{static_cast<int>(feature)}","nullptr","nullptr","nullptr","{}","nullptr","return static_cast<int>(result);"),
  ("bool SurfaceD2D::Initialised()",4,"{}","nullptr","nullptr","nullptr","{}","nullptr","return result!=0;"),
  ("void SurfaceD2D::Init(WindowID",5,"{}","nullptr","wid","nullptr","{}","nullptr",""),
  ("void SurfaceD2D::Init(SurfaceID",6,"{}","nullptr","wid","sid","{}","nullptr",""),
  ("void SurfaceD2D::D2DPenColourAlpha(",7,"{static_cast<unsigned>(fore.AsInteger())}","nullptr","nullptr","nullptr","{}","nullptr",""),
  ("void SurfaceD2D::SetFontQuality(",8,"{static_cast<int>(extraFontFlag)}","nullptr","nullptr","nullptr","{}","nullptr",""),
  ("void SurfaceD2D::SetDeviceScaleFactor(",9,"{}","nullptr","nullptr","nullptr","{}","pD2D1RenderTarget",""),
  ("int SurfaceD2D::PixelDivisions()",10,"{}","nullptr","nullptr","nullptr","{}","nullptr","return static_cast<int>(result);"),
  ("int SurfaceD2D::DeviceHeightFont(",11,"{points}","nullptr","nullptr","nullptr","{}","nullptr","return static_cast<int>(result);"),
  ("void SurfaceD2D::SetClip(",12,"{0,0,0,0,0,0,rc}","nullptr","nullptr","nullptr","{}","nullptr",""),
  ("void SurfaceD2D::PopClip()",13,"{}","nullptr","nullptr","nullptr","{}","nullptr",""),
  ("void SurfaceD2D::FlushDrawing()",14,"{}","nullptr","nullptr","nullptr","{}","nullptr","")
 ]{let start=source.find(signature).unwrap();let brace=start+source[start..].find('{').unwrap();let head=source[start..brace+1].to_owned();let body=format!("\n const auto notexCompatible={compatible};const WindowID notexWindow={window};const SurfaceID notexSID={sid};const SurfaceMode notexMode={mode};const ID2D1RenderTarget*const notexScale={scale};\n#include \"notex_windows_d2d_state_callback.inc\"\n const NotexD2DStateValue input{input};const auto result=notex_windows_d2d_state(&context,{kind},&input,callback);if(context.failure)std::rethrow_exception(context.failure);{result}\n}}\n");let changed=format!("{head}{body}");reference.push_str(&replace(&mut source,signature,&changed));reference.push('\n');methods.push_str(&changed);}
 fs::write(output.join("notex_reference_windows_d2d_state.inc"),reference).unwrap();fs::write(output.join("notex_windows_d2d_state_methods.inc"),methods).unwrap();let mut original=source.clone();let quality=replace(&mut original,"constexpr D2D1_TEXT_ANTIALIAS_MODE DWriteMapFontQuality(","");fs::write(output.join("notex_windows_d2d_quality_adapter.inc"),quality).unwrap();source.insert_str(0,"#include <exception>\n");fs::write(generated,source).unwrap();
}
