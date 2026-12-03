use std::{fs,path::Path};
const METHODS:[(&str,&str);10]=[
 ("void BidiData::Resize(size_t maxLineLength_)","stylesFonts.resize(notex_position_residual_add(maxLineLength_,1));widthReprs.resize(notex_position_residual_add(maxLineLength_,1));"),
 ("void XPositions::Clear(size_t size)","std::fill(&positions[0],&positions[size],notex_position_residual_zero());"),
 ("XYPOSITION XPositions::GetPosition(Sci::Position index) const noexcept","return notex_position_residual_restore(characterWidthMean,index,positions[index]);"),
 ("XYPOSITION XPositions::GetWidth(Sci::Position end, Sci::Position start) const noexcept","return notex_position_residual_width(GetPosition(end),GetPosition(start));"),
 ("Interval XPositions::SpanByte(int index) const noexcept","return Span(index,static_cast<int>(notex_position_residual_add_signed(index,1)));"),
 ("void LineLayout::ClearPositions()","Clear(notex_position_residual_add_signed(maxLineLength,2));"),
 ("const Font *ScreenLine::FontOfPosition(size_t position) const","return ll->bidiData->stylesFonts[notex_position_residual_add(start,position)].get();"),
 ("XYPOSITION ScreenLine::RepresentationWidth(size_t position) const","return ll->bidiData->widthReprs[notex_position_residual_add(start,position)];"),
 ("LineLayoutCache::LineLayoutCache()",""),
 ("Interval XPositions::Span(int start, int end) const noexcept","return {GetPosition(start),GetPosition(end)};"),
];
pub fn replace(source:&mut String,manifest:&Path,out:&Path){
 let original=fs::read_to_string(manifest.parent().unwrap().join("scintilla/src/PositionCache.cxx")).unwrap().replace("\r\n","\n");
 let mut oracle=String::new();let mut port=String::new();
 for (sig,body) in METHODS {
  let begin=source.find(sig).unwrap_or_else(||panic!("position residual {sig}"));
  let end=begin+source[begin..].find("\n}").unwrap()+2;
  let o=original.find(sig).unwrap();let oe=o+original[o..].find("\n}").unwrap()+2;
  assert_eq!(source[begin..end],original[o..oe],"review changed residual {sig}");
  oracle.push_str(&original[o..oe]);oracle.push('\n');
  let replacement=if body.is_empty(){"LineLayoutCache::LineLayoutCache():level(static_cast<LineCache>(notex_position_residual_default(0))),maxValidity(static_cast<LineLayout::ValidLevel>(notex_position_residual_default(1))),styleClock(notex_position_residual_default(2)) {static_assert(static_cast<int>(LineCache::None)==0&&static_cast<int>(LineLayout::ValidLevel::invalid)==0);}".to_owned()}else{format!("{sig} {{{body}}}")};
  source.replace_range(begin..end,&replacement);port.push_str(&replacement);port.push('\n');
 }
 source.insert_str(0,DECLARATIONS);
 fs::write(out.join("notex_reference_position_residual.inc"),oracle).unwrap();
 fs::write(out.join("notex_position_residual.inc"),port).unwrap();
 fs::write(out.join("notex_position_residual_ffi.h"),DECLARATIONS).unwrap();
 let header=fs::read_to_string(manifest.parent().unwrap().join("scintilla/src/Partitioning.h")).unwrap().replace("\r\n","\n");
 let a=header.find("void ReAllocate(ptrdiff_t newSize)").unwrap();let b=a+header[a..].find("\n\t}").unwrap()+3;
 let body=&header[a..b];fs::write(out.join("notex_reference_partition_reallocate.inc"),body).unwrap();
 fs::write(out.join("notex_partition_reallocate.inc"),body.replace("newSize + 1","notex_position_residual_add_signed(newSize,1)")).unwrap();
}
pub fn partition_header(out:&Path){
 let path=out.join("Partitioning.h");let mut source=fs::read_to_string(&path).unwrap();
 let old="body.ReAllocate(newSize + 1);";assert_eq!(source.matches(old).count(),1);
 source=source.replace(old,"body.ReAllocate(notex_position_residual_add_signed(newSize,1));");
 source.insert_str(0,"#include <cstddef>\nextern \"C\" ptrdiff_t notex_position_residual_add_signed(ptrdiff_t,ptrdiff_t) noexcept;\n");fs::write(path,source).unwrap();
}
const DECLARATIONS:&str=r#"
#include <cstddef>
extern "C" double notex_position_residual_restore(double,ptrdiff_t,float) noexcept;
extern "C" double notex_position_residual_width(double,double) noexcept;
extern "C" size_t notex_position_residual_add(size_t,size_t) noexcept;
extern "C" ptrdiff_t notex_position_residual_add_signed(ptrdiff_t,ptrdiff_t) noexcept;
extern "C" int notex_position_residual_default(unsigned) noexcept;
extern "C" float notex_position_residual_zero() noexcept;
"#;
