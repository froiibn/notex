use std::{fs,path::{Path,PathBuf}};
pub fn prepare(manifest:&Path,output:&Path)->PathBuf{
 let mut source=fs::read_to_string(manifest.join("engine/scintilla_undo_policy.cxx")).unwrap().replace("\r\n","\n");
 let first=source.find("const char *UndoHistory::AppendAction(").unwrap();let end=first+source[first..].find("\n}\n").unwrap()+2;
 fs::write(output.join("notex_reference_before_undo_append_control.inc"),&source[first..end]).unwrap();
 let adapter=fs::read_to_string(manifest.join("engine/scintilla_undo_append_control_adapter.inc")).unwrap();source.replace_range(first..end,&adapter);source.insert_str(0,"#include \"scintilla_ffi_exceptions.h\"\n");
 fs::write(output.join("notex_undo_append_control_methods.inc"),adapter).unwrap();
 let first=source.find("struct UndoState {").unwrap();let end=source.find("HistoryActions History(").unwrap();fs::write(output.join("notex_undo_append_control_types.inc"),&source[first..end]).unwrap();
 let path=output.join("notex_scintilla_undo_policy.cxx");fs::write(&path,source).unwrap();path
}
