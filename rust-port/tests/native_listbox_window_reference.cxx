#define NOMINMAX
#include <windows.h>
#include <windowsx.h>
#include <commctrl.h>
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <stdexcept>
#include <tuple>
#include <vector>
#include "notex_listbox_window_ffi.h"
#undef SendMessage
#undef DefWindowProc
#undef CallWindowProc
#undef SubclassWindow
#undef GetWindowInstance
#undef ListBox_GetTopIndex
#undef ListBox_SetTopIndex
#undef ListBox_SetCurSel
#define SendMessage NotexListSendMessage
#define DefWindowProc NotexListDefWindowProc
#define CallWindowProc NotexListCallWindowProc
#define SubclassWindow NotexListSubclassWindow
#define GetWindowInstance NotexListGetWindowInstance
#define CreateWindowExW NotexListCreateWindowExW
#define SetWindowPos NotexListSetWindowPos
#define GetParent NotexListGetParent
#define ReleaseCapture NotexListReleaseCapture
#define ListBox_GetTopIndex NotexListGetTopIndex
#define ListBox_SetTopIndex NotexListSetTopIndex
#define ListBox_SetCurSel NotexListSetCurSel
LRESULT SendMessage(HWND,UINT,WPARAM,LPARAM);LRESULT DefWindowProc(HWND,UINT,WPARAM,LPARAM);LRESULT CallWindowProc(WNDPROC,HWND,UINT,WPARAM,LPARAM);WNDPROC SubclassWindow(HWND,WNDPROC);HINSTANCE GetWindowInstance(HWND);HWND CreateWindowExW(DWORD,LPCWSTR,LPCWSTR,DWORD,int,int,int,int,HWND,HMENU,HINSTANCE,void*);void SetWindowPos(HWND,HWND,int,int,int,int,UINT);HWND GetParent(HWND);void ReleaseCapture();int ListBox_GetTopIndex(HWND);void ListBox_SetTopIndex(HWND,intptr_t);void ListBox_SetCurSel(HWND,intptr_t);
namespace NotexListboxWindowReference{
struct Model;Model*active=nullptr;
constexpr SIZE sizeList{150,80};
struct Window{HWND handle;};HWND HwndFromWindow(const Window&w){return w.handle;}
void*PtrFromLParam(LPARAM p){return reinterpret_cast<void*>(p);}
struct Graphics{Model*owner;void Release();};struct MouseWheelDelta{Model*owner;bool Accumulate(WPARAM);int Actions();};
struct Model{int seed=0,throwAt=-1,ctrlID=42,selected=-1,top=0;WPARAM resizeHit=0;Window parentWindow{reinterpret_cast<HWND>(1)},*parent=&parentWindow;HWND lb=reinterpret_cast<HWND>(2);WNDPROC prevWndProc=nullptr;Graphics graphics{this};MouseWheelDelta wheelDelta{this};void*object=nullptr;std::vector<std::tuple<int,intptr_t,intptr_t>>events;
void Hit(int op,intptr_t a=0,intptr_t b=0){events.emplace_back(op,a,b);if(static_cast<int>(events.size())==throwAt)throw std::runtime_error("window fault");}
void SetRedraw(bool on){Hit(5,on);if(seed%7==0)resizeHit=0;}
int GetSelection(){Hit(7);return selected;}
void CentreItem(int n){Hit(8,n);}
void Draw(DRAWITEMSTRUCT*){Hit(12);}
POINT MaxTrackSize(){Hit(16);return {400+seed,300};}
POINT MinTrackSize(){Hit(17);return {100,30+seed};}
LRESULT NcHitTest(WPARAM,LPARAM){Hit(18);return 17;}
void StartResize(WPARAM hit){Hit(19,hit);resizeHit=hit;}
void ResizeToCursor(){Hit(21);}
int GetVisibleRows(){Hit(24);return seed%8-1;}
int ItemHeight(){Hit(28);return 10+seed%20;}
void OnSelChange(){Hit(42);if(seed%13==0)prevWndProc=nullptr;}
void OnDoubleClick(){Hit(43);}
};
struct Painter{HWND handle;explicit Painter(HWND h):handle(h){active->Hit(9);}~Painter(){active->events.emplace_back(90,0,0);}};
void Graphics::Release(){owner->Hit(4);}
bool MouseWheelDelta::Accumulate(WPARAM w){owner->Hit(23,static_cast<int16_t>(w>>16));return owner->seed%3!=0;}
int MouseWheelDelta::Actions(){owner->Hit(25);return owner->seed%7-3;}
void SetWindowPointer(HWND,void*object){active->Hit(61,object!=nullptr);active->object=object;}
void*PointerFromWindow(HWND h){active->Hit(62,reinterpret_cast<intptr_t>(h));return active->object;}
struct Original:Model{LRESULT WndProc(HWND,UINT,WPARAM,LPARAM);LRESULT CALLBACK ListProc(HWND,UINT,WPARAM,LPARAM);static LRESULT CALLBACK StaticWndProc(HWND,UINT,WPARAM,LPARAM);static LRESULT CALLBACK ControlWndProc(HWND,UINT,WPARAM,LPARAM);};
struct Owned:Model{LRESULT WndProc(HWND,UINT,WPARAM,LPARAM);LRESULT CALLBACK ListProc(HWND,UINT,WPARAM,LPARAM);static LRESULT CALLBACK StaticWndProc(HWND,UINT,WPARAM,LPARAM);static LRESULT CALLBACK ControlWndProc(HWND,UINT,WPARAM,LPARAM);};
#define ListBoxX Original
#include "notex_reference_listbox_window_main.inc"
#include "notex_reference_listbox_window_child.inc"
#include "notex_reference_listbox_window_static.inc"
#include "notex_reference_listbox_window_control.inc"
#undef ListBoxX
#define ListBoxX Owned
LRESULT ListBoxX::WndProc(HWND hWnd,UINT iMessage,WPARAM wParam,LPARAM lParam){
#include "notex_listbox_window_main_body.inc"
}
LRESULT CALLBACK ListBoxX::ListProc(HWND hWnd,UINT iMessage,WPARAM wParam,LPARAM lParam){
#include "notex_listbox_window_child_body.inc"
}
LRESULT CALLBACK ListBoxX::StaticWndProc(HWND hWnd,UINT iMessage,WPARAM wParam,LPARAM lParam){
#include "notex_listbox_window_static_body.inc"
}
LRESULT CALLBACK ListBoxX::ControlWndProc(HWND hWnd,UINT iMessage,WPARAM wParam,LPARAM lParam){
#include "notex_listbox_window_control_body.inc"
}
#undef ListBoxX
bool Compare(){const std::vector<UINT>messages={WM_CREATE,WM_SIZE,WM_PAINT,WM_COMMAND,WM_MEASUREITEM,WM_DRAWITEM,WM_DESTROY,WM_ERASEBKGND,WM_GETMINMAXINFO,WM_MOUSEACTIVATE,WM_NCHITTEST,WM_NCLBUTTONDOWN,WM_MOUSEMOVE,WM_LBUTTONDOWN,WM_LBUTTONUP,WM_LBUTTONDBLCLK,WM_MBUTTONDOWN,WM_CANCELMODE,WM_MOUSEWHEEL,WM_USER+17,0x7fff};size_t cases=0;for(int seed=0;seed<80;++seed)for(auto message:messages)for(int kind=0;kind<4;++kind)for(int fail=-1;fail<15;++fail){Original a;Owned b;for(Model*e:{static_cast<Model*>(&a),static_cast<Model*>(&b)}){e->seed=seed;e->throwAt=fail;e->resizeHit=seed%2?17:0;e->selected=seed%20-1;e->top=seed%7;e->lb=seed%3?reinterpret_cast<HWND>(2):nullptr;if(seed%4==0)e->prevWndProc=reinterpret_cast<WNDPROC>(uintptr_t{0x1234});}a.object=seed%3?&a:nullptr;b.object=seed%3?&b:nullptr;MEASUREITEMSTRUCT ma{},mb{};MINMAXINFO xa{},xb{};DRAWITEMSTRUCT da{},db{};CREATESTRUCT ca{},cb{};ca.lpCreateParams=&a;cb.lpCreateParams=&b;
auto run=[&](auto&e,auto&measure,auto&minmax,auto&draw,auto&create){active=&e;LPARAM lp=static_cast<LPARAM>(0xfffe0000u+seed*17);if(message==WM_CREATE)lp=reinterpret_cast<LPARAM>(&create);if(message==WM_MEASUREITEM)lp=reinterpret_cast<LPARAM>(&measure);if(message==WM_GETMINMAXINFO)lp=reinterpret_cast<LPARAM>(&minmax);if(message==WM_DRAWITEM)lp=reinterpret_cast<LPARAM>(&draw);const auto hwnd=reinterpret_cast<HWND>(3);const WPARAM wp=static_cast<WPARAM>(static_cast<uint16_t>(seed%2?120:-120))<<16;switch(kind){case 0:return e.WndProc(hwnd,message,wp,lp);case 1:return e.ListProc(hwnd,message,wp,lp);case 2:return e.StaticWndProc(hwnd,message,wp,lp);default:return e.ControlWndProc(hwnd,message,wp,lp);}};
bool fa=false,fb=false;LRESULT ra=-1,rb=-1;try{ra=run(a,ma,xa,da,ca);}catch(...){fa=true;}try{rb=run(b,mb,xb,db,cb);}catch(...){fb=true;}
if(fa!=fb||ra!=rb||a.events!=b.events||a.lb!=b.lb||a.resizeHit!=b.resizeHit||a.selected!=b.selected||a.top!=b.top||bool(a.prevWndProc)!=bool(b.prevWndProc)||ma.itemHeight!=mb.itemHeight||xa.ptMaxTrackSize.x!=xb.ptMaxTrackSize.x||xa.ptMinTrackSize.y!=xb.ptMinTrackSize.y||bool(a.object)!=bool(b.object)){std::fprintf(stderr,"listbox window mismatch seed=%d msg=%u kind=%d fail=%d result=%lld/%lld caught=%d/%d events=%zu/%zu\n",seed,message,kind,fail,static_cast<long long>(ra),static_cast<long long>(rb),fa,fb,a.events.size(),b.events.size());for(auto[op,x,y]:a.events)std::fprintf(stderr," A%d %lld %lld\n",op,static_cast<long long>(x),static_cast<long long>(y));for(auto[op,x,y]:b.events)std::fprintf(stderr," B%d %lld %lld\n",op,static_cast<long long>(x),static_cast<long long>(y));return false;}++cases;}
std::printf("PASS listbox window: %zu main/child/static/control routes, SDK failure/fallback/partial-state cases\n",cases);return true;}
}
LRESULT SendMessage(HWND,UINT m,WPARAM w,LPARAM l){auto&e=*NotexListboxWindowReference::active;if(m==LB_ITEMFROMPOINT){e.Hit(40);return e.seed%3==0?0x10003:5;}e.Hit(10,m,w);static_cast<void>(l);return 0;}
LRESULT DefWindowProc(HWND,UINT m,WPARAM,LPARAM){auto&e=*NotexListboxWindowReference::active;e.Hit(15,m);return 1000+m;}
LRESULT CallWindowProc(WNDPROC,HWND,UINT m,WPARAM,LPARAM){auto&e=*NotexListboxWindowReference::active;e.Hit(45,m);return 2000+m;}
WNDPROC SubclassWindow(HWND,WNDPROC){NotexListboxWindowReference::active->Hit(3);return reinterpret_cast<WNDPROC>(uintptr_t{0x1234});}
HINSTANCE GetWindowInstance(HWND){NotexListboxWindowReference::active->Hit(1);return nullptr;}
HWND CreateWindowExW(DWORD,LPCWSTR,LPCWSTR,DWORD,int,int,int,int,HWND,HMENU,HINSTANCE,void*){NotexListboxWindowReference::active->Hit(2);return reinterpret_cast<HWND>(2);}
void SetWindowPos(HWND,HWND,int,int,int w,int h,UINT){NotexListboxWindowReference::active->Hit(6,w,h);}
HWND GetParent(HWND){NotexListboxWindowReference::active->Hit(64);return reinterpret_cast<HWND>(1);}
void ReleaseCapture(){NotexListboxWindowReference::active->Hit(22);}
int ListBox_GetTopIndex(HWND){auto&e=*NotexListboxWindowReference::active;e.Hit(26);return e.top;}
void ListBox_SetTopIndex(HWND,intptr_t n){auto&e=*NotexListboxWindowReference::active;e.Hit(27,n);e.top=static_cast<int>(n);}
void ListBox_SetCurSel(HWND,intptr_t n){auto&e=*NotexListboxWindowReference::active;e.Hit(41,n);e.selected=static_cast<int>(n);}
extern "C" bool notex_compare_listbox_window_reference(){return NotexListboxWindowReference::Compare();}
