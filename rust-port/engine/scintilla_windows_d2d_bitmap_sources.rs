use std::{fs,path::Path};
fn replace(source:&mut String,signature:&str,changed:&str)->String{let start=source.find(signature).expect("original D2D bitmap policy");let brace=start+source[start..].find('{').unwrap();let mut depth=0;let mut end=0;for(offset,byte)in source.as_bytes()[brace..].iter().enumerate(){match byte{b'{'=>depth+=1,b'}'=>{depth-=1;if depth==0{end=brace+offset+1;break;}},_=>{}}}assert!(end>brace);let original=source[start..end].to_owned();source.replace_range(start..end,changed);original}
pub fn postprocess(generated:&Path,manifest:&Path,output:&Path){
 let mut source=fs::read_to_string(generated).unwrap().replace("\r\n","\n");let callback=manifest.join("engine/windows_d2d_bitmap_callback.inc");println!("cargo:rerun-if-changed={}",callback.display());fs::copy(callback,output.join("notex_windows_d2d_bitmap_callback.inc")).unwrap();
 let mut reference=String::new();for(signature,kind,init,other,stops)in[
  ("void SurfaceD2D::FillRectangle(PRectangle rc, Surface",7,"request.rect=rc;","&surfacePattern","nullptr"),
  ("void SurfaceD2D::GradientRectangle(",10,"request.rect=rc;request.options=static_cast<unsigned>(options);","nullptr","&stops"),
  ("void SurfaceD2D::DrawRGBAImage(",11,"request.rect=rc;request.imageWidth=width;request.imageHeight=height;request.pixels=pixelsImage;","nullptr","nullptr"),
  ("void SurfaceD2D::Stadium(",13,"request.rect=rc;request.options=static_cast<unsigned>(ends);request.fill=static_cast<unsigned>(fillStroke.fill.colour.AsInteger());request.stroke=static_cast<unsigned>(fillStroke.stroke.colour.AsInteger());request.width=fillStroke.stroke.width;","nullptr","nullptr"),
  ("void SurfaceD2D::Copy(",14,"request.rect=rc;request.start=from;","&surfaceSource","nullptr")
 ]{let start=source.find(signature).unwrap();let brace=start+source[start..].find('{').unwrap();let head=source[start..brace+1].to_owned();let changed=format!("{head}\n NotexD2DDrawRequest request;{init}Surface*const notexOther={other};const std::vector<ColourStop>*const notexStops={stops};\n#include \"notex_windows_d2d_bitmap_callback.inc\"\n notex_windows_d2d_bitmap(&context,{kind},&request,callback);if(context.failure)std::rethrow_exception(context.failure);\n}}\n");reference.push_str(&replace(&mut source,signature,&changed));reference.push('\n');}
 fs::write(output.join("notex_reference_windows_d2d_bitmap.inc"),reference).unwrap();let at=source.find("void SurfaceD2D::FillRectangle(PRectangle rc, Surface").unwrap();source.insert_str(at,"extern \"C\" bool notex_windows_d2d_bitmap(void*,unsigned,const NotexD2DDrawRequest*,bool(*)(void*,unsigned,NotexD2DDrawValue*)noexcept)noexcept;\n");
 let mut scalar_reference=String::new();for(signature,body)in[
  ("constexpr D2D1_RECT_F RectangleFromPRectangle(","const double input[]={rc.left,rc.top,rc.right,rc.bottom};float out[4]{};notex_windows_d2d_scalars(0,input,out,0);return {out[0],out[1],out[2],out[3]};"),
  ("constexpr D2D1_POINT_2F DPointFromPoint(","const double input[]={point.x,point.y};float out[4]{};notex_windows_d2d_scalars(1,input,out,0);return {out[0],out[1]};"),
  ("constexpr D2D1_RECT_F RectangleInset(","const double input[]={rect.left,rect.top,rect.right,rect.bottom,inset};float out[4]{};notex_windows_d2d_scalars(2,input,out,0);return {out[0],out[1],out[2],out[3]};"),
  ("constexpr D2D_COLOR_F ColorFromColourAlpha(","float out[4]{};notex_windows_d2d_scalars(3,nullptr,out,static_cast<unsigned>(colour.AsInteger()));return {out[0],out[1],out[2],out[3]};")
 ]{let start=source.find(signature).unwrap();let brace=start+source[start..].find('{').unwrap();let pristine=source[start..brace+1].to_owned();source.insert_str(brace+1,&format!("if(!__builtin_is_constant_evaluated()){{{body}}}"));scalar_reference.push_str(&pristine);}
 let at=source.find("constexpr D2D1_RECT_F RectangleFromPRectangle(").unwrap();source.insert_str(at,"extern \"C\" void notex_windows_d2d_scalars(unsigned,const double*,float*,unsigned)noexcept;\n");fs::write(generated,source).unwrap();
}
