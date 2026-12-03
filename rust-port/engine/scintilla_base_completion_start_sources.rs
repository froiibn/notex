use std::{fs,path::Path};
pub fn replace(source:&mut String,manifest:&Path,output:&Path){
    let start=source.find("void ScintillaBase::AutoCompleteStart(").expect("completion start");let end=start+source[start..].find("\n}\n").expect("completion start end")+2;
    fs::write(output.join("notex_reference_base_completion_start.inc"),&source[start..end]).unwrap();source.replace_range(start..end,"");
    let file=manifest.join("engine/base_completion_start_adapter.inc");println!("cargo:rerun-if-changed={}",file.display());let adapter=fs::read_to_string(file).unwrap();fs::write(output.join("notex_base_completion_start_adapter.inc"),&adapter).unwrap();source.push_str(&adapter);source.insert_str(0,"#include <exception>\n");
}
