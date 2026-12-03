use std::{fs,path::{Path,PathBuf}};
fn method(source:&str,signature:&str)->String{let first=source.find(signature).unwrap();let last=first+source[first..].find("\n}\n").unwrap()+2;source[first..last].to_owned()}
pub fn prepare(repository:&Path,manifest:&Path,output:&Path)->[PathBuf;3]{
 let case=fs::read_to_string(manifest.join("engine/scintilla_case.cxx")).unwrap().replace("\r\n","\n");
 let original_selector=method(&case,"ICaseConverter *ConverterFor(");
 fs::write(output.join("notex_reference_case_converter_selector.inc"),&original_selector).unwrap();
 let replacement="ICaseConverter *ConverterFor(CaseConversion conversion){return reinterpret_cast<ICaseConverter*>(notex_case_converter_pointer(static_cast<int>(conversion),reinterpret_cast<uintptr_t>(&fold),reinterpret_cast<uintptr_t>(&upper),reinterpret_cast<uintptr_t>(&lower)));}";
 let mut case=case.replace(&original_selector,replacement).replace("text.size() * maxExpansionCaseConversion","notex_case_string_capacity(text.size(),maxExpansionCaseConversion)");
 case.insert_str(0,"#include <cstdint>\nextern \"C\" uintptr_t notex_case_converter_pointer(int,uintptr_t,uintptr_t,uintptr_t)noexcept;\nextern \"C\" size_t notex_case_string_capacity(size_t,size_t)noexcept;\n");
 // size_t must be defined before declarations for the standalone native adapter.
 case.insert_str(0,"#include <cstddef>\n");
 fs::write(output.join("notex_case_converter_selector.inc"),replacement).unwrap();
 let byte=fs::read_to_string(manifest.join("engine/scintilla_byte_classes.cxx")).unwrap().replace("\r\n","\n");
 let byte_original=fs::read_to_string(repository.join("scintilla/src/CaseFolder.cxx")).unwrap().replace("\r\n","\n");
 fs::write(output.join("notex_reference_byte_unicode_selector.inc"),method(&byte_original,"size_t CaseFolderUnicode::Fold(")).unwrap();
 let old=method(&byte,"size_t CaseFolderUnicode::Fold(");
 let new=old.replace("lenMixed == 1 && sizeFolded > 0","notex_case_unicode_single_byte(lenMixed,sizeFolded)");
 assert_ne!(old,new);
 let mut byte=byte.replace(&old,&new);byte.insert_str(0,"#include <cstddef>\nextern \"C\" bool notex_case_unicode_single_byte(size_t,size_t)noexcept;\n");
 fs::write(output.join("notex_byte_unicode_selector.inc"),new).unwrap();
 let selection=fs::read_to_string(manifest.join("engine/scintilla_selection.cxx")).unwrap().replace("\r\n","\n");
 let old=method(&selection,"void Selection::DropSelection(");let new=old.replace("ranges.size() > 1 && remove < ranges.size()","notex_selection_drop_allowed(ranges.size(),remove)");assert_ne!(old,new);
 let original=fs::read_to_string(repository.join("scintilla/src/Selection.cxx")).unwrap().replace("\r\n","\n");
 fs::write(output.join("notex_reference_selection_drop_selector.inc"),method(&original,"void Selection::DropSelection(")).unwrap();
 fs::write(output.join("notex_selection_drop_selector.inc"),&new).unwrap();
 let mut selection=selection.replace(&old,&new);selection.insert_str(0,"#include <cstddef>\nextern \"C\" bool notex_selection_drop_allowed(size_t,size_t)noexcept;\n");
 let paths=[output.join("notex_scintilla_case.cxx"),output.join("notex_scintilla_byte_classes.cxx"),output.join("notex_scintilla_selection_adapter.cxx")];
 for (path,source) in paths.iter().zip([case,byte,selection]){fs::write(path,source).unwrap();}paths
}
