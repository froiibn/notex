use std::{fs,path::Path};
pub fn postprocess(generated:&Path,manifest:&Path,output:&Path){
 let mut source=fs::read_to_string(generated).unwrap().replace("\r\n","\n");let ffi=manifest.join("engine/windows_gdi_text_ffi.inc");let callback=manifest.join("engine/windows_gdi_text_callback.inc");for file in [&ffi,&callback]{println!("cargo:rerun-if-changed={}",file.display());}fs::copy(callback,output.join("notex_windows_gdi_text_callback.inc")).unwrap();
 let mut reference=String::new();let mut methods=String::new();
 for(signature,kind,input,font,rect,baseline,text,positions,returned)in[
  ("void SurfaceGDI::DrawTextCommon(",0,"{fuOptions}","font_","rc","ybase","text","nullptr",""),
  ("void SurfaceGDI::DrawTextNoClip(",1,"{static_cast<unsigned>(fore.AsInteger()),static_cast<unsigned>(back.AsInteger())}","font_","rc","ybase","text","nullptr",""),
  ("void SurfaceGDI::DrawTextClipped(",2,"{static_cast<unsigned>(fore.AsInteger()),static_cast<unsigned>(back.AsInteger())}","font_","rc","ybase","text","nullptr",""),
  ("void SurfaceGDI::DrawTextTransparent(",3,"{static_cast<unsigned>(fore.AsInteger())}","font_","rc","ybase","text","nullptr",""),
  ("void SurfaceGDI::MeasureWidths(",4,"{}","font_","{}","0","text","positions",""),
  ("XYPOSITION SurfaceGDI::WidthText(",5,"{}","font_","{}","0","text","nullptr","return result;"),
  ("void SurfaceGDI::DrawTextCommonUTF8(",6,"{fuOptions}","font_","rc","ybase","text","nullptr",""),
  ("void SurfaceGDI::DrawTextNoClipUTF8(",7,"{static_cast<unsigned>(fore.AsInteger()),static_cast<unsigned>(back.AsInteger())}","font_","rc","ybase","text","nullptr",""),
  ("void SurfaceGDI::DrawTextClippedUTF8(",8,"{static_cast<unsigned>(fore.AsInteger()),static_cast<unsigned>(back.AsInteger())}","font_","rc","ybase","text","nullptr",""),
  ("void SurfaceGDI::DrawTextTransparentUTF8(",9,"{static_cast<unsigned>(fore.AsInteger())}","font_","rc","ybase","text","nullptr",""),
  ("void SurfaceGDI::MeasureWidthsUTF8(",10,"{}","font_","{}","0","text","positions",""),
  ("XYPOSITION SurfaceGDI::WidthTextUTF8(",11,"{}","font_","{}","0","text","nullptr","return result;"),
  ("XYPOSITION SurfaceGDI::Ascent(",12,"{}","font_","{}","0","{}","nullptr","return result;"),
  ("XYPOSITION SurfaceGDI::Descent(",13,"{}","font_","{}","0","{}","nullptr","return result;"),
  ("XYPOSITION SurfaceGDI::InternalLeading(",14,"{}","font_","{}","0","{}","nullptr","return result;"),
  ("XYPOSITION SurfaceGDI::Height(",15,"{}","font_","{}","0","{}","nullptr","return result;"),
  ("XYPOSITION SurfaceGDI::AverageCharWidth(",16,"{}","font_","{}","0","{}","nullptr","return result;"),
  ("void SurfaceGDI::SetClip(",17,"{}","nullptr","rc","0","{}","nullptr",""),
  ("void SurfaceGDI::PopClip()",18,"{}","nullptr","{}","0","{}","nullptr",""),
  ("void SurfaceGDI::FlushCachedState()",19,"{}","nullptr","{}","0","{}","nullptr",""),
  ("int SurfaceGDI::DeviceHeightFont(",20,"{points}","nullptr","{}","0","{}","nullptr","return static_cast<int>(result);")
 ]{
  let start=source.find(signature).expect("original GDI text member");let brace=start+source[start..].find('{').unwrap();let end=brace+source[brace..].find("\n}").unwrap()+2;reference.push_str(&source[start..end]);reference.push('\n');
  let rect=if rect=="{}"{"PRectangle{}"}else{rect};
  let body=format!("\n const Font*const notexFont={font};const PRectangle notexRect={rect};const double notexBaseline={baseline};const std::string_view notexText={text};\n#include \"notex_windows_gdi_text_callback.inc\"\n const NotexGDITextValue input{input};const double result=notex_windows_gdi_text(&context,{kind},&input,notexText.data(),notexText.length(),{positions},callback);if(context.failure)std::rethrow_exception(context.failure);{returned}\n");
  let method=format!("{}{}\n}}\n",&source[start..brace+1],body);source.replace_range(start..end,&method);methods.push_str(&method);
 }
 let start=source.find("std::unique_ptr<IScreenLineLayout> SurfaceGDI::Layout(").unwrap();let brace=start+source[start..].find('{').unwrap();let end=brace+source[brace..].find("\n}").unwrap()+2;reference.push_str(&source[start..end]);reference.push('\n');let method=format!("{}return std::unique_ptr<IScreenLineLayout>(static_cast<IScreenLineLayout*>(notex_windows_gdi_layout()));}}",&source[start..brace+1]);source.replace_range(start..end,&method);fs::write(output.join("notex_windows_gdi_layout_adapter.inc"),method).unwrap();
 fs::write(output.join("notex_reference_windows_gdi_text.inc"),reference).unwrap();fs::write(output.join("notex_windows_gdi_text_methods.inc"),methods).unwrap();let at=source.find("int SurfaceGDI::DeviceHeightFont(").unwrap();source.insert_str(at,&fs::read_to_string(ffi).unwrap());source.insert_str(0,"#include <exception>\n");fs::write(generated,source).unwrap();
}
