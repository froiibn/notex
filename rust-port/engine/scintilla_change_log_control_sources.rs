use std::{fs,path::{Path,PathBuf}};
fn remove(source:&mut String,signature:&str){let first=source.find(signature).unwrap_or_else(||panic!("change-log {signature}"));let last=first+source[first..].find("\n}\n").unwrap()+2;source.replace_range(first..last,"");}
pub fn postprocess(path:&Path,manifest:&Path,output:&Path)->PathBuf{
 let mut source=fs::read_to_string(path).unwrap().replace("\r\n","\n");
 let abi=r#"extern "C" bool notex_change_pointer_present(const void*)noexcept;
extern "C" const void*notex_change_optional_log(const void*,const void*)noexcept;
extern "C" bool notex_change_lengths_equal(intptr_t,intptr_t)noexcept;
"#;
 let at=source.find("namespace Scintilla::Internal {").unwrap()+"namespace Scintilla::Internal {".len();source.insert_str(at,abi);
 for signature in ["void ChangeLog::Clear(","void ChangeLog::InsertSpace(","void ChangeLog::DeleteRange(","void ChangeLog::PushDeletionAt(","void ChangeLog::InsertFrontDeletionAt(","void ChangeLog::SaveHistoryForDelete(","void ChangeLog::DeleteRangeSavingHistory(","void ChangeLog::Check()","void ChangeHistory::StartReversion()","void ChangeHistory::EndReversion()","void ChangeHistory::SetSavePoint()","void ChangeHistory::Check()"]{remove(&mut source,signature);}
 source=source.replace("return editions ? HistoryEditions{editions->data(), editions->size(), true} : HistoryEditions{};","return notex_change_pointer_present(editions.get()) ? HistoryEditions{editions->data(), editions->size(), true} : HistoryEditions{};");
 source=source.replace("return reversionContext.log ? &reversion : nullptr;","return static_cast<const HistoryLog*>(notex_change_optional_log(reversionContext.log,&reversion));");
 source=source.replace("if (editions) {","if (notex_change_pointer_present(editions.get())) {");
 source=source.replace("assert(!changeLogReversions || changeLogReversions->Length() == changeLog.Length());","assert(!notex_change_pointer_present(changeLogReversions.get()) || notex_change_lengths_equal(changeLogReversions->Length(),changeLog.Length()));");
 let adapter=fs::read_to_string(manifest.join("engine/scintilla_change_log_control_adapter.inc")).unwrap();
 let boundary=adapter.find("#define NOTEX_REVERSION_CONTEXT").unwrap();
 fs::write(output.join("notex_change_log_control_methods.inc"),&adapter[..boundary]).unwrap();
 fs::write(output.join("notex_change_reversion_control_methods.inc"),&adapter[boundary..]).unwrap();
 let original=fs::read_to_string(manifest.parent().unwrap().join("scintilla/src/ChangeHistory.cxx")).unwrap().replace("\r\n","\n");
 let mut reference=String::new();
 for signature in ["void ChangeLog::Clear(","void ChangeLog::InsertSpace(","void ChangeLog::DeleteRange(","void ChangeLog::PushDeletionAt(","void ChangeLog::InsertFrontDeletionAt(","void ChangeLog::SaveHistoryForDelete(","void ChangeLog::DeleteRangeSavingHistory(","void ChangeLog::Check()"]{
 let first=original.find(signature).unwrap();let end=first+original[first..].find("\n}\n").unwrap()+2;reference.push_str(&original[first..end]);reference.push('\n');
 }
 fs::write(output.join("notex_reference_change_log_control_methods.inc"),reference).unwrap();
 let mut reference=String::new();for signature in ["void ChangeHistory::StartReversion()","void ChangeHistory::EndReversion()","void ChangeHistory::SetSavePoint()","void ChangeHistory::Check()"]{
 let first=original.find(signature).unwrap();let end=first+original[first..].find("\n}\n").unwrap()+2;reference.push_str(&original[first..end]);reference.push('\n');}
 fs::write(output.join("notex_reference_change_reversion_control_methods.inc"),reference).unwrap();
 let at=source.rfind("\n}\n").unwrap();source.insert_str(at,&adapter);source.insert_str(0,"#include <optional>\n");
 fs::write(path,source).unwrap();path.to_owned()
}
