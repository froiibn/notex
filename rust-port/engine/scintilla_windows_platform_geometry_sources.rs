use std::{fs,path::Path};
pub fn postprocess(path:&Path,manifest:&Path,output:&Path){
 let mut source=fs::read_to_string(path).unwrap().replace("\r\n","\n");let file=manifest.join("engine/windows_platform_geometry_ffi.h");println!("cargo:rerun-if-changed={}",file.display());fs::copy(file,output.join("notex_windows_platform_geometry_ffi.h")).unwrap();let mut originals=String::new();let mut methods=String::new();
 for(signature,kind,locals,operations,result)in[
 ("RECT RectFromMonitor(HMONITOR hMonitor) noexcept",0,"MONITORINFO info{};RECT work{};NotexPlatformGeometryValue value{};",r#"
 case 0:info.cbSize=sizeof(info);v.a=GetMonitorInfo(hMonitor,&info);break;
 case 1:v.left=info.rcWork.left;v.top=info.rcWork.top;v.right=info.rcWork.right;v.bottom=info.rcWork.bottom;break;
 case 2:work={};v.a=::SystemParametersInfoA(SPI_GETWORKAREA,0,&work,0);break;
 case 3:v.left=work.left;v.top=work.top;v.right=work.right;v.bottom=work.bottom;break;
 "#,"return RECT{static_cast<LONG>(value.left),static_cast<LONG>(value.top),static_cast<LONG>(value.right),static_cast<LONG>(value.bottom)};"),
 ("void Window::SetPositionRelative(PRectangle rc, const Window *relativeTo)",1,"NotexPlatformGeometryValue value{rc.left,rc.top,rc.right,rc.bottom,0,0};",r#"
 case 0:static_assert(WS_POPUP==0x80000000u);v.a=GetWindowStyle(HwndFromWindowID(wid));break;
 case 1:{POINT point{};::ClientToScreen(HwndFromWindow(*relativeTo),&point);v.a=point.x;v.b=point.y;break;}
 case 2:{const RECT rectangle=RectFromPRectangle(PRectangle(v.left,v.top,v.right,v.bottom));const HMONITOR monitor=MonitorFromRect(&rectangle,MONITOR_DEFAULTTONEAREST);const RECT work=RectFromMonitor(monitor);v.left=work.left;v.top=work.top;v.right=work.right;v.bottom=work.bottom;break;}
 case 3:SetPosition(PRectangle(v.left,v.top,v.right,v.bottom));break;
 "#,""),
 ("PRectangle Window::GetMonitorRect(Point pt)",2,"NotexPlatformGeometryValue value{pt.x,pt.y,0,0,0,0};",r#"
 case 0:{const auto position=GetPosition();v.left=position.left;v.top=position.top;v.right=position.right;v.bottom=position.bottom;break;}
 case 1:{const POINT point{static_cast<LONG>(v.left),static_cast<LONG>(v.top)};const HMONITOR monitor=MonitorFromPoint(point,MONITOR_DEFAULTTONEAREST);const RECT work=RectFromMonitor(monitor);v.left=work.left;v.top=work.top;v.right=work.right;v.bottom=work.bottom;break;}
 "#,"return PRectangle(value.left,value.top,value.right,value.bottom);"),
 ]{
  let first=source.find(signature).unwrap();let open=first+source[first..].find('{').unwrap();let end=open+source[open..].find("\n}\n").unwrap()+2;originals.push_str(&source[first..end]);originals.push('\n');
  let body=format!(r#"{locals}
 std::exception_ptr failure;auto call=[&](unsigned int operation,NotexPlatformGeometryValue&v){{switch(operation){{{operations}}}}};
 struct Context{{decltype(call)&native;std::exception_ptr&failure;}}context{{call,failure}};
 const auto native=+[](void*opaque,unsigned int operation,NotexPlatformGeometryValue*value)noexcept{{auto&context=*static_cast<Context*>(opaque);try{{context.native(operation,*value);return true;}}catch(...){{context.failure=std::current_exception();return false;}}}};
 notex_windows_platform_geometry(&context,native,{kind},&value);if(failure)std::rethrow_exception(failure);{result}
 "#);
  let changed=format!("{signature}{{{body}}}\n");source.replace_range(first..end,&changed);methods.push_str(&changed);
 }
 fs::write(output.join("notex_reference_windows_platform_geometry.inc"),originals).unwrap();fs::write(output.join("notex_windows_platform_geometry_methods.inc"),methods).unwrap();source.insert_str(0,"#include <exception>\n#include \"notex_windows_platform_geometry_ffi.h\"\n");fs::write(path,source).unwrap();
}
