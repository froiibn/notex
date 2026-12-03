use std::{fs,path::Path};
pub fn replace(source:&mut String,manifest:&Path,output:&Path){
    let first=source.find("BreakFinder::BreakFinder(").expect("break finder constructor");let end=first+source[first..].find("\n}\n").expect("break constructor end")+2;
    fs::write(output.join("notex_reference_break_construct.inc"),&source[first..end]).unwrap();source.replace_range(first..end,"");
    let first=source.find("XYPOSITION LineLayout::XInLine(").expect("line x position");let end=first+source[first..].find("\n}\n").unwrap()+2;
    fs::write(output.join("notex_reference_layout_x_in_line.inc"),&source[first..end]).unwrap();source.replace_range(first..end,"");
    let file=manifest.join("engine/break_construct_adapter.inc");println!("cargo:rerun-if-changed={}",file.display());let adapter=fs::read_to_string(file).unwrap();fs::write(output.join("notex_break_construct_adapter.inc"),&adapter).unwrap();
    let at=source.find("\nclass PositionCacheEntry {").expect("width cache boundary");source.insert_str(at,&adapter);source.insert_str(0,"#include <exception>\n");
}
