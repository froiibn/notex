// Fault only SDK boundary operations; both controller bodies are generated from
// separate pristine-source extraction and the production Rust adapter.
#define NOMINMAX
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <d2d1_1.h>
#include <d3d11_1.h>
#include <dwrite_1.h>
#include <wrl.h>
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <memory>
#include <mutex>
#include <optional>
#include <string>
#include <string_view>
#include <vector>
#include "ScintillaTypes.h"
#include "Geometry.h"
#include "Platform.h"
#include "Debugging.h"
using Microsoft::WRL::ComPtr;
#include "SurfaceD2D.h"
namespace D2DGlobalTrace{inline unsigned failures=0;inline std::vector<int>events;}
namespace{
using D2DFunction=HRESULT(WINAPI*)(D2D1_FACTORY_TYPE,REFIID,const D2D1_FACTORY_OPTIONS*,IUnknown**);
using WriteFunction=HRESULT(WINAPI*)(DWRITE_FACTORY_TYPE,REFIID,IUnknown**);
template<class T>T actual(const wchar_t*dll,const char*name){HMODULE module=GetModuleHandleW(dll);T value{};const FARPROC raw=GetProcAddress(module,name);std::memcpy(&value,&raw,sizeof(value));return value;}
HRESULT WINAPI D2DFactory(D2D1_FACTORY_TYPE type,REFIID iid,const D2D1_FACTORY_OPTIONS*options,IUnknown**out){D2DGlobalTrace::events.push_back(50+type);if(D2DGlobalTrace::failures&1024)return E_FAIL;return actual<D2DFunction>(L"d2d1.dll","D2D1CreateFactory")(type,iid,options,out);}
HRESULT WINAPI WriteFactory(DWRITE_FACTORY_TYPE type,REFIID iid,IUnknown**out){const bool second=iid!=__uuidof(IDWriteFactory1);D2DGlobalTrace::events.push_back(second?52:53);if(D2DGlobalTrace::failures&(second?64:128))return E_NOINTERFACE;return actual<WriteFunction>(L"dwrite.dll","DWriteCreateFactory")(type,iid,out);}
HRESULT WINAPI D3DDevice(IDXGIAdapter*adapter,D3D_DRIVER_TYPE type,HMODULE software,UINT flags,const D3D_FEATURE_LEVEL*levels,UINT count,UINT version,ID3D11Device**device,D3D_FEATURE_LEVEL*level,ID3D11DeviceContext**context){D2DGlobalTrace::events.push_back(60+type);D2DGlobalTrace::events.push_back(flags);D2DGlobalTrace::events.push_back(count);for(UINT i=0;i<count;i++)D2DGlobalTrace::events.push_back(levels[i]);if(D2DGlobalTrace::failures&(type==D3D_DRIVER_TYPE_HARDWARE?2048:4096))return E_FAIL;return actual<PFN_D3D11_CREATE_DEVICE>(L"d3d11.dll","D3D11CreateDevice")(adapter,type,software,flags,levels,count,version,device,level,context);}
template<class T>FARPROC erased(T value){FARPROC result{};std::memcpy(&result,&value,sizeof(result));return result;}
}
HMODULE WINAPI NotexD2DHookGetModuleHandleW(LPCWSTR name){D2DGlobalTrace::events.push_back(1);if(D2DGlobalTrace::failures&1)return nullptr;return GetModuleHandleW(name);}
FARPROC WINAPI NotexD2DHookGetProcAddress(HMODULE module,LPCSTR name){
 if(!std::strcmp(name,"SetDefaultDllDirectories")){D2DGlobalTrace::events.push_back(2);return D2DGlobalTrace::failures&2?nullptr:GetProcAddress(module,name);}
 if(!std::strcmp(name,"D2D1CreateFactory")){D2DGlobalTrace::events.push_back(3);return D2DGlobalTrace::failures&8?nullptr:erased(D2DFactory);}
 if(!std::strcmp(name,"DWriteCreateFactory")){D2DGlobalTrace::events.push_back(4);return D2DGlobalTrace::failures&32?nullptr:erased(WriteFactory);}
 if(!std::strcmp(name,"D3D11CreateDevice")){D2DGlobalTrace::events.push_back(5);return D2DGlobalTrace::failures&512?nullptr:erased(D3DDevice);}return GetProcAddress(module,name);
}
HMODULE WINAPI NotexD2DHookLoadLibraryExW(LPCWSTR name,HANDLE file,DWORD flags){const int which=!_wcsicmp(name,L"D2D1.DLL")?0:!_wcsicmp(name,L"DWRITE.DLL")?1:2;D2DGlobalTrace::events.push_back(10+which);D2DGlobalTrace::events.push_back(flags);if(D2DGlobalTrace::failures&(which==0?4:which==1?16:256))return nullptr;return LoadLibraryExW(name,file,flags);}
HMODULE WINAPI NotexD2DHookLoadLibraryExA(LPCSTR name,HANDLE file,DWORD flags){const int which=!_stricmp(name,"D2D1.DLL")?0:!_stricmp(name,"DWRITE.DLL")?1:2;D2DGlobalTrace::events.push_back(10+which);D2DGlobalTrace::events.push_back(flags);if(D2DGlobalTrace::failures&(which==0?4:which==1?16:256))return nullptr;return LoadLibraryExA(name,file,flags);}
#define GetModuleHandleW NotexD2DHookGetModuleHandleW
#define GetProcAddress NotexD2DHookGetProcAddress
#define LoadLibraryExW NotexD2DHookLoadLibraryExW
#define LoadLibraryExA NotexD2DHookLoadLibraryExA
namespace original{
#include "windows_d2d_global_fixture.inc"
#include "notex_reference_windows_d2d_loader_0.inc"
#include "notex_reference_windows_d2d_loader_1.inc"
#include "notex_reference_windows_d2d_loader_2.inc"
#include "notex_reference_windows_d2d_loader_3.inc"
}
namespace port{
#include "windows_d2d_global_fixture.inc"
struct NotexD2DGlobalValue{ptrdiff_t a=0,b=0,c=0,d=0;double x=0,y=0;};
extern "C" ptrdiff_t notex_windows_d2d_global(void*,unsigned,ptrdiff_t,bool(*)(void*,unsigned,NotexD2DGlobalValue*)noexcept)noexcept;
#include "notex_windows_d2d_loader_0_methods.inc"
#include "notex_windows_d2d_loader_1_methods.inc"
#include "notex_windows_d2d_loader_2_methods.inc"
#include "notex_windows_d2d_loader_3_methods.inc"
}
#undef GetModuleHandleW
#undef GetProcAddress
#undef LoadLibraryExW
#undef LoadLibraryExA
extern "C" int notex_compare_windows_d2d_loader_reference(){
 for(unsigned mask=0;mask<2048;mask++){
  D2DGlobalTrace::failures=mask;D2DGlobalTrace::events.clear();original::LoadD2DOnce();const auto expected=D2DGlobalTrace::events;const unsigned state=(original::pIDWriteFactory?1:0)|(original::pD2DFactory?2:0)|(original::fnDCD?4:0)|(static_cast<unsigned>(original::d2dDrawTextOptions)<<8);original::ReleaseD2D();original::d2dDrawTextOptions=D2D1_DRAW_TEXT_OPTIONS_NONE;
  D2DGlobalTrace::events.clear();port::LoadD2DOnce();const unsigned actual=(port::pIDWriteFactory?1:0)|(port::pD2DFactory?2:0)|(port::fnDCD?4:0)|(static_cast<unsigned>(port::d2dDrawTextOptions)<<8);const bool same=state==actual&&expected==D2DGlobalTrace::events;port::ReleaseD2D();port::d2dDrawTextOptions=D2D1_DRAW_TEXT_OPTIONS_NONE;if(!same){std::fprintf(stderr,"D2D DLL failure/order mask%u state%u/%u\n",mask,state,actual);return 1;}
 }
 for(unsigned mask:{0u,256u,512u,2048u,4096u,6144u}){
  D2DGlobalTrace::failures=mask;original::LoadD2DOnce();port::LoadD2DOnce();Scintilla::Internal::D3D11Device da,db;D2DGlobalTrace::events.clear();const HRESULT ha=original::CreateD3D(da);const auto expected=D2DGlobalTrace::events;D2DGlobalTrace::events.clear();const HRESULT hb=port::CreateD3D(db);if(ha!=hb||bool(da)!=bool(db)||expected!=D2DGlobalTrace::events)return 2;da.Reset();db.Reset();original::ReleaseD2D();port::ReleaseD2D();
 }
 D2DGlobalTrace::failures=0;if(original::LoadD2D()!=port::LoadD2D())return 3;D2DGlobalTrace::events.clear();if(original::LoadD2D()!=port::LoadD2D()||!D2DGlobalTrace::events.empty())return 4;original::ReleaseD2D();port::ReleaseD2D();if(original::LoadD2D()!=port::LoadD2D())return 5;
 std::printf("Direct2D loader original/Rust: 2048 DLL/factory failure traces + 6 D3D fallback + once/release cases passed\n");return 0;
}

