use std::{fs,path::Path};
pub fn replace(source:&mut String,manifest:&Path,output:&Path){
 for name in ["editor_visibility_ffi.h","editor_visibility_callback.inc"]{let file=manifest.join("engine").join(name);println!("cargo:rerun-if-changed={}",file.display());fs::copy(file,output.join(format!("notex_{name}"))).unwrap();}
 let start=source.find("Editor::XYScrollPosition Editor::XYScrollToMakeVisible(").expect("original full visibility");let brace=start+source[start..].find('{').unwrap();let end=brace+source[brace..].find("\n}").unwrap()+2;
 fs::write(output.join("notex_reference_editor_visibility.inc"),&source[start..end]).unwrap();
 let body="\n#include \"notex_editor_visibility_callback.inc\"\n const NotexVisibilityRequest request{static_cast<unsigned>(options),static_cast<int>(policies.x.policy),policies.x.slop,static_cast<int>(policies.y.policy),policies.y.slop,0};NotexVisibilityValue result;notex_editor_visibility(&context,&request,&result,callback);if(context.failure)std::rethrow_exception(context.failure);return XYScrollPosition(static_cast<int>(result.a),result.b);\n";
 let method=format!("{}{}\n}}\n",&source[start..brace+1],body);source.replace_range(start..end,&method);fs::write(output.join("notex_editor_visibility_method.inc"),method).unwrap();source.insert_str(start,"#include \"notex_editor_visibility_ffi.h\"\n");source.insert_str(0,"#include <exception>\n");
}
