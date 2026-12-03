use std::{fs,path::Path};
pub fn postprocess(path:&Path,manifest:&Path,out:&Path){
let mut source=fs::read_to_string(path).unwrap().replace("\r\n","\n");
for file in ["listbox_geometry_ffi.h","listbox_geometry_callback.inc"]{let original=manifest.join("engine").join(file);println!("cargo:rerun-if-changed={}",original.display());fs::copy(original,out.join(format!("notex_{file}"))).unwrap();}
source.insert_str(0,"#include \"notex_listbox_geometry_ffi.h\"\n");
let old="return static_cast<int>(std::ceil(deviceScaleFactor));";assert_eq!(source.matches(old).count(),1);source=source.replace(old,"return notex_listbox_scale(deviceScaleFactor);");
for(name,signature,kind,ret,args)in[
("offset","int ListBoxX::TextOffset() const noexcept",0,"scalar","0,0"),
("height","int ListBoxX::ItemHeight() const noexcept",1,"scalar","0,0"),
("width","int ListBoxX::MinClientWidth() const noexcept",2,"scalar","0,0"),
("min","POINT ListBoxX::MinTrackSize() const noexcept",3,"point","0,0"),
("max","POINT ListBoxX::MaxTrackSize() const noexcept",4,"point","0,0"),
("caret","int ListBoxX::CaretFromEdge()",5,"scalar","0,0"),
("resize","void ListBoxX::ResizeToCursor()",6,"void","0,0"),
("start","void ListBoxX::StartResize(WPARAM hitCode)",7,"void","static_cast<ptrdiff_t>(hitCode),0"),
("hit","LRESULT ListBoxX::NcHitTest(WPARAM wParam, LPARAM lParam) const",8,"scalar","static_cast<ptrdiff_t>(wParam),lParam"),
("centre","void ListBoxX::CentreItem(int n)",9,"void","n,0"),
]{let start=source.find(signature).unwrap();let open=start+source[start..].find(" {\n").unwrap()+2;let end=open+source[open..].find("\n}\n").unwrap();fs::write(out.join(format!("notex_reference_listbox_geometry_{name}.inc")),&source[start..end+3]).unwrap();let returner=match ret{"scalar"=>"return static_cast<decltype(result)>(result);","point"=>"return POINT{static_cast<LONG>(frame.point.x),static_cast<LONG>(frame.point.y)};",_=>""};let body=format!("\n#include \"notex_listbox_geometry_callback.inc\"\n const auto result=notex_listbox_geometry(&context,{kind},{args},callback,&frame);\n if(context.failure)std::rethrow_exception(context.failure);\n {returner}\n");fs::write(out.join(format!("notex_listbox_geometry_{name}_body.inc")),&body).unwrap();source.replace_range(open..end,&body);}
fs::write(path,source).unwrap();}
