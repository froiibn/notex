#define NOMINMAX
#include <windows.h>
#include <windowsx.h>
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <memory>
#include <optional>
#include <stdexcept>
#include <tuple>
#include <vector>
#include "Geometry.h"
#include "notex_listbox_lifecycle_ffi.h"
#if !defined(NOTEX_TEST_NO_D2D)
#define USE_D2D 1
#endif
#undef CreateWindowEx
#undef GetWindowInstance
#undef SetWindowFont
#undef SendMessage
#define CreateWindowEx NotexLifecycleCreateWindowEx
#define GetWindowInstance NotexLifecycleGetWindowInstance
#define SetWindowFont NotexLifecycleSetWindowFont
#define DeleteObject NotexLifecycleDeleteObject
#define MapWindowPoints NotexLifecycleMapWindowPoints
#define GetWindowRect NotexLifecycleGetWindowRect
#define SendMessage NotexLifecycleSendMessage
#define RedrawWindow NotexLifecycleRedrawWindow
#undef LoadCursor
#undef RegisterClassEx
#undef UnregisterClass
#define LoadCursor NotexLifecycleLoadCursor
#define RegisterClassEx NotexLifecycleRegisterClassEx
#define UnregisterClass NotexLifecycleUnregisterClass
HWND CreateWindowEx(DWORD,LPCTSTR,LPCTSTR,DWORD,int,int,int,int,HWND,HMENU,HINSTANCE,void*);HINSTANCE GetWindowInstance(HWND);void SetWindowFont(HWND,HFONT,BOOL);void DeleteObject(HFONT);void MapWindowPoints(HWND,HWND,POINT*,UINT);void GetWindowRect(HWND,RECT*);void SendMessage(HWND,UINT,WPARAM,LPARAM);void RedrawWindow(HWND,const RECT*,HRGN,UINT);HCURSOR LoadCursor(HINSTANCE,LPCTSTR);ATOM RegisterClassEx(const WNDCLASSEX*);void UnregisterClass(LPCTSTR,HINSTANCE);
namespace NotexListboxLifecycleReference{
using Scintilla::Internal::Point;using Scintilla::Internal::PRectangle;using Scintilla::Internal::ColourRGBA;
constexpr SIZE sizeList{150,80};constexpr int CpUtf8=65001;constexpr unsigned int codePageWindowsLatin=1252;const TCHAR*ListBoxX_ClassName=TEXT("ListBoxX");HINSTANCE hinstPlatformRes=nullptr;
enum class Technology{Default=0,Direct=1};
struct Model;Model*active=nullptr;
struct Window{HWND handle{};};HWND HwndFromWindow(const Window&w){return w.handle;}HWND HwndFromWindowID(void*w){return static_cast<HWND>(w);}POINT POINTFromPoint(Point p){return {static_cast<LONG>(p.x),static_cast<LONG>(p.y)};}Point PointFromPOINT(POINT p){return Point::FromInts(p.x,p.y);}
struct Font{virtual ~Font()=default;};struct FontWin:Font{int character=0;HFONT HFont()const;std::unique_ptr<FontWin>Duplicate()const;int GetCharacterSet()const{return character;}};
struct Graphics{Model*owner;void Release();};
struct ListBoxEvent{enum class EventType{selectionChange,doubleClick}event;explicit ListBoxEvent(EventType e):event(e){}};
struct Delegate{Model*owner;void ListNotify(ListBoxEvent*);};
struct Model{int seed=0,throwAt=-1,ctrlID=0,lineHeight=10,codePage=0;bool unicodeMode=false;Technology technology=Technology::Default;HWND lb=reinterpret_cast<HWND>(2);void*wid=nullptr;Window*parent=nullptr;Point location;HFONT fontCopy=nullptr;std::unique_ptr<FontWin>fontWin;unsigned int dpi=96,frameStyle=WS_THICKFRAME;float deviceScaleFactor=1.f;Graphics graphics{this};Delegate localDelegate{this},*delegate=nullptr;std::vector<std::tuple<int,int64_t,int64_t>>events;
void Hit(int op,int64_t a=0,int64_t b=0){events.emplace_back(op,a,b);if(static_cast<int>(events.size())==throwAt)throw std::runtime_error("lifecycle fault");}
};
HFONT FontWin::HFont()const{active->Hit(14);return reinterpret_cast<HFONT>(uintptr_t{9});}
std::unique_ptr<FontWin>FontWin::Duplicate()const{active->Hit(16);auto f=std::make_unique<FontWin>();f->character=character;return f;}
void Graphics::Release(){owner->Hit(20);}
void Delegate::ListNotify(ListBoxEvent*event){owner->Hit(61,static_cast<int>(event->event));owner->delegate=nullptr;}
unsigned int CodePageFromCharSet(int c,unsigned int fallback){active->Hit(18,c,fallback);return 932+c;}
unsigned int DpiForWindow(HWND){active->Hit(44);if(active->seed%7==0)active->technology=Technology::Direct;return 144;}
namespace Internal{float GetDeviceScaleFactorWhenGdiScalingActive(HWND){active->Hit(46);if(active->seed%11==0)active->location=Point(-1.75,100.25);return 1.5f;}}
ColourRGBA ColourFromSys(int index)noexcept{active->events.emplace_back(102,index,0);return ColourRGBA(static_cast<unsigned int>(index*10001));}
struct Original:Model{void SetFont(const Font*);void Create(Window&,int,Point,int,bool,Technology);void OnDoubleClick();void OnSelChange();void SetRedraw(bool)noexcept;POINT GetClientExtent()const noexcept;void Destroy();static LRESULT CALLBACK StaticWndProc(HWND,UINT,WPARAM,LPARAM){return 0;}};
struct Owned:Model{void SetFont(const Font*);void Create(Window&,int,Point,int,bool,Technology);void OnDoubleClick();void OnSelChange();void SetRedraw(bool)noexcept;POINT GetClientExtent()const noexcept;void Destroy();static LRESULT CALLBACK StaticWndProc(HWND,UINT,WPARAM,LPARAM){return 0;}};
#define ListBoxX Original
#define ColourElement OriginalColour
#define ListBoxX_Register OriginalRegister
#define ListBoxX_Unregister OriginalUnregister
#include "notex_reference_listbox_lifecycle_font.inc"
#include "notex_reference_listbox_lifecycle_create.inc"
#include "notex_reference_listbox_lifecycle_double.inc"
#include "notex_reference_listbox_lifecycle_selection.inc"
#include "notex_reference_listbox_lifecycle_redraw.inc"
#include "notex_reference_listbox_lifecycle_extent.inc"
#include "notex_reference_listbox_lifecycle_colour.inc"
#include "notex_reference_listbox_lifecycle_register.inc"
#include "notex_reference_listbox_lifecycle_unregister.inc"
void ListBoxX::Destroy(){
#include "notex_reference_listbox_destructor_body.inc"
}
#undef ListBoxX_Unregister
#undef ListBoxX_Register
#undef ColourElement
#undef ListBoxX
#define ListBoxX Owned
void ListBoxX::SetFont(const Font*font){
#include "notex_listbox_lifecycle_font_body.inc"
}
void ListBoxX::Create(Window&parent_,int ctrlID_,Point location_,int lineHeight_,bool unicodeMode_,Technology technology_){
#include "notex_listbox_lifecycle_create_body.inc"
}
void ListBoxX::OnDoubleClick(){
#include "notex_listbox_lifecycle_double_body.inc"
}
void ListBoxX::OnSelChange(){
#include "notex_listbox_lifecycle_selection_body.inc"
}
void ListBoxX::SetRedraw(bool on)noexcept{
#include "notex_listbox_lifecycle_redraw_body.inc"
}
POINT ListBoxX::GetClientExtent()const noexcept{
#include "notex_listbox_lifecycle_extent_body.inc"
}
void ListBoxX::Destroy(){
#include "notex_listbox_destructor_body.inc"
}
ColourRGBA OwnedColour(std::optional<ColourRGBA> colour,int nIndex){
#include "notex_listbox_lifecycle_colour_body.inc"
}
bool OwnedRegister()noexcept{
#include "notex_listbox_lifecycle_register_body.inc"
}
void OwnedUnregister()noexcept{
#include "notex_listbox_lifecycle_unregister_body.inc"
}
#undef ListBoxX
bool Equal(const Model&a,const Model&b){return a.events==b.events&&a.ctrlID==b.ctrlID&&a.lineHeight==b.lineHeight&&a.unicodeMode==b.unicodeMode&&a.technology==b.technology&&a.codePage==b.codePage&&a.location==b.location&&a.fontCopy==b.fontCopy&&bool(a.fontWin)==bool(b.fontWin)&&a.dpi==b.dpi&&a.frameStyle==b.frameStyle&&a.deviceScaleFactor==b.deviceScaleFactor&&a.wid==b.wid&&bool(a.delegate)==bool(b.delegate);}
bool Compare(){size_t cases=0;for(int seed=0;seed<240;++seed)for(int kind=0;kind<11;++kind)for(int fail=-1;fail<18;++fail){if(fail!=-1&&(kind>=4))continue;Original a;Owned b;Window parent{reinterpret_cast<HWND>(1)};Font ordinary;FontWin font;font.character=seed%5;for(Model*e:{static_cast<Model*>(&a),static_cast<Model*>(&b)}){e->seed=seed;e->throwAt=fail;e->unicodeMode=seed%2;e->technology=seed%3==0?Technology::Direct:Technology::Default;e->location=Point(1.75,-2.25);e->fontCopy=seed%2?reinterpret_cast<HFONT>(uintptr_t{8}):nullptr;if(seed%3)e->delegate=&e->localDelegate;}
bool fa=false,fb=false;uint64_t ra=0,rb=0;auto run=[&](auto&e){active=&e;if(kind==0)e.SetFont(seed%7==0?nullptr:seed%7==1?&ordinary:&font);else if(kind==1)e.Create(parent,seed,Point(-30.75,42.25),seed%35,seed%2,e.technology);else if(kind==2)e.OnDoubleClick();else if(kind==3)e.OnSelChange();else if(kind==4)e.SetRedraw(seed%2);else if(kind==5){const auto p=e.GetClientExtent();return (uint64_t(uint32_t(p.x))<<32)|uint32_t(p.y);}else if(kind==6)e.Destroy();return uint64_t{0};};
auto extra=[&](bool owned){active=owned?static_cast<Model*>(&b):static_cast<Model*>(&a);hinstPlatformRes=seed%2?reinterpret_cast<HINSTANCE>(uintptr_t{3}):nullptr;if(kind==7){std::optional<ColourRGBA>c;if(seed%2)c=ColourRGBA(static_cast<unsigned int>(seed*193821));return uint64_t(static_cast<uint32_t>((owned?OwnedColour(c,seed%30):OriginalColour(c,seed%30)).AsInteger()));}if(kind==8)return uint64_t(owned?OwnedRegister():OriginalRegister());if(kind==9){if(owned)OwnedUnregister();else OriginalUnregister();}return uint64_t{0};};
try{ra=kind>=7?extra(false):run(a);}catch(...){fa=true;}try{rb=kind>=7?extra(true):run(b);}catch(...){fb=true;}if(fa!=fb||ra!=rb||!Equal(a,b)){std::fprintf(stderr,"listbox lifecycle mismatch seed=%d kind=%d fail=%d events=%zu/%zu caught=%d/%d\n",seed,kind,fail,a.events.size(),b.events.size(),fa,fb);for(auto[op,x,y]:a.events)std::fprintf(stderr," A%d %lld %lld\n",op,static_cast<long long>(x),static_cast<long long>(y));for(auto[op,x,y]:b.events)std::fprintf(stderr," B%d %lld %lld\n",op,static_cast<long long>(x),static_cast<long long>(y));return false;}++cases;}
NotexListDefaults defaults{};notex_listbox_defaults(&defaults);if(defaults.lineHeight!=10||defaults.visibleRows!=9||defaults.averageWidth!=8||defaults.maximumWidth!=1||defaults.dpi!=96||defaults.frameStyle!=WS_THICKFRAME||defaults.deviceScale!=1.f)return false;
std::printf("PASS listbox lifecycle: %zu Create/font/Unicode/ANSI/colour/delegate/redraw/registration/reentry/throws cases\n",cases);return true;}
}
HWND CreateWindowEx(DWORD,LPCTSTR,LPCTSTR,DWORD,int,int,int,int,HWND,HMENU,HINSTANCE,void*){auto&e=*NotexListboxLifecycleReference::active;e.Hit(43);if(e.seed%13==0){e.unicodeMode=!e.unicodeMode;e.location=NotexListboxLifecycleReference::Point(17.75,-12.25);}return reinterpret_cast<HWND>(uintptr_t{3});}
HINSTANCE GetWindowInstance(HWND){NotexListboxLifecycleReference::active->Hit(42);return nullptr;}
void SetWindowFont(HWND,HFONT,BOOL){auto&e=*NotexListboxLifecycleReference::active;e.Hit(15);if(e.seed%17==0)e.unicodeMode=!e.unicodeMode;}
void DeleteObject(HFONT){NotexListboxLifecycleReference::active->Hit(12);}
void MapWindowPoints(HWND,HWND,POINT*p,UINT){auto&e=*NotexListboxLifecycleReference::active;e.Hit(48,p->x,p->y);p->x+=11;p->y-=9;}
void GetWindowRect(HWND,RECT*r){auto&e=*NotexListboxLifecycleReference::active;e.Hit(90);*r={-100,30,90,67};}
void SendMessage(HWND,UINT,WPARAM a,LPARAM){auto&e=*NotexListboxLifecycleReference::active;e.Hit(70,a);}
void RedrawWindow(HWND,const RECT*,HRGN,UINT flags){NotexListboxLifecycleReference::active->Hit(71,flags);}
HCURSOR LoadCursor(HINSTANCE,LPCTSTR){NotexListboxLifecycleReference::active->Hit(111);return nullptr;}
ATOM RegisterClassEx(const WNDCLASSEX*d){auto&e=*NotexListboxLifecycleReference::active;e.Hit(112,d->style,d->cbWndExtra);return e.seed%2;}
void UnregisterClass(LPCTSTR,HINSTANCE){NotexListboxLifecycleReference::active->Hit(114);}
namespace NotexListboxGraphicsReference{
std::vector<int>trace;
struct Surface{~Surface(){trace.push_back(80);}};
struct Target{Target&operator=(std::nullptr_t){trace.push_back(81);return *this;}};
struct Bitmap{void Release(){trace.push_back(82);}};
struct Original{std::unique_ptr<Surface>pixmapLine;Target pBMDCTarget;Bitmap bm;void Release()noexcept{
#include "notex_reference_listbox_graphics_body.inc"
}};
struct Owned{std::unique_ptr<Surface>pixmapLine;Target pBMDCTarget;Bitmap bm;void Release()noexcept;};
#define LBGraphics Owned
void Owned::Release()noexcept{
#include "notex_listbox_lifecycle_graphics.inc"
}
#undef LBGraphics
bool Compare(){for(bool populated:{false,true}){Original a;Owned b;if(populated){a.pixmapLine=std::make_unique<Surface>();b.pixmapLine=std::make_unique<Surface>();}trace.clear();a.Release();const auto expected=trace;trace.clear();b.Release();if(trace!=expected)return false;}return true;}
}
extern "C" bool notex_compare_listbox_lifecycle_reference(){return NotexListboxLifecycleReference::Compare()&&NotexListboxGraphicsReference::Compare();}
