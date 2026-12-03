use std::{fs,path::Path};
pub fn replace(source:&mut String,manifest:&Path,output:&Path){
 for name in ["editor_wrapping_ffi.h","editor_wrapping_callback.inc"]{let file=manifest.join("engine").join(name);println!("cargo:rerun-if-changed={}",file.display());fs::copy(file,output.join(format!("notex_{name}"))).unwrap();}
 let mut reference=String::new();let mut methods=String::new();
 for(signature,kind,input,surface,returns)in[
  ("bool Editor::Wrapping()",0,"{}","nullptr",true),
  ("void Editor::NeedWrapping(",1,"{docLineStart,docLineEnd}","nullptr",false),
  ("bool Editor::WrapOneLine(",2,"{lineToWrap}","surface",true),
  ("bool Editor::WrapBlock(",3,"{lineToWrap,lineToWrapEnd}","surface",true),
  ("bool Editor::WrapLines(",4,"{static_cast<int>(ws)}","nullptr",true),
 ]{
  let start=source.find(signature).expect("original editor wrapping");let brace=start+source[start..].find('{').unwrap();let end=brace+source[brace..].find("\n}").unwrap()+2;
  reference.push_str(&source[start..end]);reference.push('\n');
  let returned=if returns{"return result;"}else{"static_cast<void>(result);"};
  let body=format!("\n Surface *const notexSurface={surface};\n#include \"notex_editor_wrapping_callback.inc\"\n const NotexWrapValue input{input};const bool result=notex_editor_wrapping(&context,{kind},&input,callback);if(context.failure)std::rethrow_exception(context.failure);{returned}\n");
  let method=format!("{}{}\n}}\n",&source[start..brace+1],body);source.replace_range(start..end,&method);methods.push_str(&method);
 }
 fs::write(output.join("notex_reference_editor_wrapping.inc"),reference).unwrap();fs::write(output.join("notex_editor_wrapping_methods.inc"),methods).unwrap();
 let at=source.find("bool Editor::Wrapping()").unwrap();source.insert_str(at,"#include \"notex_editor_wrapping_ffi.h\"\n");source.insert_str(0,"#include <exception>\n");
}
