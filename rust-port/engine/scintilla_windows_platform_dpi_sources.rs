use std::{fs,path::Path};
pub fn postprocess(path:&Path,manifest:&Path,output:&Path){
 let mut source=fs::read_to_string(path).unwrap().replace("\r\n","\n");let file=manifest.join("engine/windows_render_basic_bridge.inc");println!("cargo:rerun-if-changed={}",file.display());let bridge=fs::read_to_string(file).unwrap().replace("notex_windows_render_basic","notex_windows_platform_dpi");let mut original=String::new();let mut methods=String::new();
 for(signature,kind,locals,operations,result)in[
 ("void LoadDpiForWindow() noexcept",0,"HMODULE user32{};using GetDpiForSystemSig=UINT(WINAPI*)(void);GetDpiForSystemSig systemDpi=nullptr;HDC dc{};",r#"
 case 0:user32=::GetModuleHandleW(L"user32.dll");break;
 case 1:fnGetDpiForWindow=DLLFunction<GetDpiForWindowSig>(user32,"GetDpiForWindow");break;
 case 2:fnGetSystemMetricsForDpi=DLLFunction<GetSystemMetricsForDpiSig>(user32,"GetSystemMetricsForDpi");break;
 case 3:fnAdjustWindowRectExForDpi=DLLFunction<AdjustWindowRectExForDpiSig>(user32,"AdjustWindowRectExForDpi");break;
 case 4:fnSetThreadDpiAwarenessContext=DLLFunction<SetThreadDpiAwarenessContextSig>(user32,"SetThreadDpiAwarenessContext");break;
 case 5:systemDpi=DLLFunction<GetDpiForSystemSig>(user32,"GetDpiForSystem");break;
 case 6:return reinterpret_cast<intptr_t>(systemDpi);case 7:uSystemDPI=systemDpi();break;
 case 8:dc=::CreateCompatibleDC({});break;case 9:uSystemDPI=::GetDeviceCaps(dc,LOGPIXELSY);break;case 10: ::DeleteDC(dc);break;
 case 11:fnGetWindowDpiAwarenessContext=DLLFunction<GetWindowDpiAwarenessContextSig>(user32,"GetWindowDpiAwarenessContext");break;
 case 12:fnAreDpiAwarenessContextsEqual=DLLFunction<AreDpiAwarenessContextsEqualSig>(user32,"AreDpiAwarenessContextsEqual");break;
 case 13:hDLLShcore=::LoadLibraryExW(L"shcore.dll",{},LOAD_LIBRARY_SEARCH_SYSTEM32);break;
 case 14:return reinterpret_cast<intptr_t>(hDLLShcore);
 case 15:fnGetScaleFactorForMonitor=DLLFunction<GetScaleFactorForMonitorSig>(hDLLShcore,"GetScaleFactorForMonitor");break;
 case 16:fnGetDpiForMonitor=DLLFunction<GetDpiForMonitorSig>(hDLLShcore,"GetDpiForMonitor");break;
 "#,""),
 ("HMONITOR MonitorFromWindowHandleScaling(HWND hWnd) noexcept",1,"DPI_AWARENESS_CONTEXT old{};RECT rectangle;",r#"
 case 0:return reinterpret_cast<intptr_t>(fnSetThreadDpiAwarenessContext);
 case 1:return reinterpret_cast<intptr_t>(::MonitorFromWindow(hWnd,MONITOR_DEFAULTTONEAREST));
 case 2:old=fnSetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);PLATFORM_ASSERT(old!=nullptr);break;
 case 3: ::GetWindowRect(hWnd,&rectangle);break;
 case 4:return reinterpret_cast<intptr_t>(::MonitorFromRect(&rectangle,MONITOR_DEFAULTTONEAREST));
 case 5:fnSetThreadDpiAwarenessContext(old);break;
 "#,"return reinterpret_cast<HMONITOR>(result);"),
 ("float GetDeviceScaleFactorWhenGdiScalingActive(HWND hWnd) noexcept",2,"HWND root{};HMONITOR monitor{};DEVICE_SCALE_FACTOR scale{};",r#"
 case 0:return reinterpret_cast<intptr_t>(fnAreDpiAwarenessContextsEqual);
 case 1:PLATFORM_ASSERT(fnGetWindowDpiAwarenessContext&&fnGetScaleFactorForMonitor);break;
 case 2:return fnAreDpiAwarenessContextsEqual(DPI_AWARENESS_CONTEXT_UNAWARE_GDISCALED,fnGetWindowDpiAwarenessContext(hWnd));
 case 3:root=::GetAncestor(hWnd,GA_ROOT);break;case 4:monitor=MonitorFromWindowHandleScaling(root);break;
 case 5:return fnGetScaleFactorForMonitor(monitor,&scale);case 6:return static_cast<int>(scale);
 "#,"uint32_t bits=static_cast<uint32_t>(result);float factor;std::memcpy(&factor,&bits,sizeof(factor));return factor;"),
 ("UINT DpiForWindow(WindowID wid) noexcept",3,"HMONITOR monitor{};UINT x=0,y=0;",r#"
 case 0:return reinterpret_cast<intptr_t>(fnGetDpiForWindow);case 1:return fnGetDpiForWindow(HwndFromWindowID(wid));
 case 2:return reinterpret_cast<intptr_t>(fnGetDpiForMonitor);
 case 3:monitor=::MonitorFromWindow(HwndFromWindowID(wid),MONITOR_DEFAULTTONEAREST);break;
 case 4:return fnGetDpiForMonitor(monitor,0,&x,&y);case 5:return y;case 6:return uSystemDPI;
 "#,"return static_cast<UINT>(result);"),
 ("int SystemMetricsForDpi(int nIndex, UINT dpi) noexcept",4,"",r#"
 case 0:return reinterpret_cast<intptr_t>(fnGetSystemMetricsForDpi);case 1:return fnGetSystemMetricsForDpi(nIndex,dpi);
 case 2:return ::GetSystemMetrics(nIndex);case 3:return dpi;case 4:return uSystemDPI;case 5:return ::MulDiv(static_cast<int>(argument),dpi,uSystemDPI);
 "#,"return static_cast<int>(result);"),
 ("void AdjustWindowRectForDpi(LPRECT lpRect, DWORD dwStyle, UINT dpi) noexcept",5,"",r#"
 case 0:return reinterpret_cast<intptr_t>(fnAdjustWindowRectExForDpi);case 1:fnAdjustWindowRectExForDpi(lpRect,dwStyle,false,WS_EX_WINDOWEDGE,dpi);break;
 case 2: ::AdjustWindowRectEx(lpRect,dwStyle,false,WS_EX_WINDOWEDGE);break;
 "#,""),
 ("void Platform_Finalise(bool fromDllMain) noexcept",6,"",r#"
 case 0:return fromDllMain;
 case 1:
 #if defined(USE_D2D)
 return 1;
 #else
 return 0;
 #endif
 #if defined(USE_D2D)
 case 2:ReleaseD2D();break;
 #endif
 case 3:ReleaseLibrary(hDLLShcore);break;case 4:ListBoxX_Unregister();break;
 "#,""),
 ]{
  let first=source.find(signature).expect(signature);let open=first+source[first..].find('{').unwrap();let end=open+source[open..].find("\n}\n").unwrap()+2;original.push_str(&source[first..end]);original.push('\n');let body=bridge.replace("$LOCALS",locals).replace("$OPERATIONS",operations).replace("$KIND",&kind.to_string()).replace("$RESULT",result);let changed=format!("{signature}{{{body}}}\n");source.replace_range(first..end,&changed);methods.push_str(&changed);
 }
 fs::write(output.join("notex_reference_windows_platform_dpi.inc"),original).unwrap();fs::write(output.join("notex_windows_platform_dpi_methods.inc"),methods).unwrap();source.insert_str(0,"#include <cstdint>\n#include <cstring>\n#include <exception>\nextern \"C\" intptr_t notex_windows_platform_dpi(void*,bool(*)(void*,unsigned int,intptr_t,intptr_t*)noexcept,unsigned int)noexcept;\n");fs::write(path,source).unwrap();
}
