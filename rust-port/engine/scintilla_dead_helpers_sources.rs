//! Exclude obsolete native policies after their complete Rust caller migrations.
use std::{fs,path::Path};
pub fn postprocess(editor:&Path,document:&Path,position:&Path,output:&Path){
 let mut report=String::new();for(path,name,signature)in[(editor,"ValidAlpha","constexpr bool ValidAlpha("),(document,"IsWordEdge","constexpr bool IsWordEdge("),(position,"AlignUp","constexpr size_t AlignUp(")]{let mut source=fs::read_to_string(path).unwrap();let identifier=|b:u8|b.is_ascii_alphanumeric()||b==b'_';let uses=source.match_indices(name).filter(|(i,_)|(*i==0||!identifier(source.as_bytes()[i-1]))&&(*i+name.len()==source.len()||!identifier(source.as_bytes()[i+name.len()]))).count();assert_eq!(uses,1,"obsolete helper acquired a caller: {name}");let start=source.find(signature).unwrap();let end=start+source[start..].find("\n}\n").unwrap()+2;report.push_str(&source[start..end]);report.push('\n');source.replace_range(start..end,"");fs::write(path,source).unwrap();}
 fs::write(output.join("notex_excluded_obsolete_native_helpers.inc"),report).unwrap();
}
