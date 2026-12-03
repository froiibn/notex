use std::{fs,path::Path};
fn replace(source:&mut String,signature:&str,changed:&str)->String{let start=source.find(signature).expect("original GDI shape/bitmap policy");let brace=start+source[start..].find('{').unwrap();let mut depth=0;let mut end=0;for(offset,byte)in source.as_bytes()[brace..].iter().enumerate(){match byte{b'{'=>depth+=1,b'}'=>{depth-=1;if depth==0{end=brace+offset+1;break;}},_=>{}}}assert!(end>brace);let original=source[start..end].to_owned();source.replace_range(start..end,changed);original}
pub fn postprocess(generated:&Path,manifest:&Path,output:&Path){
 let mut source=fs::read_to_string(generated).unwrap().replace("\r\n","\n");let ffi=manifest.join("engine/windows_gdi_draw_ffi.inc");for name in ["draw_callback","bitmap_callback"]{let file=manifest.join(format!("engine/windows_gdi_{name}.inc"));println!("cargo:rerun-if-changed={}",file.display());fs::copy(file,output.join(format!("notex_windows_gdi_{name}.inc"))).unwrap();}println!("cargo:rerun-if-changed={}",ffi.display());
 let mut helpers=String::new();
 for(signature,changed)in[
  ("explicit operator bool() const noexcept {\n\t\treturn bm && pixels;","explicit operator bool()const noexcept{return notex_windows_gdi_dib_valid(static_cast<bool>(bm),reinterpret_cast<uintptr_t>(pixels));}"),
  ("void SetPixel(LONG x, LONG y, DWORD value)","void SetPixel(LONG x,LONG y,DWORD value)noexcept{PLATFORM_ASSERT(x>=0);PLATFORM_ASSERT(y>=0);PLATFORM_ASSERT(x<size.cx);PLATFORM_ASSERT(y<size.cy);notex_windows_gdi_pixel(reinterpret_cast<unsigned*>(pixels),size.cx,x,y,value);}"),
  ("void DIBSection::SetSymmetric(","void DIBSection::SetSymmetric(LONG x,LONG y,DWORD value)noexcept{notex_windows_gdi_symmetric(reinterpret_cast<unsigned*>(pixels),size.cx,size.cy,x,y,value);}"),
  ("ColourRGBA GradientValue(","ColourRGBA GradientValue(const std::vector<ColourStop>&stops,XYPOSITION proportion)noexcept{return ColourRGBA(static_cast<int>(notex_windows_gdi_gradient(stops.data(),stops.size(),proportion)));}")
 ]{helpers.push_str(&replace(&mut source,signature,changed));helpers.push('\n');}
 source=source.replace("bm.Create(hdc, size.cx, -size.cy, &pixels);","bm.Create(hdc,size.cx,notex_windows_gdi_bitmap_height(size.cy),&pixels);");
 for(signature,runtime)in[
  ("constexpr DWORD dwordFromBGRA(","if(!__builtin_is_constant_evaluated())return notex_windows_gdi_pixel_pack(b,g,r,a);"),
  ("constexpr byte AlphaScaled(","if(!__builtin_is_constant_evaluated())return notex_windows_gdi_alpha_scaled(component,alpha);"),
  ("constexpr DWORD dwordMultiplied(","if(!__builtin_is_constant_evaluated())return notex_windows_gdi_premultiplied(static_cast<unsigned>(colour.AsInteger()));")
 ]{let start=source.find(signature).unwrap();let brace=start+source[start..].find('{').unwrap();source.insert_str(brace+1,runtime);}
 fs::write(output.join("notex_reference_windows_gdi_draw_helpers.inc"),helpers).unwrap();
 let mut reference=String::new();
 for(signature,kind,init,other,stops,bitmap)in[
  ("void SurfaceGDI::LineDraw(",0,"request.start=start;request.end=end;request.stroke=static_cast<unsigned>(stroke.colour.AsInteger());request.width=stroke.width;","nullptr","nullptr",false),
  ("void SurfaceGDI::PolyLine(",1,"request.points=pts;request.count=npts;request.stroke=static_cast<unsigned>(stroke.colour.AsInteger());request.width=stroke.width;","nullptr","nullptr",false),
  ("void SurfaceGDI::Polygon(",2,"request.points=pts;request.count=npts;request.stroke=static_cast<unsigned>(fillStroke.stroke.colour.AsInteger());request.fill=static_cast<unsigned>(fillStroke.fill.colour.AsInteger());request.width=fillStroke.stroke.width;","nullptr","nullptr",false),
  ("void SurfaceGDI::RectangleDraw(",3,"request.rect=rc;request.stroke=static_cast<unsigned>(fillStroke.stroke.colour.AsInteger());request.fill=static_cast<unsigned>(fillStroke.fill.colour.AsInteger());request.width=fillStroke.stroke.width;","nullptr","nullptr",false),
  ("void SurfaceGDI::RectangleFrame(",4,"request.rect=rc;request.stroke=static_cast<unsigned>(stroke.colour.AsInteger());request.width=stroke.width;","nullptr","nullptr",false),
  ("void SurfaceGDI::FillRectangle(PRectangle rc, Fill",5,"request.rect=rc;request.fill=static_cast<unsigned>(fill.colour.AsInteger());","nullptr","nullptr",false),
  ("void SurfaceGDI::FillRectangleAligned(",6,"request.rect=rc;request.fill=static_cast<unsigned>(fill.colour.AsInteger());","nullptr","nullptr",false),
  ("void SurfaceGDI::FillRectangle(PRectangle rc, Surface",7,"request.rect=rc;","&surfacePattern","nullptr",false),
  ("void SurfaceGDI::RoundedRectangle(",8,"request.rect=rc;request.stroke=static_cast<unsigned>(fillStroke.stroke.colour.AsInteger());request.fill=static_cast<unsigned>(fillStroke.fill.colour.AsInteger());request.width=fillStroke.stroke.width;","nullptr","nullptr",false),
  ("void SurfaceGDI::AlphaRectangle(",9,"request.rect=rc;request.corner=cornerSize;request.stroke=static_cast<unsigned>(fillStroke.stroke.colour.AsInteger());request.fill=static_cast<unsigned>(fillStroke.fill.colour.AsInteger());request.width=fillStroke.stroke.width;","nullptr","nullptr",true),
  ("void SurfaceGDI::GradientRectangle(",10,"request.rect=rc;request.options=static_cast<unsigned>(options);","nullptr","&stops",true),
  ("void SurfaceGDI::DrawRGBAImage(",11,"request.rect=rc;request.imageWidth=width;request.imageHeight=height;request.pixels=pixelsImage;","nullptr","nullptr",true),
  ("void SurfaceGDI::Ellipse(",12,"request.rect=rc;request.stroke=static_cast<unsigned>(fillStroke.stroke.colour.AsInteger());request.fill=static_cast<unsigned>(fillStroke.fill.colour.AsInteger());request.width=fillStroke.stroke.width;","nullptr","nullptr",false),
  ("void SurfaceGDI::Stadium(",13,"request.rect=rc;request.stroke=static_cast<unsigned>(fillStroke.stroke.colour.AsInteger());request.fill=static_cast<unsigned>(fillStroke.fill.colour.AsInteger());request.width=fillStroke.stroke.width;","nullptr","nullptr",false),
  ("void SurfaceGDI::Copy(",14,"request.rect=rc;request.start=from;","&surfaceSource","nullptr",false)
 ]{
  let start=source.find(signature).expect("original GDI draw member");let brace=start+source[start..].find('{').unwrap();let end=brace+source[brace..].find("\n}").unwrap()+2;reference.push_str(&source[start..end]);reference.push('\n');
  let callback=if bitmap{"bitmap"}else{"draw"};let body=format!("\n NotexGDIDrawRequest request;{init}Surface*const notexOther={other};const std::vector<ColourStop>*const notexStops={stops};\n#include \"notex_windows_gdi_{callback}_callback.inc\"\n notex_windows_gdi_draw(&context,{kind},&request,callback);if(context.failure)std::rethrow_exception(context.failure);\n");let method=format!("{}{}\n}}\n",&source[start..brace+1],body);source.replace_range(start..end,&method);
 }
 fs::write(output.join("notex_reference_windows_gdi_draw.inc"),reference).unwrap();let at=source.find("void SurfaceGDI::LineDraw(").unwrap();source.insert_str(at,&fs::read_to_string(ffi).unwrap());source.insert_str(0,"#include <exception>\n");fs::write(generated,source).unwrap();
}
