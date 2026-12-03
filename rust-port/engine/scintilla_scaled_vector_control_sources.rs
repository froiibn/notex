use std::{fs,path::{Path,PathBuf}};
pub fn prepare(repository:&Path,manifest:&Path,output:&Path)->PathBuf{
 let mut source=fs::read_to_string(manifest.join("engine/scintilla_scaled_vector.cxx")).unwrap().replace("\r\n","\n");
 let first=source.find("size_t ScaledVector::Size()").unwrap();let last=source.rfind("\n}\n").unwrap();
 fs::write(output.join("notex_reference_before_scaled_vector.inc"),source[first..last].replace("notex_scaled_vector_width(value)","NotexBeforeScaledWidth(value)")).unwrap();
 let adapter=fs::read_to_string(manifest.join("engine/scintilla_scaled_vector_control_adapter.inc")).unwrap();
 source.replace_range(first..last,&adapter);source.insert_str(0,"#include \"scintilla_ffi_exceptions.h\"\n");
 fs::write(output.join("notex_scaled_vector_control_methods.inc"),adapter).unwrap();
 let original=fs::read_to_string(repository.join("scintilla/src/UndoHistory.cxx")).unwrap().replace("\r\n","\n");
 let first=original.find("template <typename T>\nvoid VectorTruncate(").unwrap();let last=original.find("\nUndoActionType::UndoActionType()").unwrap();
 fs::write(output.join("notex_reference_scaled_vector_control.inc"),&original[first..last]).unwrap();
 let header=fs::read_to_string(repository.join("scintilla/src/UndoHistory.h")).unwrap().replace("\r\n","\n");let first=header.find("struct SizeMax {").unwrap();let last=header.find("\nclass UndoActionType {").unwrap();
 fs::write(output.join("notex_scaled_vector_control_classes.inc"),&header[first..last]).unwrap();
 let path=output.join("notex_scintilla_scaled_vector.cxx");fs::write(&path,source).unwrap();path
}
