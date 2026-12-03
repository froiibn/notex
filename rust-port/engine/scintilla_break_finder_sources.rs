use std::{fs,path::Path};
pub fn replace(source:&mut String,manifest:&Path,output:&Path){
    let header=fs::read_to_string(manifest.parent().unwrap().join("scintilla/src/PositionCache.h")).unwrap().replace("\r\n","\n");
    let first=header.find("class BreakFinder {").unwrap();let end=first+header[first..].find("\n};").unwrap()+3;
    fs::write(output.join("notex_break_finder_class.inc"),header[first..end].replacen("class BreakFinder {","class BreakFinder {public:",1)).unwrap();
    let mut reference=String::new();
    for signature in ["void BreakFinder::Insert(","TextSegment BreakFinder::Next()","bool BreakFinder::More()","bool BreakFinder::SetNextSingleByteWidth("]{
        let first=source.find(signature).expect("break finder method");let end=first+source[first..].find("\n}\n").expect("break finder end")+2;reference.push_str(&source[first..end]);reference.push('\n');source.replace_range(first..end,"");
    }
    let insert_end=reference.find("\n}\n").expect("insertion reference end")+2;
    fs::write(output.join("notex_reference_break_insertion.inc"),&reference[..insert_end]).unwrap();
    fs::write(output.join("notex_reference_break_finder.inc"),&reference).unwrap();
    let file=manifest.join("engine/break_finder_adapter.inc");println!("cargo:rerun-if-changed={}",file.display());let adapter=fs::read_to_string(file).unwrap();fs::write(output.join("notex_break_finder_adapter.inc"),&adapter).unwrap();
    let insert_first=adapter.find("void BreakFinder::Insert(").unwrap();let insert_end=insert_first+adapter[insert_first..].find("\n}\n").unwrap()+2;
    fs::write(output.join("notex_break_insertion_adapter.inc"),format!("struct NotexBreakInsertion {{ptrdiff_t position;int operation;}};\nextern \"C\" NotexBreakInsertion notex_break_insertion(const int *,size_t,int,ptrdiff_t) noexcept;\n{}",&adapter[insert_first..insert_end])).unwrap();
    let at=source.find("\nclass PositionCacheEntry {").expect("width cache boundary");source.insert_str(at,&adapter);source.insert_str(0,"#include <exception>\n");
}
