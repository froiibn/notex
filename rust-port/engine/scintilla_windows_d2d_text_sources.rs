use std::{fs,path::Path};
fn replace(source:&mut String,signature:&str,changed:&str)->String{let start=source.find(signature).expect("original D2D text policy");let brace=start+source[start..].find('{').unwrap();let mut depth=0;let mut end=0;for(offset,byte)in source.as_bytes()[brace..].iter().enumerate(){match byte{b'{'=>depth+=1,b'}'=>{depth-=1;if depth==0{end=brace+offset+1;break;}},_=>{}}}assert!(end>brace);let original=source[start..end].to_owned();source.replace_range(start..end,changed);original}
pub fn postprocess(generated:&Path,manifest:&Path,output:&Path){
 let mut source=fs::read_to_string(generated).unwrap().replace("\r\n","\n");for name in["text_callback","clusters_body"]{let file=manifest.join(format!("engine/windows_d2d_{name}.inc"));println!("cargo:rerun-if-changed={}",file.display());fs::copy(file,output.join(format!("notex_windows_d2d_{name}.inc"))).unwrap();}
 let mut reference=String::new();let mut methods=String::new();for(signature,kind,input,font,rect,baseline,text,positions,result)in[
  ("void SurfaceD2D::DrawTextCommon(",0,"{codePageOverride,fuOptions}","font_","rc","ybase","text","nullptr",""),
  ("void SurfaceD2D::DrawTextNoClip(",1,"{static_cast<unsigned>(fore.AsInteger()),static_cast<unsigned>(back.AsInteger())}","font_","rc","ybase","text","nullptr",""),
  ("void SurfaceD2D::DrawTextClipped(",2,"{static_cast<unsigned>(fore.AsInteger()),static_cast<unsigned>(back.AsInteger())}","font_","rc","ybase","text","nullptr",""),
  ("void SurfaceD2D::DrawTextTransparent(",3,"{static_cast<unsigned>(fore.AsInteger())}","font_","rc","ybase","text","nullptr",""),
  ("void SurfaceD2D::MeasureWidths(",4,"{}","font_","{}","0","text","positions",""),
  ("XYPOSITION SurfaceD2D::WidthText(",5,"{}","font_","{}","0","text","nullptr","return result;"),
  ("void SurfaceD2D::DrawTextNoClipUTF8(",7,"{static_cast<unsigned>(fore.AsInteger()),static_cast<unsigned>(back.AsInteger())}","font_","rc","ybase","text","nullptr",""),
  ("void SurfaceD2D::DrawTextClippedUTF8(",8,"{static_cast<unsigned>(fore.AsInteger()),static_cast<unsigned>(back.AsInteger())}","font_","rc","ybase","text","nullptr",""),
  ("void SurfaceD2D::DrawTextTransparentUTF8(",9,"{static_cast<unsigned>(fore.AsInteger())}","font_","rc","ybase","text","nullptr",""),
  ("void SurfaceD2D::MeasureWidthsUTF8(",10,"{}","font_","{}","0","text","positions",""),
  ("XYPOSITION SurfaceD2D::WidthTextUTF8(",11,"{}","font_","{}","0","text","nullptr","return result;"),
  ("XYPOSITION SurfaceD2D::Ascent(",12,"{}","font_","{}","0","{}","nullptr","return result;"),
  ("XYPOSITION SurfaceD2D::Descent(",13,"{}","font_","{}","0","{}","nullptr","return result;"),
  ("XYPOSITION SurfaceD2D::InternalLeading(",14,"{}","font_","{}","0","{}","nullptr","return result;"),
  ("XYPOSITION SurfaceD2D::Height(",15,"{}","font_","{}","0","{}","nullptr","return result;"),
  ("XYPOSITION SurfaceD2D::AverageCharWidth(",16,"{}","font_","{}","0","{}","nullptr","return result;")
 ]{let rect=if rect=="{}"{"PRectangle()"}else{rect};let start=source.find(signature).unwrap();let brace=start+source[start..].find('{').unwrap();let head=source[start..brace+1].to_owned();let changed=format!("{head}\n const Font*const notexFont={font};const PRectangle notexRect={rect};const double notexBaseline={baseline};const std::string_view notexText={text};\n#include \"notex_windows_d2d_text_callback.inc\"\n const NotexD2DTextValue input{input};const auto result=notex_windows_d2d_text(&context,{kind},&input,notexText.data(),notexText.size(),{positions},callback);if(context.failure)std::rethrow_exception(context.failure);{result}\n}}\n");reference.push_str(&replace(&mut source,signature,&changed));reference.push('\n');methods.push_str(&changed);}
 let clusters=replace(&mut source,"HRESULT MeasurePositions(","HRESULT MeasurePositions(TextPositions&poses,const TextWide&tbuf,IDWriteTextFormat*pTextFormat){\n#include \"notex_windows_d2d_clusters_body.inc\"\n}");reference.push_str(&clusters);fs::write(output.join("notex_reference_windows_d2d_clusters.inc"),clusters).unwrap();
 fs::write(output.join("notex_reference_windows_d2d_text.inc"),reference).unwrap();fs::write(output.join("notex_windows_d2d_text_methods.inc"),methods).unwrap();let at=source.find("void SurfaceD2D::DrawTextCommon(").unwrap();source.insert_str(at,"struct NotexD2DTextValue{ptrdiff_t a=0,b=0,c=0,d=0;double x=0,y=0;PRectangle rect{};};static_assert(sizeof(NotexD2DTextValue)==80);\nextern \"C\" double notex_windows_d2d_text(void*,unsigned,const NotexD2DTextValue*,const char*,size_t,double*,bool(*)(void*,unsigned,NotexD2DTextValue*)noexcept)noexcept;\nextern \"C\" int notex_windows_d2d_clusters(void*,bool(*)(void*,unsigned,NotexD2DTextValue*)noexcept)noexcept;\nHRESULT MeasurePositions(TextPositions&,const TextWide&,IDWriteTextFormat*);\n");fs::write(generated,source).unwrap();
}



