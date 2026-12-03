use std::{fs,path::{Path,PathBuf}};
pub fn prepare(manifest:&Path,output:&Path)->[PathBuf;2]{
 let mut loader=fs::read_to_string(manifest.join("engine/scintilla_document_loader.cxx")).unwrap().replace("\r\n","\n");
 let first=loader.find("extern \"C\" ILoader *notex_utf8_loader_create(").unwrap();fs::write(output.join("notex_reference_utf8_loader_control.inc"),&loader[first..]).unwrap();
 let adapter=fs::read_to_string(manifest.join("engine/scintilla_loader_control_adapter.inc")).unwrap();fs::write(output.join("notex_utf8_loader_control_methods.inc"),&adapter).unwrap();loader.replace_range(first..,&adapter);loader.insert_str(0,"#include <cstdint>\n#include \"scintilla_ffi_exceptions.h\"\n");
 let mut cache=fs::read_to_string(manifest.join("engine/scintilla_position_cache.cxx")).unwrap().replace("\r\n","\n");
 cache.insert_str(0,"#include <cstddef>\nextern \"C\" size_t notex_position_native_hash(size_t,size_t,bool)noexcept;\nextern \"C\" bool notex_position_surface_measure(void*,bool,bool(*)(void*,unsigned)noexcept)noexcept;\n");
 let old="return std::hash<std::string_view>{}({bytes, length}) ^\n\t\t\t\t\t(std::hash<unsigned int>{}(id) << 1) ^ static_cast<size_t>(utf8);";assert!(cache.contains(old));
 cache=cache.replace(old,"return notex_position_native_hash(std::hash<std::string_view>{}({bytes,length}),std::hash<unsigned int>{}(id),utf8);");
 let first=cache.find("\t\t\t\tauto &measure = *static_cast<Context *>(state);").unwrap();let end=first+cache[first..].find("\n\t\t\t},").unwrap();
 fs::write(output.join("notex_reference_position_surface_measure.inc"),&cache[first..end]).unwrap();
 let new=r#"
struct MeasureContext{Context&measure;const PositionCacheRequest*input;};MeasureContext context{*static_cast<Context*>(state),input};
return notex_position_surface_measure(&context,input->unicode,[](void*opaque,unsigned method)noexcept{
auto&context=*static_cast<MeasureContext*>(opaque);auto&measure=context.measure;const auto*input=context.input;const std::string_view textView(input->text,input->length);
try{switch(method){case 0:measure.surface->MeasureWidths(measure.font,textView,input->positions);break;case 1:measure.surface->MeasureWidthsUTF8(measure.font,textView,input->positions);break;default:return false;}return true;}
catch(...){measure.failure=std::current_exception();return false;}
});"#;
 fs::write(output.join("notex_position_surface_measure.inc"),new).unwrap();cache.replace_range(first..end,new);
 let paths=[output.join("notex_scintilla_document_loader.cxx"),output.join("notex_scintilla_position_cache_adapter.cxx")];for(path,source)in paths.iter().zip([loader,cache]){fs::write(path,source).unwrap();}paths
}
