use std::{fs,path::Path};
pub fn postprocess(path:&Path,manifest:&Path,output:&Path){
 let mut source=fs::read_to_string(path).unwrap().replace("\r\n","\n");let file=manifest.join("engine/marker_drawing_ffi.h");println!("cargo:rerun-if-changed={}",file.display());fs::copy(file,output.join("marker_drawing_ffi.h")).unwrap();
 for(signature,kind,locals,operations,count)in[
 ("void LineMarker::Draw(Surface *surface, const PRectangle &rcWhole, const Font *fontForCharacter, FoldPart part, MarginType marginStyle) const",0,"char character[UTF8MaxBytes+1]{};",r#"
 case 0:v.a=customDraw!=nullptr;break;case 1:customDraw(surface,rcWhole,fontForCharacter,static_cast<int>(part),marginStyle,this);break;
 case 2:v.a=static_cast<int>(markType);break;case 3:v.a=static_cast<bool>(pxpm);break;case 4:pxpm->Draw(surface,rcWhole);break;
 case 5:v.a=static_cast<bool>(image);break;case 6:v.x=image->GetScaledHeight();break;case 7:v.x=image->GetScaledWidth();break;
 case 8:surface->DrawRGBAImage(PRectangle(v.rect[0],v.rect[1],v.rect[2],v.rect[3]),image->GetWidth(),image->GetHeight(),image->Pixels());break;
 case 9:DrawFoldingMark(surface,rcWhole,part);break;case 10:v.rect[0]=rcWhole.left;v.rect[1]=rcWhole.top;v.rect[2]=rcWhole.right;v.rect[3]=rcWhole.bottom;break;
 case 11:v.x=strokeWidth;break;case 12:v.a=static_cast<int>(marginStyle);break;
 case 13:surface->RoundedRectangle(PRectangle(v.rect[0],v.rect[1],v.rect[2],v.rect[3]),FillStroke(back,fore,strokeWidth));break;
 case 14:surface->Ellipse(PRectangle(v.rect[0],v.rect[1],v.rect[2],v.rect[3]),FillStroke(back,fore,strokeWidth));break;
 case 15:{const Point points[]{$POINTS};AlignedPolygon(surface,points,static_cast<size_t>(v.a));break;}
 case 16:surface->RectangleDraw(PRectangle(v.rect[0],v.rect[1],v.rect[2],v.rect[3]),FillStroke(back,fore,strokeWidth));break;
 case 17:surface->FillRectangle(PRectangle(v.rect[0],v.rect[1],v.rect[2],v.rect[3]),back);break;
 case 18:surface->FillRectangle(PRectangle(v.rect[0],v.rect[1],v.rect[2],v.rect[3]),fore);break;
 case 19:{const Point points[]{$POINTS};surface->PolyLine(points,static_cast<size_t>(v.a),Stroke(fore,strokeWidth));break;}
 case 20:surface->SetClip(rcWhole);break;case 21:surface->PopClip();break;case 22:v.a=static_cast<int>(part);break;
 case 23:UTF8FromUTF32Character(static_cast<int>(v.a),character);break;case 24:v.x=surface->WidthTextUTF8(fontForCharacter,character);break;
 case 25:surface->DrawTextNoClipUTF8(PRectangle(v.rect[0],v.rect[1],v.rect[2],v.rect[3]),fontForCharacter,v.y,character,fore,back);break;
 "#,"0"),
 ("void LineMarker::AlignedPolygon(Surface *surface, const Point *pts, size_t npts) const",1,"std::vector<Point>points;",r#"
 case 11:v.x=strokeWidth;break;case 26:v.x=pts[v.a].x;v.y=pts[v.a].y;break;case 27:points.push_back(Point(v.x,v.y));break;
 case 28:surface->Polygon(points.data(),points.size(),FillStroke(back,fore,strokeWidth));break;
 "#,"npts")]{
  let operations=operations.replace("$POINTS",&(0..12).map(|i|format!("Point(v.points[{}],v.points[{}])",i*2,i*2+1)).collect::<Vec<_>>().join(","));
  let first=source.find(signature).expect(signature);let end=first+source[first..].find("\n}\n").unwrap()+2;fs::write(output.join(format!("notex_reference_marker_drawing_{kind}.inc")),&source[first..end]).unwrap();
  let body=format!("{signature}{{{locals}\nstd::exception_ptr failure;auto native=[&](unsigned op,NotexMarkerValue&v){{switch(op){{{operations}}}}};struct Context{{decltype(native)&callback;std::exception_ptr&failure;}}context{{native,failure}};const auto call=+[](void*opaque,unsigned op,NotexMarkerValue*v)noexcept{{auto&state=*static_cast<Context*>(opaque);try{{state.callback(op,*v);return true;}}catch(...){{state.failure=std::current_exception();return false;}}}};notex_marker_drawing(&context,call,{kind},{count});if(failure)std::rethrow_exception(failure);}}");source.replace_range(first..end,&body);fs::write(output.join(format!("notex_marker_drawing_{kind}.inc")),body).unwrap();
 }
 source.insert_str(0,"#include <exception>\n#include \"marker_drawing_ffi.h\"\n");fs::write(path,source).unwrap();
}
