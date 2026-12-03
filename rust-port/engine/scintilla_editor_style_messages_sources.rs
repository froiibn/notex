use std::{fs,path::Path};
pub fn replace(source:&mut String,manifest:&Path,output:&Path){
 for name in ["editor_style_messages_ffi.h","editor_style_messages_callback.inc"]{let file=manifest.join("engine").join(name);println!("cargo:rerun-if-changed={}",file.display());fs::copy(file,output.join(format!("notex_{name}"))).unwrap();}
 let mut reference=String::new();let mut methods=String::new();
 for(signature,set,returned)in[("void Editor::StyleSetMessage(",true,""),("sptr_t Editor::StyleGetMessage(",false,"return result;")]{
  let start=source.find(signature).expect("original style message");let brace=start+source[start..].find('{').unwrap();let end=brace+source[brace..].find("\n}").unwrap()+2;
  reference.push_str(&source[start..end]);reference.push('\n');
  let body=format!("\n#include \"notex_editor_style_messages_callback.inc\"\n const auto result=notex_editor_style_message(&context,{set},static_cast<unsigned>(iMessage),lParam,callback);if(context.failure)std::rethrow_exception(context.failure);{returned}\n");
  let method=format!("{}{}\n}}\n",&source[start..brace+1],body);source.replace_range(start..end,&method);methods.push_str(&method);
 }
 fs::write(output.join("notex_reference_editor_style_messages.inc"),reference).unwrap();fs::write(output.join("notex_editor_style_messages_methods.inc"),methods).unwrap();
 let at=source.find("void Editor::StyleSetMessage(").unwrap();source.insert_str(at,"#include \"notex_editor_style_messages_ffi.h\"\n");source.insert_str(0,"#include <exception>\n");
}
