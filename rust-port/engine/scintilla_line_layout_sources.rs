use std::{fs,path::Path};
pub fn replace(source:&mut String,manifest:&Path,output:&Path){
    let header=fs::read_to_string(manifest.parent().unwrap().join("scintilla/src/PositionCache.h")).unwrap().replace("\r\n","\n");
    let first=header.find("class LineLayout :").unwrap();let last=first+header[first..].find("\n};").unwrap()+3;
    fs::write(output.join("notex_line_layout_class.inc"),&header[first..last]).unwrap();
    let mut reference=String::new();
    for signature in [
        "void LineLayout::Resize(","void LineLayout::ReSet(","void LineLayout::EnsureBidiData(",
        "void LineLayout::AddLineStart(","void LineLayout::Invalidate(","bool LineLayout::CanHold(",
        "int LineLayout::LineStart(","int LineLayout::LineLength(","int LineLayout::LineLastVisible(",
        "Range LineLayout::SubLineRange(","bool LineLayout::InLine(","int LineLayout::EndLineStyle(",
        "void LineLayout::CalculatePositions(","size_t ScreenLine::RepresentationCount(",
        "XYPOSITION ScreenLine::TabPositionAfter(","bool SignificantLines::LineMayCache(",
    ] {
        let start=source.find(signature).expect("line layout method");
        let end=start+source[start..].find("\n}\n").expect("line layout method end")+2;
        reference.push_str(&source[start..end]);reference.push('\n');source.replace_range(start..end,"");
    }
    fs::write(output.join("notex_reference_line_layout.inc"),reference).unwrap();
    let file=manifest.join("engine/line_layout_adapter.inc");println!("cargo:rerun-if-changed={}",file.display());
    let adapter=fs::read_to_string(file).unwrap();fs::write(output.join("notex_line_layout_adapter.inc"),&adapter).unwrap();
    let position_cache=source.find("\nclass PositionCacheEntry {").expect("width cache boundary");
    source.insert_str(position_cache,&adapter);source.insert_str(0,"#include <exception>\n");
}
