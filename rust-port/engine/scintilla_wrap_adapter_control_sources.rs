use std::{fs,path::{Path,PathBuf}};
pub fn prepare(manifest:&Path,out:&Path)->PathBuf {
 let input=manifest.join("engine/scintilla_line_wrap.cxx");println!("cargo:rerun-if-changed={}",input.display());
 let mut source=fs::read_to_string(input).unwrap().replace("\r\n","\n");
 let a=source.find("void LineLayout::WrapLine(").unwrap();let b=a+source[a..].find("\n}").unwrap()+2;
 fs::write(out.join("notex_reference_wrap_adapter.inc"),&source[a..b]).unwrap();
 for(old,new) in [
 ("byte + line.lineStart","notex_wrap_adapter_coordinate(byte,line.lineStart,true)"),
 ("boundary - line.lineStart","notex_wrap_adapter_coordinate(boundary,line.lineStart,false)"),
 ("return DiscardLastCombinedCharacter(prefix) ? static_cast<Sci::Position>(prefix.size()) : length;","const bool discarded=DiscardLastCombinedCharacter(prefix);return notex_wrap_adapter_discard(discarded,prefix.size(),length);"),
 ("lines = 0;","lines = notex_wrap_adapter_lines(lines,false);"),
 ("lines++;","lines = notex_wrap_adapter_lines(lines,true);"),
 ]{assert_eq!(source.matches(old).count(),1,"wrap adapter {old}");source=source.replace(old,new);}
 let a=source.find("void LineLayout::WrapLine(").unwrap();let b=a+source[a..].find("\n}").unwrap()+2;
 fs::write(out.join("notex_wrap_adapter.inc"),&source[a..b]).unwrap();
 source.insert_str(0,DECLARATIONS);fs::write(out.join("notex_wrap_adapter_ffi.h"),DECLARATIONS).unwrap();
 let path=out.join("notex_scintilla_line_wrap.cxx");fs::write(&path,source).unwrap();path
}
const DECLARATIONS:&str=r#"
#include <cstddef>
extern "C" ptrdiff_t notex_wrap_adapter_coordinate(ptrdiff_t,ptrdiff_t,bool) noexcept;
extern "C" ptrdiff_t notex_wrap_adapter_discard(bool,size_t,ptrdiff_t) noexcept;
extern "C" int notex_wrap_adapter_lines(int,bool) noexcept;
"#;
