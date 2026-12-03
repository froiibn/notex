#define NOMINMAX
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <optional>
#include <tuple>
#include <vector>
extern "C" intptr_t notex_windows_platform_resources(void*,bool(*)(void*,unsigned int,intptr_t,intptr_t*)noexcept,unsigned int)noexcept;
namespace NativeWindowsPlatformResourcesReference{
struct Environment{std::vector<intptr_t>trace;unsigned flags=0;int mutation=0;HBITMAP*bitmap=nullptr;HDC*dc=nullptr;void**window=nullptr;void**menu=nullptr;LSTATUS status=0;DWORD type=REG_DWORD,value=0xffffffff;void event(int code){trace.push_back(code);}};
thread_local Environment*current=nullptr;
template<typename T>T Handle(intptr_t value){return reinterpret_cast<T>(value);}
HBITMAP SelectBitmap(HDC dc,HBITMAP bitmap){current->event(100);current->trace.push_back(reinterpret_cast<intptr_t>(dc));current->trace.push_back(reinterpret_cast<intptr_t>(bitmap));if(current->mutation&1)*current->bitmap=Handle<HBITMAP>(53);return (current->flags&4)?nullptr:Handle<HBITMAP>(41);}
using WindowID=void*;HWND HwndFromWindowID(WindowID window){return static_cast<HWND>(window);}
struct PRectangle{double left,top,right,bottom;};PRectangle PRectangleFromRECT(const RECT&rect){return {double(rect.left),double(rect.top),double(rect.right),double(rect.bottom)};}
#include "notex_reference_bitmap_header.inc"
}
static HDC NotexResourcesCreateCompatibleDC(HDC source){using namespace NativeWindowsPlatformResourcesReference;current->event(101);current->trace.push_back(reinterpret_cast<intptr_t>(source));return (current->flags&1)?nullptr:Handle<HDC>(17);}
static HBITMAP NotexResourcesCreateDIBSection(HDC dc,const BITMAPINFO*info,UINT mode,void**pixels,HANDLE section,DWORD offset){using namespace NativeWindowsPlatformResourcesReference;const auto*header=reinterpret_cast<const BITMAPV5HEADER*>(info);current->event(102);current->trace.push_back(reinterpret_cast<intptr_t>(dc));current->trace.push_back(header->bV5Width);current->trace.push_back(header->bV5Height);current->trace.push_back(header->bV5BitCount);current->trace.push_back(header->bV5RedMask);current->trace.push_back(header->bV5GreenMask);current->trace.push_back(header->bV5BlueMask);current->trace.push_back(header->bV5AlphaMask);current->trace.push_back(mode);current->trace.push_back(reinterpret_cast<intptr_t>(section));current->trace.push_back(offset);*pixels=(current->flags&8)?nullptr:Handle<void*>(0x1010);return (current->flags&2)?nullptr:Handle<HBITMAP>(29);}
static BOOL NotexResourcesDeleteObject(HGDIOBJ object){using namespace NativeWindowsPlatformResourcesReference;current->event(103);current->trace.push_back(reinterpret_cast<intptr_t>(object));if((current->mutation&2)&&current->dc)*current->dc=Handle<HDC>(61);return TRUE;}
static BOOL NotexResourcesDeleteDC(HDC dc){using namespace NativeWindowsPlatformResourcesReference;current->event(104);current->trace.push_back(reinterpret_cast<intptr_t>(dc));return TRUE;}
static BOOL NotexResourcesDestroyWindow(HWND window){using namespace NativeWindowsPlatformResourcesReference;current->event(105);current->trace.push_back(reinterpret_cast<intptr_t>(window));if(current->window)*current->window=Handle<void*>(67);return TRUE;}
static BOOL NotexResourcesDestroyMenu(HMENU menu){using namespace NativeWindowsPlatformResourcesReference;current->event(106);current->trace.push_back(reinterpret_cast<intptr_t>(menu));if(current->menu)*current->menu=Handle<void*>(71);return TRUE;}
static BOOL NotexResourcesGetClientRect(HWND window,RECT*rect){using namespace NativeWindowsPlatformResourcesReference;current->event(107);current->trace.push_back(reinterpret_cast<intptr_t>(window));*rect={10,20,30,40};return (current->flags&8)?FALSE:TRUE;}
static BOOL NotexResourcesShowWindow(HWND window,int mode){using namespace NativeWindowsPlatformResourcesReference;current->event(108);current->trace.push_back(reinterpret_cast<intptr_t>(window));current->trace.push_back(mode);return TRUE;}
static LSTATUS NotexResourcesRegQueryValueExW(HKEY key,LPCWSTR name,LPDWORD reserved,LPDWORD type,LPBYTE data,LPDWORD size){using namespace NativeWindowsPlatformResourcesReference;current->event(109);current->trace.push_back(reinterpret_cast<intptr_t>(key));current->trace.push_back(name[0]);current->trace.push_back(reinterpret_cast<intptr_t>(reserved));current->trace.push_back(*size);*type=current->type;if(!(current->flags&16))std::memcpy(data,&current->value,sizeof(DWORD));*size=(current->flags&16)?2:4;return current->status;}
#define CreateCompatibleDC NotexResourcesCreateCompatibleDC
#define CreateDIBSection NotexResourcesCreateDIBSection
#define DeleteObject NotexResourcesDeleteObject
#define DeleteDC NotexResourcesDeleteDC
#define DestroyWindow NotexResourcesDestroyWindow
#define DestroyMenu NotexResourcesDestroyMenu
#define GetClientRect NotexResourcesGetClientRect
#define ShowWindow NotexResourcesShowWindow
#define RegQueryValueExW NotexResourcesRegQueryValueExW
namespace NativeWindowsPlatformResourcesReference{
#define NOTEX_RESOURCE_CLASSES \
struct GDIBitMap{HDC hdc=nullptr;HBITMAP hbm=nullptr,hbmOriginal=nullptr;void Create(HDC,int,int,DWORD**)noexcept;void Release()noexcept;HBITMAP Extract()noexcept;}; \
struct Window{WindowID wid=nullptr;void Destroy()noexcept;PRectangle GetClientPosition()const;void Show(bool);}; \
struct Menu{void*mid=nullptr;void Destroy()noexcept;};
namespace Original{NOTEX_RESOURCE_CLASSES
#include "notex_reference_windows_platform_resources.inc"
}
namespace Port{NOTEX_RESOURCE_CLASSES
#include "notex_windows_platform_resources_methods.inc"
}
#undef NOTEX_RESOURCE_CLASSES
template<typename Bitmap,typename WindowType,typename MenuType>std::vector<intptr_t>Run(int kind,unsigned initial,Bitmap&bitmap,WindowType&window,MenuType&menu){
 bitmap.hdc=(initial&1)?Handle<HDC>(17):nullptr;bitmap.hbm=(initial&2)?Handle<HBITMAP>(29):nullptr;bitmap.hbmOriginal=(initial&4)?Handle<HBITMAP>(41):nullptr;window.wid=(initial&1)?Handle<void*>(73):nullptr;menu.mid=(initial&2)?Handle<void*>(79):nullptr;current->bitmap=&bitmap.hbm;current->dc=&bitmap.hdc;current->window=&window.wid;current->menu=&menu.mid;
 DWORD*pixels=Handle<DWORD*>(83);intptr_t value=0;PRectangle rectangle{};switch(kind){case 1:bitmap.Create(Handle<HDC>(13),8,9,(initial&4)?&pixels:nullptr);break;case 2:bitmap.Release();break;case 3:value=reinterpret_cast<intptr_t>(bitmap.Extract());break;case 4:window.Destroy();break;case 5:menu.Destroy();break;case 6:rectangle=window.GetClientPosition();break;case 7:window.Show(initial&4);break;}
 return {value,reinterpret_cast<intptr_t>(bitmap.hdc),reinterpret_cast<intptr_t>(bitmap.hbm),reinterpret_cast<intptr_t>(bitmap.hbmOriginal),reinterpret_cast<intptr_t>(window.wid),reinterpret_cast<intptr_t>(menu.mid),reinterpret_cast<intptr_t>(pixels),static_cast<intptr_t>(rectangle.left),static_cast<intptr_t>(rectangle.top),static_cast<intptr_t>(rectangle.right),static_cast<intptr_t>(rectangle.bottom)};
}
bool Compare(){size_t checked=0;
 for(unsigned flags=0;flags<32;++flags)for(unsigned initial=0;initial<8;++initial)for(int mutation=0;mutation<4;++mutation)for(int kind=0;kind<8;++kind){Environment first,second;first.flags=second.flags=flags;first.mutation=second.mutation=mutation;Original::GDIBitMap oa;Original::Window ow;Original::Menu om;Port::GDIBitMap pa;Port::Window pw;Port::Menu pm;std::vector<intptr_t>a,b;current=&first;if(kind)a=Run(kind,initial,oa,ow,om);else{DWORD*pixels=Handle<DWORD*>(83);const auto bitmap=Original::BitMapSection(Handle<HDC>(13),8,9,(initial&4)?&pixels:nullptr);a={reinterpret_cast<intptr_t>(bitmap),reinterpret_cast<intptr_t>(pixels)};}current=&second;if(kind)b=Run(kind,initial,pa,pw,pm);else{DWORD*pixels=Handle<DWORD*>(83);const auto bitmap=Port::BitMapSection(Handle<HDC>(13),8,9,(initial&4)?&pixels:nullptr);b={reinterpret_cast<intptr_t>(bitmap),reinterpret_cast<intptr_t>(pixels)};}++checked;if(a!=b||first.trace!=second.trace){std::fprintf(stderr,"Platform resource mismatch kind=%d flags=%u initial=%u mutation=%d trace=%zu/%zu\n",kind,flags,initial,mutation,first.trace.size(),second.trace.size());return false;}}
 for(LSTATUS status:{LSTATUS(0),LSTATUS(1),LSTATUS(234),LSTATUS(-1)})for(DWORD type:{DWORD(0),DWORD(1),DWORD(2),DWORD(4),DWORD(7),DWORD(0xffffffff)})for(DWORD value:{DWORD(0),DWORD(1),DWORD(0x12345678),DWORD(0xffffffff)})for(unsigned flags:{0u,16u}){Environment first,second;first.flags=second.flags=flags;first.status=second.status=status;first.type=second.type=type;first.value=second.value=value;current=&first;const auto a=Original::RegGetDWORD(Handle<HKEY>(89),L"Name");current=&second;const auto b=Port::RegGetDWORD(Handle<HKEY>(89),L"Name");++checked;if(a!=b||first.trace!=second.trace){std::fprintf(stderr,"Registry resource mismatch status=%ld type=%lu\n",static_cast<long>(status),static_cast<unsigned long>(type));return false;}}
 std::printf("PASS Windows platform resources %zu original bitmap/window/menu/registry lifetime and mutation cases\n",checked);return true;
}
}
extern "C" bool notex_compare_windows_platform_resources_reference(){try{return NativeWindowsPlatformResourcesReference::Compare();}catch(...){return false;}}
