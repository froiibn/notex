use std::{fs,path::Path};
fn change(source:&mut String,signature:&str,body:&str,constant:bool){let first=source.find(signature).expect(signature);let open=first+source[first..].find('{').unwrap();let mut depth=0;let mut end=0;for(i,b)in source.as_bytes()[open..].iter().enumerate(){match b{b'{'=>depth+=1,b'}'=>{depth-=1;if depth==0{end=open+i+1;break;}},_=>{}}}assert!(end>open);let old=source[open+1..end-1].to_owned();source.replace_range(open+1..end-1,&if constant{format!("if(!__builtin_is_constant_evaluated()){{{body}}}{old}")}else{body.to_owned()});}
pub fn generate(repository:&Path,output:&Path){
 let path=repository.join("scintilla/src/Geometry.h");println!("cargo:rerun-if-changed={}",path.display());let original=fs::read_to_string(path).unwrap().replace("\r\n","\n");let mut source=original.clone();
 let point="x,y";let interval="left,right";let rect="left,top,right,bottom";
 for(signature,op,inputs,result,constant)in[
 ("constexpr bool operator==(Point",0,format!("{point},other.x,other.y"),"return result[0]!=0;",true),
 ("constexpr bool operator!=(Point",1,format!("{point},other.x,other.y"),"return result[0]!=0;",true),
 ("constexpr Point operator+",2,format!("{point},other.x,other.y"),"return Point(result[0],result[1]);",true),
 ("constexpr Point operator-",3,format!("{point},other.x,other.y"),"return Point(result[0],result[1]);",true),
 ("constexpr Point operator*",4,format!("{point},multiplier"),"return Point(result[0],result[1]);",true),
 ("constexpr bool operator==(const Interval",5,format!("{interval},other.left,other.right"),"return result[0]!=0;",true),
 ("constexpr XYPOSITION Width()",6,interval.to_owned(),"return result[0];",true),
 ("constexpr bool Empty()",7,interval.to_owned(),"return result[0]!=0;",true),
 ("constexpr bool Intersects(Interval other)",8,format!("{interval},other.left,other.right"),"return result[0]!=0;",true),
 ("constexpr Interval Offset(",9,format!("{interval},offset"),"return {result[0],result[1]};",true),
 ("constexpr Interval FromLeftAndWidth(",10,"left_,width".into(),"return {result[0],result[1]};",true),
 ("constexpr bool operator==(const PRectangle",11,format!("{rect},rc.left,rc.top,rc.right,rc.bottom"),"return result[0]!=0;",true),
 ("constexpr PRectangle operator*",12,format!("{rect},multiplier"),"return PRectangle(result[0],result[1],result[2],result[3]);",true),
 ("constexpr PRectangle operator/",13,format!("{rect},divisor"),"return PRectangle(result[0],result[1],result[2],result[3]);",true),
 ("constexpr bool Contains(Point",14,format!("{rect},pt.x,pt.y"),"return result[0]!=0;",true),
 ("constexpr bool ContainsWholePixel(",15,format!("{rect},pt.x,pt.y"),"return result[0]!=0;",true),
 ("constexpr bool Contains(PRectangle",16,format!("{rect},rc.left,rc.top,rc.right,rc.bottom"),"return result[0]!=0;",true),
 ("constexpr bool Intersects(PRectangle",17,format!("{rect},other.left,other.top,other.right,other.bottom"),"return result[0]!=0;",true),
 ("constexpr bool Intersects(Interval horizontalBounds)",18,format!("{rect},horizontalBounds.left,horizontalBounds.right"),"return result[0]!=0;",true),
 ("void Move(",19,format!("{rect},xDelta,yDelta"),"left=result[0];top=result[1];right=result[2];bottom=result[3];",false),
 ("PRectangle WithHorizontalBounds(",20,format!("{rect},horizontal.left,horizontal.right"),"return PRectangle(result[0],result[1],result[2],result[3]);",false),
 ("constexpr PRectangle Inset(XYPOSITION",21,format!("{rect},delta"),"return PRectangle(result[0],result[1],result[2],result[3]);",true),
 ("constexpr PRectangle Inset(Point",22,format!("{rect},delta.x,delta.y"),"return PRectangle(result[0],result[1],result[2],result[3]);",true),
 ("constexpr Point Centre()",23,rect.to_owned(),"return Point(result[0],result[1]);",true),
 ]{let body=format!("const double input[]{{{inputs}}};double result[4]{{}};notex_geometry_inline({op},input,result);{result}");change(&mut source,signature,&body,constant);}
 // Restrict duplicate Width/Empty signatures to the rectangle section.
 let at=source.find("class PRectangle {").unwrap();let mut rectangle=source[at..].to_owned();for(signature,op,result)in[("constexpr XYPOSITION Width()",24,"return result[0];"),("constexpr XYPOSITION Height()",25,"return result[0];"),("constexpr bool Empty()",26,"return result[0]!=0;")]{change(&mut rectangle,signature,&format!("const double input[]{{{rect}}};double result[4]{{}};notex_geometry_inline({op},input,result);{result}"),true);}source.replace_range(at..,&rectangle);
 source=source.replace("ColourRGBA(red | (green << gShift) | (blue << bShift) | (alpha << aShift))","ColourRGBA(__builtin_is_constant_evaluated() ? red | (green << gShift) | (blue << bShift) | (alpha << aShift) : notex_geometry_colour_inline(0,red,green,blue,alpha))");
 source=source.replace("ColourRGBA(cd.OpaqueRGB() | (alpha << aShift))","ColourRGBA(__builtin_is_constant_evaluated() ? cd.OpaqueRGB() | (alpha << aShift) : notex_geometry_colour_inline(1,cd.co,alpha,0,0))");
 for(signature,body)in[
 ("static constexpr float ComponentAsFloat(","return notex_geometry_component_inline(component);".to_owned()),
 ("static constexpr ColourRGBA FromRGB(","return ColourRGBA(notex_geometry_colour_inline(2,co_,0,0,0));".into()),
 ("static constexpr ColourRGBA FromIpRGB(","return ColourRGBA(notex_geometry_colour_inline(2,notex_geometry_colour_inline(3,static_cast<unsigned>(co_),0,0,0),0,0,0));".into()),
 ("constexpr ColourRGBA WithoutAlpha()","return ColourRGBA(notex_geometry_colour_inline(3,co,0,0,0));".into()),
 ("constexpr ColourRGBA Opaque()","return ColourRGBA(notex_geometry_colour_inline(2,co,0,0,0));".into()),
 ("constexpr int OpaqueRGB()","return notex_geometry_colour_inline(3,co,0,0,0);".into()),
 ("constexpr unsigned char GetRed()","return notex_geometry_colour_inline(4,co,0,0,0);".into()),
 ("constexpr unsigned char GetGreen()","return notex_geometry_colour_inline(5,co,0,0,0);".into()),
 ("constexpr unsigned char GetBlue()","return notex_geometry_colour_inline(6,co,0,0,0);".into()),
 ("constexpr unsigned char GetAlpha()","return notex_geometry_colour_inline(7,co,0,0,0);".into()),
 ("constexpr bool operator==(const ColourRGBA","return notex_geometry_colour_inline(8,co,other.co,0,0)!=0;".into()),
 ("constexpr bool operator!=(const ColourRGBA","return notex_geometry_colour_inline(9,co,other.co,0,0)!=0;".into()),
 ("constexpr bool IsOpaque()","return notex_geometry_colour_inline(10,co,0,0,0)!=0;".into()),
 ]{change(&mut source,signature,&body,true);}
 source.insert_str(0,"#ifndef NOTEX_GEOMETRY_INLINE_ABI\n#define NOTEX_GEOMETRY_INLINE_ABI\nextern \"C\" void notex_geometry_inline(unsigned,const double*,double*)noexcept;\nextern \"C\" unsigned notex_geometry_colour_inline(unsigned,unsigned,unsigned,unsigned,unsigned)noexcept;\nextern \"C\" float notex_geometry_component_inline(unsigned char)noexcept;\n#endif\n");
 fs::write(output.join("Geometry.h"),source).unwrap();fs::write(output.join("notex_original_Geometry.h"),original).unwrap();
}
