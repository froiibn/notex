use std::{fs,path::Path};
pub fn header(repository:&Path,manifest:&Path,output:&Path){
 let vendor=repository.join("scintilla/src/RunThreads.h");
 let adapter=manifest.join("engine/scintilla_run_threads_adapter.inc");
 for path in [&vendor,&adapter]{println!("cargo:rerun-if-changed={}",path.display());}
 let original=fs::read_to_string(vendor).unwrap().replace("\r\n","\n");
 let start=original.find("template<typename Func>").unwrap();
 let end=original.rfind("\n}\n\n#endif").unwrap();
 let body=&original[start..end];
 assert!(body.contains("if (threads <= 1)")&&body.contains("futures[th] = std::async(std::launch::async, fun);")&&body.contains("f.get();"),"review changed scheduler");
 let fingerprint=body.bytes().fold(0xcbf29ce484222325_u64,|hash,byte|(hash^u64::from(byte)).wrapping_mul(0x100000001b3));
 assert_eq!(fingerprint,0x406c0167e52c856c,"review changed RunThreads algorithm");
 fs::write(output.join("notex_reference_run_threads.inc"),body).unwrap();
 let changed=fs::read_to_string(adapter).unwrap();
 let mut source=original.clone();source.replace_range(start..end,&changed);source.insert_str(0,"#include <exception>\n");
 fs::write(output.join("RunThreads.h"),source).unwrap();
 fs::write(output.join("notex_run_threads_source_fingerprint.txt"),format!("{fingerprint:016x}\n")).unwrap();
}
