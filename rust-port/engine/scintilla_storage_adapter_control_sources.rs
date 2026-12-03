use std::{fs,path::{Path,PathBuf}};
pub fn prepare(manifest:&Path,output:&Path)->[PathBuf;2]{
 let mut contraction=fs::read_to_string(manifest.join("engine/scintilla_contraction.cxx")).unwrap().replace("\r\n","\n");
 let declaration=r#"#include <cstddef>
extern "C" size_t notex_native_storage_width(bool)noexcept;
extern "C" ptrdiff_t notex_contraction_initial_lines()noexcept;
extern "C" bool notex_contraction_native_flag(int)noexcept;
extern "C" void notex_contraction_storage_sequence(void*,void(*)(void*,int,ptrdiff_t),ptrdiff_t,bool);
"#;
 contraction.insert_str(0,declaration);
 let first=contraction.find("\t\t\t[](void *data, ptrdiff_t line) {\n\t\t\t\tauto &storage = Write(data);").unwrap();
 let end=first+contraction[first..].find("\n\t\t\t[](const void *data, ptrdiff_t line) {").unwrap();
 let original=&contraction[first..end];fs::write(output.join("notex_reference_contraction_storage_sequence.inc"),original).unwrap();
 let callback=r#"[](void*data,ptrdiff_t line){
notex_contraction_storage_sequence(data,[](void*data,int op,ptrdiff_t line){auto&storage=Write(data);const auto position=static_cast<Line>(line);switch(op){
case 0:storage.visible.InsertSpace(position,1);break;case 1:storage.visible.SetValueAt(position,1);break;
case 2:storage.expanded.InsertSpace(position,1);break;case 3:storage.expanded.SetValueAt(position,1);break;
case 4:storage.heights.InsertSpace(position,1);break;case 5:storage.heights.SetValueAt(position,1);break;
case 6:storage.foldTexts.InsertSpace(position,1);break;case 7:storage.foldTexts.SetValueAt(position,nullptr);break;
case 8:storage.visible.DeleteRange(position,1);break;case 9:storage.expanded.DeleteRange(position,1);break;
case 10:storage.heights.DeleteRange(position,1);break;case 11:storage.foldTexts.DeletePosition(position);break;
}},line,INSERT);
},
"#;
 contraction.replace_range(first..end,&format!("{}{}",callback.replace("INSERT","true"),callback.replace("INSERT","false")));
 fs::write(output.join("notex_contraction_storage_sequence.inc"),format!("{}{}",callback.replace("INSERT","true"),callback.replace("INSERT","false"))).unwrap();
 contraction=contraction.replace("Read(data).visible.ValueAt(static_cast<Line>(line)) == 1","notex_contraction_native_flag(Read(data).visible.ValueAt(static_cast<Line>(line)))").replace("Read(data).expanded.ValueAt(static_cast<Line>(line)) == 1","notex_contraction_native_flag(Read(data).expanded.ValueAt(static_cast<Line>(line)))");
 contraction=contraction.replace("ContractionState state{1, nullptr,","ContractionState state{notex_contraction_initial_lines(), nullptr,");
 assert!(contraction.contains("if (largeDocument)"));contraction=contraction.replace("if (largeDocument)","if (notex_native_storage_width(largeDocument)==sizeof(Sci::Line))");
 let mut decoration=fs::read_to_string(manifest.join("engine/scintilla_decoration.cxx")).unwrap().replace("\r\n","\n");
 decoration.insert_str(0,r#"#include <cstddef>
extern "C" size_t notex_native_storage_width(bool)noexcept;
extern "C" bool notex_decoration_native_empty(const void*,ptrdiff_t(*)(const void*)noexcept,bool(*)(const void*)noexcept)noexcept;
extern "C" void notex_decoration_native_view(void*,size_t,void(*)(void*,size_t)noexcept)noexcept;
"#);
 let old_empty="bool Empty() const noexcept override { return runs.Runs() == 1 && runs.AllSameAs(0); }";
 assert!(decoration.contains(old_empty));fs::write(output.join("notex_reference_decoration_empty.inc"),old_empty.replace(" override","")).unwrap();
 let new_empty=r#"bool Empty() const noexcept override {return notex_decoration_native_empty(&runs,[](const void*state)noexcept->ptrdiff_t{return static_cast<const RunStyles<Position,int>*>(state)->Runs();},[](const void*state)noexcept{return static_cast<const RunStyles<Position,int>*>(state)->AllSameAs(0);});}"#;
 fs::write(output.join("notex_decoration_empty.inc"),new_empty.replace(" override","")).unwrap();decoration=decoration.replace(old_empty,new_empty);
 let old="for (size_t index = 0; index < count; ++index)\n\t\t\t\t\tview[index] = static_cast<const NativeDecoration *>(entries[index].decoration);";assert!(decoration.contains(old));
 let new_view=r#"struct Context{DecorationView&view;const DecorationEntry*entries;};Context context{view,entries};
notex_decoration_native_view(&context,count,[](void*opaque,size_t index)noexcept{auto&c=*static_cast<Context*>(opaque);c.view[index]=static_cast<const NativeDecoration*>(c.entries[index].decoration);});"#;
 fs::write(output.join("notex_reference_decoration_view.inc"),old).unwrap();fs::write(output.join("notex_decoration_view.inc"),new_view).unwrap();decoration=decoration.replace(old,new_view);
 decoration=decoration.replace("if (largeDocument)","if (notex_native_storage_width(largeDocument)==sizeof(Sci::Position))");
 let paths=[output.join("notex_scintilla_contraction.cxx"),output.join("notex_scintilla_decoration.cxx")];for(path,source)in paths.iter().zip([contraction,decoration]){fs::write(path,source).unwrap();}paths
}
