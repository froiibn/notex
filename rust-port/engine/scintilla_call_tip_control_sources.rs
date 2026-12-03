use std::{fs,path::{Path,PathBuf}};
fn extract(source:&mut String,signature:&str)->String{
 let first=source.find(signature).unwrap_or_else(||panic!("calltip {signature}"));let end=first+source[first..].find("\n}\n").unwrap()+2;
 let original=source[first..end].to_owned();source.replace_range(first..end,"");original
}
pub fn prepare(repository:&Path,manifest:&Path,output:&Path)->PathBuf{
 let mut header=fs::read_to_string(repository.join("scintilla/src/CallTip.h")).unwrap().replace("\r\n","\n");
 header=header.replace("class CallTip {","class CallTip {\nstruct NotexContext;");
 header=header.replace("assert(start <= end);","assert(__builtin_is_constant_evaluated() ? start <= end : notex_call_tip_chunk_valid(start,end));");
 header.insert_str(0,"#ifndef NOTEX_CALL_TIP_CHUNK_ABI\n#define NOTEX_CALL_TIP_CHUNK_ABI\nextern \"C\" bool notex_call_tip_chunk_valid(size_t,size_t)noexcept;\n#endif\n");
 fs::write(output.join("CallTip.h"),header).unwrap();
 let mut source=fs::read_to_string(manifest.join("engine/scintilla_call_tip.cxx")).unwrap().replace("\r\n","\n");
 source=source.replace("return end - start;","return notex_call_tip_chunk_length(start,end);");
 for signature in ["CallTip::CallTip() noexcept","int CallTip::PaintContents(","void CallTip::PaintCT(","void CallTip::MouseClick(","PRectangle CallTip::CallTipStart(","void CallTip::CallTipCancel()","void CallTip::SetHighlight("]{extract(&mut source,signature);}
 extract(&mut source,"void DrawArrow(");
 let before="using namespace Scintilla::Internal;";let at=source.find(before).unwrap()+before.len();
 let abi=fs::read_to_string(manifest.join("engine/scintilla_call_tip_control_abi.inc")).unwrap();source.insert_str(at,&format!("\n{abi}\n"));
 let marker="// Set the tab size";let at=source.find(marker).unwrap();
 source.insert_str(at,r#"
namespace {
void DrawArrow(Surface*surface,const PRectangle&rc,bool up,ColourRGBA bg,ColourRGBA fore){
 struct Context{Surface*surface;std::exception_ptr failure;};Context c{surface,{}};
 const double rect[]={rc.left,rc.top,rc.right,rc.bottom};
 notex_call_tip_arrow(&c,[](void*opaque,int op,const double*v,unsigned colour)noexcept{
  auto&c=*static_cast<Context*>(opaque);return GuardEngineCallback(c.failure,false,[&]{
   switch(op){
   case 0:c.surface->FillRectangle(PRectangle(v[0],v[1],v[2],v[3]),ColourRGBA(colour));break;
   case 1:{const Point points[]={Point(v[0],v[1]),Point(v[2],v[3]),Point(v[4],v[5])};c.surface->Polygon(points,3,FillStroke(ColourRGBA(colour)));break;}
   default:return false;
   }return true;
  });
 },rect,up,static_cast<unsigned>(bg.AsInteger()),static_cast<unsigned>(fore.AsInteger()));
 if(c.failure)std::rethrow_exception(c.failure);
}
}
"#);
 source.push_str(&fs::read_to_string(manifest.join("engine/scintilla_call_tip_control_methods.inc")).unwrap());
 let path=output.join("notex_scintilla_call_tip.cxx");fs::write(&path,source).unwrap();path
}

pub fn style_adapter(manifest:&Path,output:&Path)->PathBuf{
 let mut source=fs::read_to_string(manifest.join("engine/scintilla_style.cxx")).unwrap().replace("\r\n","\n");
 let original=extract(&mut source,"int DefaultFontSize() noexcept");
 let ctor=extract(&mut source,"Style::Style(const char *fontName_) noexcept");
 fs::write(output.join("notex_reference_style_font_defaults.inc"),format!("{original}\n{ctor}\n")).unwrap();
 let declarations="extern \"C\" int notex_style_default_font_size(bool,int,int)noexcept;\nextern \"C\" int notex_style_scaled_font_size(int,int)noexcept;\n";
 source.insert_str(0,declarations);
 let replacement=r#"int DefaultFontSize()noexcept{
 try{return notex_style_default_font_size(true,Platform::DefaultFontSize(),Style::sensibleFontSize);}
 catch(...){return notex_style_default_font_size(false,0,Style::sensibleFontSize);}
}
"#;
 let at=source.find("namespace {\n").unwrap()+"namespace {\n".len();source.insert_str(at,replacement);
 let ctor="Style::Style(const char*fontName_)noexcept:FontSpecification(fontName_,notex_style_scaled_font_size(DefaultFontSize(),FontSizeMultiplier)){}\n";
 let at=source.rfind("\n}\n").unwrap();source.insert_str(at,ctor);
 fs::write(output.join("notex_style_font_defaults_adapter.inc"),format!("{declarations}{replacement}{ctor}")).unwrap();
 let path=output.join("notex_scintilla_style.cxx");fs::write(&path,source).unwrap();path
}
