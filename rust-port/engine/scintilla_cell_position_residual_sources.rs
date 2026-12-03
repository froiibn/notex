use std::{fs,path::Path};
fn range(source:&str,signature:&str)->(usize,usize){let start=source.find(signature).unwrap_or_else(||panic!("cell/position residual {signature}"));let open=start+source[start..].find('{').unwrap();let mut level=1;let mut end=open+1;while level>0{match source.as_bytes()[end]{b'{'=>level+=1,b'}'=>level-=1,_=>{}}end+=1;}(start,end)}
pub fn postprocess(cell:&Path,position:&Path,repository:&Path,manifest:&Path,out:&Path){
 let header=manifest.join("engine/scintilla_cell_position_residual_ffi.h");println!("cargo:rerun-if-changed={}",header.display());fs::copy(header,out.join("notex_cell_position_residual_ffi.h")).unwrap();
 for(path,original_name,group,entries)in[(cell,"CellBuffer.cxx","cell",&CELL[..]),(position,"PositionCache.cxx","point",&POINT[..])]{
  let original=repository.join("scintilla/src").join(original_name);println!("cargo:rerun-if-changed={}",original.display());let pristine=fs::read_to_string(original).unwrap().replace("\r\n","\n");let mut source=fs::read_to_string(path).unwrap().replace("\r\n","\n");let mut oracle=String::new();let mut port=String::new();
  for(signature,body)in entries{let(a,b)=range(&pristine,signature);oracle.push_str(&pristine[a..b]);oracle.push('\n');let replacement=format!("{signature}{{{body}}}\n");let(a,b)=range(&source,signature);source.replace_range(a..b,&replacement);port.push_str(&replacement);}
  source.insert_str(0,"#include \"notex_cell_position_residual_ffi.h\"\n");fs::write(path,source).unwrap();fs::write(out.join(format!("notex_reference_cell_position_{group}.inc")),oracle).unwrap();fs::write(out.join(format!("notex_cell_position_{group}.inc")),port).unwrap();
 }
}
const CELL:[(&str,&str);2]=[
 ("Sci::Position CellBuffer::LineEnd(Sci::Line line) const noexcept",r#"
 static_assert(static_cast<int>(LineEndType::Unicode)==1);const auto read=+[](const void*opaque,unsigned operation,ptrdiff_t index)noexcept->ptrdiff_t{const auto&cells=*static_cast<const CellBuffer*>(opaque);switch(operation){case 0:return cells.Lines();case 1:return cells.Length();case 2:return cells.LineStart(index);case 3:return static_cast<int>(cells.GetLineEndTypes());case 4:return cells.UCharAt(index);case 5:return cells.CharAt(index);case 6:return cells.substance.ValueAt(index);default:return 0;}};
 return notex_cell_position_residual(this,read,0,line);
"#),
 ("bool CellBuffer::UTF8LineEndOverlaps(Sci::Position position) const noexcept",r#"
 const auto read=+[](const void*opaque,unsigned,ptrdiff_t index)noexcept->ptrdiff_t{return static_cast<const CellBuffer*>(opaque)->substance.ValueAt(index);};
 return notex_cell_position_residual(this,read,1,position)!=0;
"#),
];
const POINT:[(&str,&str);1]=[("Point LineLayout::PointFromPosition(int posInLine, int lineHeight, PointEnd pe) const noexcept",r#"
 const auto width=+[](const void*opaque,int end,int start)noexcept{return static_cast<const LineLayout*>(opaque)->GetWidth(end,start);};
 const auto result=notex_cell_position_point(this,width,lineStarts.get(),lines,numCharsBeforeEOL,numCharsInLine,posInLine,lineHeight,static_cast<int>(pe),wrapIndent);return Point(result.x,result.y);
"#)];
