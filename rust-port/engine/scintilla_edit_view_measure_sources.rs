use std::{fs,path::Path};
fn extract(source:&mut String,signature:&str)->String{
 let start=source.find(signature).expect("EditView measurement original");let brace=start+source[start..].find('{').unwrap();let mut depth=0;let mut end=0;
 for(offset,byte)in source.as_bytes()[brace..].iter().enumerate(){match byte{b'{'=>depth+=1,b'}'=>{depth-=1;if depth==0{end=brace+offset+1;break;}},_=>{}}}
 assert!(end>brace);let result=source[start..end].to_owned();source.replace_range(start..end,"");result
}
pub fn strip(source:&mut String,manifest:&Path,output:&Path){
 let segments=extract(source,"void LayoutSegments(");let bidi=extract(source,"void EditView::UpdateBidiData(");
 fs::write(output.join("notex_reference_edit_view_measure.inc"),format!("{segments}\n{bidi}\n")).unwrap();
 for name in ["native","methods"]{let file=manifest.join(format!("engine/scintilla_edit_view_measure_{name}.inc"));println!("cargo:rerun-if-changed={}",file.display());let text=fs::read_to_string(file).unwrap();if name=="native"{let at=source.find("PrintParameters::PrintParameters()").unwrap();source.insert_str(at,&text);}else{source.push_str(&text);}}
 // LayoutLine precedes the out-of-line segment binding.
 let at=source.find("void EditView::LayoutLine(").unwrap();source.insert_str(at,"namespace {void LayoutSegments(IPositionCache *,Surface *,const ViewStyle &,LineLayout *,const std::vector<TextSegment> &,std::atomic<uint32_t> &,bool,bool);}\n");
 source.insert_str(0,"#include <exception>\n");
}
