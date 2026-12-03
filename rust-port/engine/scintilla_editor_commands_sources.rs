use std::{fs,path::Path};
pub fn replace(source:&mut String,repository:&Path,manifest:&Path,output:&Path){
 let messages=repository.join("scintilla/include/ScintillaMessages.h");
 println!("cargo:rerun-if-changed={}",messages.display());
 let text=fs::read_to_string(messages).expect("read Scintilla command IDs");
 let mut constants=String::new();
 for line in text.lines(){
  if let Some((name,value))=line.trim().trim_end_matches(',').split_once(" = ")
   && value.parse::<i32>().is_ok(){constants.push_str(&format!("pub const {name}:i32={value};\n"));}
 }
 assert!(constants.contains("pub const LineDown:"));
 fs::write(output.join("notex_editor_messages.rs"),constants).expect("write Rust editor command IDs");
 for file in ["editor_commands_ffi.h","editor_commands_key_command.inc","editor_commands_key_down.inc"]{
  let path=manifest.join("engine").join(file);println!("cargo:rerun-if-changed={}",path.display());
  fs::copy(path,output.join(format!("notex_{file}"))).expect("copy editor command ABI");
 }
 for (method,reference,adapter) in [
  ("int Editor::KeyCommand(","notex_reference_editor_key_command.inc","notex_editor_commands_key_command.inc"),
  ("int Editor::KeyDownWithModifiers(","notex_reference_editor_key_down.inc","notex_editor_commands_key_down.inc"),
 ]{
  let start=source.find(method).expect("original editor keyboard method");
  let open=start+source[start..].find(" {\n").expect("editor command body")+2;
  let end=open+source[open..].find("\n}\n").expect("end editor command method");
  fs::write(output.join(reference),&source[start..end+3]).expect("save independent keyboard reference");
  source.replace_range(open..end,&format!("\n#include \"{adapter}\""));
 }
 let at=source.find("int Editor::KeyCommand(").unwrap();
 source.insert_str(at,"#include \"notex_editor_commands_ffi.h\"\n");
}
