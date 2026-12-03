use std::{fs,path::{Path,PathBuf}};
pub fn prepare(manifest:&Path,output:&Path)->PathBuf{
 let mut source=fs::read_to_string(manifest.join("engine/scintilla_run_styles.cxx")).unwrap().replace("\r\n","\n");
 let declarations=r#"
struct NotexRunStyleSeed{ptrdiff_t index,count;int value;};
extern "C" NotexRunStyleSeed notex_run_style_seed()noexcept;
extern "C" ptrdiff_t notex_run_style_next_index(ptrdiff_t)noexcept;
extern "C" int notex_run_storage_next(int,size_t*)noexcept;
extern "C" bool notex_run_all_same_as(const void*,bool(*)(const void*)noexcept,int(*)(const void*)noexcept,int)noexcept;
extern "C" ptrdiff_t notex_run_end_position(const void*,ptrdiff_t(*)(const void*,ptrdiff_t)noexcept,ptrdiff_t(*)(const void*,ptrdiff_t)noexcept,ptrdiff_t)noexcept;
template<class Action>void NotexRunStorage(int method,Action action){size_t step=0;int op;while((op=notex_run_storage_next(method,&step))>=0)action(op);}
"#;
 let marker="using namespace Scintilla::Internal;";let at=source.find(marker).unwrap()+marker.len();source.insert_str(at,declarations);
 source=source.replace("return AllSame() && styles.ValueAt(0) == value;",r#"return notex_run_all_same_as(this,[](const void*state)noexcept{return static_cast<const RunStyles*>(state)->AllSame();},[](const void*state)noexcept->int{return static_cast<const RunStyles*>(state)->styles.ValueAt(0);},value);"#);
 source=source.replace("return starts.PositionFromPartition(starts.PartitionFromPosition(position) + 1);",r#"using Starts=Partitioning<Distance>;return static_cast<Distance>(notex_run_end_position(&starts,[](const void*state,ptrdiff_t pos)noexcept->ptrdiff_t{return static_cast<const Starts*>(state)->PartitionFromPosition(static_cast<Distance>(pos));},[](const void*state,ptrdiff_t run)noexcept->ptrdiff_t{return static_cast<const Starts*>(state)->PositionFromPartition(static_cast<Distance>(run));},position));"#);
 let old="\tstyles.InsertValue(0, 2, 0);";assert_eq!(source.matches(old).count(),2);
 // Replace the larger reset body first so its initialization is not rewritten twice.
 let reset="\tstarts = Partitioning<Distance>();\n\tstyles = SplitVector<Style>();\n\tstyles.InsertValue(0, 2, 0);";assert!(source.contains(reset));
 source=source.replace(reset,r#"NotexRunStorage(1,[&](int op){switch(op){case 0:starts=Partitioning<Distance>();break;case 1:styles=SplitVector<Style>();break;case 2:{const auto seed=notex_run_style_seed();styles.InsertValue(seed.index,seed.count,static_cast<Style>(seed.value));break;}}});"#);
 source=source.replace(old,r#"NotexRunStorage(0,[&](int op){switch(op){case 2:{const auto seed=notex_run_style_seed();styles.InsertValue(seed.index,seed.count,static_cast<Style>(seed.value));break;}}});"#);
 let insert="\t\t\tstatic_cast<Starts *>(starts_)->InsertPartition(static_cast<Distance>(run), static_cast<Distance>(position));\n\t\t\tstatic_cast<Styles *>(styles_)->InsertValue(run, 1, static_cast<Style>(style));";assert!(source.contains(insert));
 source=source.replace(insert,r#"NotexRunStorage(2,[&](int op){switch(op){case 3:static_cast<Starts*>(starts_)->InsertPartition(static_cast<Distance>(run),static_cast<Distance>(position));break;case 4:static_cast<Styles*>(styles_)->InsertValue(run,1,static_cast<Style>(style));break;}});"#);
 let insert="\t\t\tstatic_cast<Starts *>(starts_)->InsertPartitions(static_cast<Distance>(run), positions.data(), positions.size());\n\t\t\tstatic_cast<Styles *>(styles_)->Insert(run, static_cast<Style>(value));\n\t\t\tstatic_cast<Styles *>(styles_)->Insert(run + 1, static_cast<Style>(previous));";assert!(source.contains(insert));
 source=source.replace(insert,r#"NotexRunStorage(3,[&](int op){switch(op){case 5:static_cast<Starts*>(starts_)->InsertPartitions(static_cast<Distance>(run),positions.data(),positions.size());break;case 6:static_cast<Styles*>(styles_)->Insert(run,static_cast<Style>(value));break;case 7:static_cast<Styles*>(styles_)->Insert(notex_run_style_next_index(run),static_cast<Style>(previous));break;}});"#);
 let remove="\t\t\tstatic_cast<Starts *>(starts_)->RemovePartition(static_cast<Distance>(run));\n\t\t\tstatic_cast<Styles *>(styles_)->DeleteRange(run, 1);";assert!(source.contains(remove));
 source=source.replace(remove,r#"NotexRunStorage(4,[&](int op){switch(op){case 8:static_cast<Starts*>(starts_)->RemovePartition(static_cast<Distance>(run));break;case 9:static_cast<Styles*>(styles_)->DeleteRange(run,1);break;}});"#);
 let path=output.join("notex_scintilla_run_styles.cxx");fs::write(&path,source).unwrap();path
}
