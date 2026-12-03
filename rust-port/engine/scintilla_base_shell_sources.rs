use std::{fs,path::Path};
pub fn replace(source:&mut String,manifest:&Path,output:&Path){
    *source=source.replace("\r\n","\n");let mut reference=String::new();
    for signature in ["void ScintillaBase::Command(","void ScintillaBase::ListNotify(","void ScintillaBase::MoveImeCarets(","void ScintillaBase::DrawImeIndicator(","bool ScintillaBase::ShouldDisplayPopup(","void ScintillaBase::ContextMenu(","void ScintillaBase::CancelModes(","void ScintillaBase::ButtonDownWithModifiers(","void ScintillaBase::RightButtonDownWithModifiers(","void ScintillaBase::Finalise(","void ScintillaBase::AutoCompleteSelection(","void ScintillaBase::NotifyStyleToNeeded(","LexState *ScintillaBase::DocumentLexState("] {
        let first=source.find(signature).expect("base shell method");let end=first+source[first..].find("\n}\n").expect("base shell method end")+2;
        reference.push_str(&source[first..end]);reference.push('\n');source.replace_range(first..end,"");
    }
    fs::write(output.join("notex_reference_base_shell.inc"),reference).unwrap();
    let file=manifest.join("engine/base_shell_adapter.inc");println!("cargo:rerun-if-changed={}",file.display());let adapter=fs::read_to_string(file).unwrap();fs::write(output.join("notex_base_shell_adapter.inc"),&adapter).unwrap();source.push_str(&adapter);source.insert_str(0,"#include <exception>\n");
}
