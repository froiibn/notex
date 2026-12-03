use std::{fs,path::{Path,PathBuf}};
pub fn generate(input:&Path,manifest:&Path,out:&Path)->PathBuf{
 let mut source=fs::read_to_string(input).unwrap().replace("\r\n","\n");let original=source.clone();
 let needle="DefaultLexer(literate_ ? \"literatehaskell\" : \"haskell\", literate_ ? SCLEX_LITERATEHASKELL : SCLEX_HASKELL)";
 if source.contains(needle){
  let begin=source.find("LexerHaskell(bool literate_)").unwrap();let open=begin+source[begin..].find('{').unwrap();let end=open+source[open..].find('}').unwrap();
  fs::write(out.join("notex_reference_lexer_front_haskell_ctor.inc"),&source[begin..=end]).unwrap();
  let replacement="DefaultLexer(std::array<const char*,2>{\"haskell\",\"literatehaskell\"}[notex_lexer_front_choose(literate_,1,0)],std::array<int,2>{SCLEX_HASKELL,SCLEX_LITERATEHASKELL}[notex_lexer_front_choose(literate_,1,0)])";
  let body=source[begin..=end].replace(needle,replacement);fs::write(out.join("notex_lexer_front_haskell_ctor.inc"),body).unwrap();source.replace_range(begin..=end,&source[begin..=end].replace(needle,replacement));
 }
 if source.contains("LexerAsm(const char *languageName_"){
  let begin=source.find("LexerAsm(const char *languageName_").unwrap();let open=begin+source[begin..].find('{').unwrap();let end=open+source[open..].find('}').unwrap();let old=&source[begin..=end];
  let table="(language_ == SCLEX_ASM) ? lexicalClassesAsm : lexicalClassesAs";let size="(language_ == SCLEX_ASM) ? std::size(lexicalClassesAsm) : std::size(lexicalClassesAs)";
  if old.contains(table){assert!(old.contains(size));let selector="notex_lexer_front_choose(notex_lexer_front_equal(language_,SCLEX_ASM),0,1)";
   let new=old.replace(table,&format!("std::array<const LexicalClass*,2>{{lexicalClassesAsm,lexicalClassesAs}}[{selector}]")).replace(size,&format!("std::array<size_t,2>{{std::size(lexicalClassesAsm),std::size(lexicalClassesAs)}}[{selector}]"));
   fs::write(out.join("notex_reference_lexer_front_asm_ctor.inc"),old).unwrap();fs::write(out.join("notex_lexer_front_asm_ctor.inc"),&new).unwrap();source.replace_range(begin..=end,&new);
  }
 }
 if source==original{return input.to_path_buf();}
 let ffi=manifest.join("engine/lexer_front_controllers_ffi.h");println!("cargo:rerun-if-changed={}",ffi.display());fs::copy(ffi,out.join("notex_lexer_front_controllers_ffi.h")).unwrap();
 source.insert_str(0,"#include <array>\n#include \"notex_lexer_front_controllers_ffi.h\"\n");let path=out.join(format!("notex_front_defaults_{}",input.file_name().unwrap().to_str().unwrap()));fs::write(&path,source).unwrap();path
}
