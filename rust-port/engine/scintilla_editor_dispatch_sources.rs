use std::{fs,path::Path};
pub fn replace(source:&mut String,manifest:&Path,_output:&Path){
 let first=source.find("sptr_t Editor::WndProc(").expect("editor message dispatch");let end=first+source[first..].find("\n}\n").unwrap()+2;
 let fingerprint=source[first..end].bytes().fold(0xcbf29ce484222325u64,|hash,byte|(hash^u64::from(byte)).wrapping_mul(0x100000001b3));
 assert_eq!(fingerprint,0x77655f2b9ed5bef7u64,"review changed Editor dispatch policy");source.replace_range(first..end,"");
 let file=manifest.join("engine/editor_dispatch_adapter.inc");println!("cargo:rerun-if-changed={}",file.display());let adapter=fs::read_to_string(file).unwrap();source.push_str(&adapter);source.insert_str(0,"#include <exception>\n");
}
