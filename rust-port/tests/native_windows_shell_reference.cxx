#define NOMINMAX
#include <windows.h>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <functional>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
#include "../../scintilla/include/ScintillaTypes.h"
namespace NotexWindowsShellFixtureState{std::function<ptrdiff_t(int,ptrdiff_t,ptrdiff_t)> call;}
HWND NotexWindowsShellParent(HWND){NotexWindowsShellFixtureState::call(0,0,0);return nullptr;}
LRESULT NotexWindowsShellSend(HWND,UINT m,WPARAM w,LPARAM l){NotexWindowsShellFixtureState::call(1,m,w);return NotexWindowsShellFixtureState::call(2,l,0);}
HWND NotexWindowsShellCreate(LPCTSTR,LPCTSTR,DWORD style,int x,int y,int width,int height,HWND,HMENU,HINSTANCE,LPVOID){NotexWindowsShellFixtureState::call(3,style,x+y);return reinterpret_cast<HWND>(NotexWindowsShellFixtureState::call(4,width,height));}
BOOL NotexWindowsShellUnregister(LPCTSTR name,HINSTANCE){return static_cast<BOOL>(NotexWindowsShellFixtureState::call(5,reinterpret_cast<ptrdiff_t>(name),0));}
BOOL NotexWindowsShellAppend(HMENU,UINT flags,UINT_PTR command,LPCSTR label){NotexWindowsShellFixtureState::call(6,flags,command);return static_cast<BOOL>(NotexWindowsShellFixtureState::call(7,label[0],0));}
BOOL NotexWindowsShellDestroy(HCURSOR cursor){NotexWindowsShellFixtureState::call(8,reinterpret_cast<ptrdiff_t>(cursor),0);return FALSE;}
HCURSOR NotexWindowsShellDefault(HINSTANCE,LPCTSTR){NotexWindowsShellFixtureState::call(9,0,0);return reinterpret_cast<HCURSOR>(91);}
#define GetParent NotexWindowsShellParent
#undef SendMessage
#define SendMessage NotexWindowsShellSend
#undef CreateWindow
#define CreateWindow NotexWindowsShellCreate
#undef UnregisterClass
#define UnregisterClass NotexWindowsShellUnregister
#define AppendMenuA NotexWindowsShellAppend
#define DestroyCursor NotexWindowsShellDestroy
#undef LoadCursor
#define LoadCursor NotexWindowsShellDefault
namespace NotexWindowsShellFixture{
using Scintilla::FocusChange;using Scintilla::KeyMod;using Scintilla::FlagSet;
struct Point{double x,y;};struct PRectangle{};POINT POINTFromPoint(Point p){return {LONG(p.x),LONG(p.y)};}
const TCHAR callClassName[]=TEXT("CallTip");
HINSTANCE GetWindowInstance(HWND){NotexWindowsShellFixtureState::call(10,0,0);return nullptr;}
HCURSOR LoadReverseArrowCursor(UINT dpi){return reinterpret_cast<HCURSOR>(NotexWindowsShellFixtureState::call(11,dpi,0));}
struct Window{HWND id=nullptr;bool Created()const{return id!=nullptr;}Window &operator=(HWND value){NotexWindowsShellFixtureState::call(12,reinterpret_cast<ptrdiff_t>(value),0);id=value;return *this;}void *GetID()const{return id;}};
struct Editor{void NotifyFocus(bool focus){NotexWindowsShellFixtureState::call(13,focus,0);}};struct ScintillaBase:Editor{void NotifyDoubleClick(Point pt,KeyMod mods){NotexWindowsShellFixtureState::call(14,static_cast<int>(pt.x),static_cast<int>(mods));}};
struct Base:ScintillaBase{bool commandEvents=false;struct{Window wCallTip,wDraw;}ct;Window popup;HWND MainHWND()const{return reinterpret_cast<HWND>(17);}int GetCtrlID(){NotexWindowsShellFixtureState::call(15,0,0);return -12345;}};
#define DECLARE_SHELL struct ScintillaWin:Base{inline static HINSTANCE hInstance=nullptr;inline static ATOM scintillaClassAtom=0,callClassAtom=0;void NotifyFocus(bool);void NotifyDoubleClick(Point,KeyMod);void CreateCallTipWindow(PRectangle);void AddToPopUp(const char *,int,bool);static bool Unregister()noexcept;};
namespace Original{DECLARE_SHELL
#include "notex_reference_windows_shell.inc"
}
namespace Port{DECLARE_SHELL
#include "notex_windows_shell_adapter.inc"
}
struct Result{std::vector<std::tuple<int,ptrdiff_t,ptrdiff_t>> events;std::vector<ptrdiff_t> fields,returns;std::string error;bool operator==(const Result &b)const{return events==b.events&&fields==b.fields&&returns==b.returns&&error==b.error;}};
template<class D,class C>Result Run(int mode,int flags,int parameter,int fault){D d;Result r;d.commandEvents=flags&1;d.ct.wCallTip.id=reinterpret_cast<HWND>(size_t(flags&2?47:0));D::scintillaClassAtom=flags&4?31:0;D::callClassAtom=flags&8?37:0;
 NotexWindowsShellFixtureState::call=[&](int op,ptrdiff_t a,ptrdiff_t b)->ptrdiff_t{r.events.emplace_back(op,a,b);if(mode!=4&&mode!=5&&op==fault)throw std::runtime_error("shell operation");if(op==4)return flags&16?71:0;if(op==5)return flags&16?1:0;if(op==11)return flags&16?77:0;if(op==13&&flags&32)d.commandEvents=false;return 0;};
 try{if(mode==5){C cursor;for(int step=0;step<3;++step){if(flags&32)cursor.Invalidate();r.returns.push_back(reinterpret_cast<ptrdiff_t>(cursor.Load(parameter)));}}else for(int repeat=0;repeat<2;++repeat)switch(mode){case 0:d.NotifyFocus(parameter!=0);break;case 1:d.NotifyDoubleClick({-12.9,34.7},static_cast<KeyMod>(parameter));break;case 2:d.CreateCallTipWindow({});break;case 3:d.AddToPopUp(flags&1?"Item":"",parameter,flags&2);break;case 4:r.returns.push_back(D::Unregister());break;}}
 catch(const std::exception &e){r.error=e.what();}r.fields={d.commandEvents,reinterpret_cast<ptrdiff_t>(d.ct.wCallTip.id),reinterpret_cast<ptrdiff_t>(d.ct.wDraw.id),D::scintillaClassAtom,D::callClassAtom};return r;}
extern "C" bool notex_compare_windows_shell_reference(){size_t cases=0;for(int mode=0;mode<6;++mode)for(int flags=0;flags<64;++flags)for(int parameter:{-1,0,1,2,3,144,0x7fffffff})for(int fault=-1;fault<16;++fault){if(!(Run<Original::ScintillaWin,Original::ReverseArrowCursor>(mode,flags,parameter,fault)==Run<Port::ScintillaWin,Port::ReverseArrowCursor>(mode,flags,parameter,fault))){std::fprintf(stderr,"Windows shell mismatch mode=%d flags=%d parameter=%d fault=%d\n",mode,flags,parameter,fault);return false;}++cases;}std::printf("Windows shell/menu/cursor-cache original differential passed: %zu cases\n",cases);return true;}
}
