use std::{fs,path::Path};
pub fn replace(source:&mut String,manifest:&Path,output:&Path){
    let repository=manifest.parent().unwrap();
    let header=fs::read_to_string(repository.join("scintilla/src/PositionCache.h")).unwrap().replace("\r\n","\n");
    let class=header.find("class Representation {").unwrap();let class_end=header.find("\nstruct TextSegment {").unwrap();
    fs::write(output.join("notex_representation_storage_classes.inc"),&header[class..class_end]).unwrap();
    let original=fs::read_to_string(repository.join("scintilla/src/PositionCache.cxx")).unwrap().replace("\r\n","\n");
    let key=original.find("constexpr unsigned int KeyFromString(").unwrap();let key_end=key+original[key..].find("\n}\n").unwrap()+2;
    fs::write(output.join("notex_reference_representation_key.inc"),format!("{}\nconstexpr unsigned int representationKeyCrLf=KeyFromString(\"\\r\\n\");\n",&original[key..key_end])).unwrap();
    let mut reference=String::new();
    for signature in ["void SpecialRepresentations::SetRepresentation(","void SpecialRepresentations::SetRepresentationAppearance(","void SpecialRepresentations::SetRepresentationColour(","void SpecialRepresentations::ClearRepresentation(","const Representation *SpecialRepresentations::GetRepresentation(","const Representation *SpecialRepresentations::RepresentationFromCharacter(","void SpecialRepresentations::Clear()"]{
        let first=source.find(signature).expect("representation storage method");let end=first+source[first..].find("\n}\n").expect("representation storage end")+2;reference.push_str(&source[first..end]);reference.push('\n');source.replace_range(first..end,"");
    }
    fs::write(output.join("notex_reference_representation_storage.inc"),reference).unwrap();
    let file=manifest.join("engine/representation_storage_adapter.inc");println!("cargo:rerun-if-changed={}",file.display());let adapter=fs::read_to_string(file).unwrap();fs::write(output.join("notex_representation_storage_adapter.inc"),&adapter).unwrap();
    let at=source.find("\nclass PositionCacheEntry {").expect("width cache boundary");source.insert_str(at,&adapter);source.insert_str(0,"#include <exception>\n#include <type_traits>\n");
}
