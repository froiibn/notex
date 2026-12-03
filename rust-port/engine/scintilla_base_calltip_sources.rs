use std::{fs,path::Path};
pub fn replace(source:&mut String,manifest:&Path,output:&Path){
    let start=source.find("void ScintillaBase::CallTipShow(").expect("call tip show");
    let end=start+source[start..].find("\n}\n").expect("call tip show end")+2;
    fs::write(output.join("notex_reference_base_calltip.inc"),&source[start..end]).unwrap();
    source.replace_range(start..end,"");
    let file=manifest.join("engine/base_calltip_adapter.inc");println!("cargo:rerun-if-changed={}",file.display());let adapter=fs::read_to_string(file).unwrap();fs::write(output.join("notex_base_calltip_adapter.inc"),&adapter).unwrap();source.push_str(&adapter);source.insert_str(0,"#include <exception>\n");
    let start=source.find("ScintillaBase::ScintillaBase()").expect("base constructor");
    let end=start+source[start..].find("\n}\n").expect("base constructor end")+2;
    fs::write(output.join("notex_reference_base_defaults.inc"),&source[start..end]).unwrap();source.replace_range(start..end,"");
    let file=manifest.join("engine/base_defaults_adapter.inc");println!("cargo:rerun-if-changed={}",file.display());let adapter=fs::read_to_string(file).unwrap();fs::write(output.join("notex_base_defaults_adapter.inc"),&adapter).unwrap();source.push_str(&adapter);
}
