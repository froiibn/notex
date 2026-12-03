use std::{fs,path::Path};
pub fn postprocess(path:&Path,manifest:&Path,output:&Path){
 let mut source=fs::read_to_string(path).unwrap().replace("\r\n","\n");let file=manifest.join("engine/windows_render_basic_bridge.inc");println!("cargo:rerun-if-changed={}",file.display());let bridge=fs::read_to_string(file).unwrap().replace("notex_windows_render_basic","notex_windows_platform_resources");let mut original=String::new();let mut methods=String::new();
 let first=source.find("constexpr BITMAPV5HEADER BitMapHeader(").unwrap();let end=first+source[first..].find("\n}\n").unwrap()+2;fs::write(output.join("notex_reference_bitmap_header.inc"),&source[first..end]).unwrap();
 for(signature,kind,locals,operations,result)in[
 ("HBITMAP BitMapSection(HDC hdc, int width, int height, DWORD **pixels) noexcept",0,"void*image=nullptr;",r#"
 case 0:{const BITMAPV5HEADER header=BitMapHeader(width,height);return reinterpret_cast<intptr_t>(::CreateDIBSection(hdc,reinterpret_cast<const BITMAPINFO*>(&header),DIB_RGB_COLORS,&image,{},0));}
 case 1:return reinterpret_cast<intptr_t>(pixels);case 2:*pixels=static_cast<DWORD*>(image);break;
 "#,"return reinterpret_cast<HBITMAP>(result);"),
 ("void GDIBitMap::Create(HDC hdcBase, int width, int height, DWORD **pixels) noexcept",1,"",r#"
 case 0:Release();break;case 1:hdc=CreateCompatibleDC(hdcBase);break;case 2:return reinterpret_cast<intptr_t>(hdc);
 case 3:hbm=BitMapSection(hdc,width,height,pixels);break;case 4:return reinterpret_cast<intptr_t>(hbm);case 5:hbmOriginal=SelectBitmap(hdc,hbm);break;
 "#,""),
 ("void GDIBitMap::Release() noexcept",2,"",r#"
 case 0:return reinterpret_cast<intptr_t>(hbmOriginal);case 1:SelectBitmap(hdc,hbmOriginal);break;case 2:hbmOriginal={};break;
 case 3:return reinterpret_cast<intptr_t>(hbm);case 4: ::DeleteObject(hbm);break;case 5:hbm={};break;
 case 6:return reinterpret_cast<intptr_t>(hdc);case 7: ::DeleteDC(hdc);break;case 8:hdc={};break;
 "#,""),
 ("HBITMAP GDIBitMap::Extract() noexcept",3,"",r#"
 case 0:return reinterpret_cast<intptr_t>(hbm);case 1:return reinterpret_cast<intptr_t>(hbmOriginal);case 2:SelectBitmap(hdc,hbmOriginal);break;case 3:hbmOriginal={};break;
 "#,"return reinterpret_cast<HBITMAP>(result);"),
 ("void Window::Destroy() noexcept",4,"",r#"
 case 0:return reinterpret_cast<intptr_t>(wid);case 1: ::DestroyWindow(HwndFromWindowID(wid));break;case 2:wid=nullptr;break;
 "#,""),
 ("void Menu::Destroy() noexcept",5,"",r#"
 case 0:return reinterpret_cast<intptr_t>(mid);case 1: ::DestroyMenu(static_cast<HMENU>(mid));break;case 2:mid={};break;
 "#,""),
 ("PRectangle Window::GetClientPosition() const",6,"RECT rectangle{};",r#"
 case 0:return reinterpret_cast<intptr_t>(wid);case 1: ::GetClientRect(HwndFromWindowID(wid),&rectangle);break;
 "#,"return PRectangleFromRECT(rectangle);"),
 ("void Window::Show(bool show)",7,"",r#"
 case 0:return show;case 1:static_assert(SW_SHOWNOACTIVATE==4&&SW_HIDE==0);::ShowWindow(HwndFromWindowID(wid),static_cast<int>(argument));break;
 "#,""),
 ("std::optional<DWORD> RegGetDWORD(HKEY hKey, LPCWSTR valueName) noexcept",8,"DWORD value=0,type=REG_NONE,size=sizeof(DWORD);",r#"
 case 0:return ::RegQueryValueExW(hKey,valueName,nullptr,&type,reinterpret_cast<LPBYTE>(&value),&size);case 1:return type;
 "#,"if(result!=0)return value;return {};"),
 ]{
  let first=source.find(signature).expect(signature);let open=first+source[first..].find('{').unwrap();let end=open+source[open..].find("\n}\n").unwrap()+2;original.push_str(&source[first..end]);original.push('\n');let body=bridge.replace("$LOCALS",locals).replace("$OPERATIONS",operations).replace("$KIND",&kind.to_string()).replace("$RESULT",result);let changed=format!("{signature}{{{body}}}\n");source.replace_range(first..end,&changed);methods.push_str(&changed);
 }
 fs::write(output.join("notex_reference_windows_platform_resources.inc"),original).unwrap();fs::write(output.join("notex_windows_platform_resources_methods.inc"),methods).unwrap();source.insert_str(0,"#include <cstdint>\n#include <exception>\nextern \"C\" intptr_t notex_windows_platform_resources(void*,bool(*)(void*,unsigned int,intptr_t,intptr_t*)noexcept,unsigned int)noexcept;\n");fs::write(path,source).unwrap();
}
