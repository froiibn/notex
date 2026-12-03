use std::{fs,path::Path};
pub fn replace(source:&mut String,manifest:&Path,output:&Path){
 let first=source.find("sptr_t ScintillaBase::WndProc(").expect("base dispatch");let end=first+source[first..].find("\n}\n").expect("base dispatch end")+2;
 let fingerprint=source[first..end].bytes().fold(0xcbf29ce484222325u64,|hash,byte|(hash^u64::from(byte)).wrapping_mul(0x100000001b3));
 assert_eq!(fingerprint,0x4f23c5e3c04d84f4u64,"review changed native message policy");
 fs::write(output.join("notex_reference_base_dispatch.inc"),&source[first..end]).unwrap();source.replace_range(first..end,"");
 let file=manifest.join("engine/base_dispatch_adapter.inc");println!("cargo:rerun-if-changed={}",file.display());let adapter=fs::read_to_string(file).unwrap();fs::write(output.join("notex_base_dispatch_adapter.inc"),&adapter).unwrap();source.push_str(&adapter);source.insert_str(0,"#include <exception>\n");
}
