use std::{fs,path::Path};
pub fn prepare(repository:&Path,output:&Path){
    let source=fs::read_to_string(repository.join("scintilla/src/Editor.cxx")).unwrap().replace("\r\n","\n");
    let prefix=source.find("using namespace Scintilla;").unwrap();
    fs::write(output.join("notex_editor_dispatch_headers.inc"),&source[..prefix]).unwrap();
    let first=source.find("sptr_t Editor::WndProc(").unwrap();let end=first+source[first..].find("\n}\n").unwrap()+2;
    fs::write(output.join("notex_reference_editor_dispatch.inc"),source[first..end].replacen("Editor::WndProc(","DispatchEditor::Original(",1)).unwrap();
    let mut helpers=String::new();
    for signature in ["sptr_t SPtrFromPtr(","constexpr bool ValidAlpha(","constexpr KeyMod KeyModFromWParam(","constexpr Keys KeysFromWParam("]{
        let first=source.find(signature).unwrap();let end=first+source[first..].find("\n}\n").unwrap()+2;helpers.push_str(&source[first..end]);helpers.push('\n');
    }
    fs::write(output.join("notex_editor_dispatch_helpers.inc"),helpers).unwrap();
}
