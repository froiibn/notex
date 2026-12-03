#define NOMINMAX
#include <windows.h>
#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <functional>
#include <mutex>
#include <new>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
#include "../../scintilla/include/ScintillaTypes.h"
#include "../../scintilla/include/ScintillaMessages.h"
namespace NotexWindowsThunksFixtureState{std::function<void(int,ptrdiff_t,ptrdiff_t)> event;void *window=nullptr;std::vector<void *> alive;bool quiet=false;}
LRESULT NotexWindowsThunksDef(HWND,UINT m,WPARAM w,LPARAM l){NotexWindowsThunksFixtureState::event(2,m,w);return l^0x1234;}
BOOL NotexWindowsThunksScreen(HWND,POINT *p){NotexWindowsThunksFixtureState::event(3,p->x,p->y);p->x-=10;p->y-=20;return FALSE;}
HCURSOR NotexWindowsThunksLoad(HINSTANCE,LPCTSTR){NotexWindowsThunksFixtureState::event(4,0,0);return reinterpret_cast<HCURSOR>(77);}
HCURSOR NotexWindowsThunksCursor(HCURSOR cursor){NotexWindowsThunksFixtureState::event(5,reinterpret_cast<ptrdiff_t>(cursor),0);return nullptr;}
#undef DefWindowProc
#define DefWindowProc NotexWindowsThunksDef
#define ScreenToClient NotexWindowsThunksScreen
#undef LoadCursor
#define LoadCursor NotexWindowsThunksLoad
#define SetCursor NotexWindowsThunksCursor
namespace NotexWindowsThunksFixture{
using Scintilla::Status;using Scintilla::Message;using uptr_t=uintptr_t;using sptr_t=intptr_t;
struct Failure{Status status;};
void *PointerFromWindow(HWND){NotexWindowsThunksFixtureState::event(0,0,0);return NotexWindowsThunksFixtureState::window;}
void SetWindowPointer(HWND,void *pointer){NotexWindowsThunksFixtureState::event(1,pointer!=nullptr,0);NotexWindowsThunksFixtureState::window=pointer;}
struct Point{double x,y;};POINT POINTFromLParam(LPARAM l){return {static_cast<short>(LOWORD(l)),static_cast<short>(HIWORD(l))};}Point PointFromPOINT(POINT p){return {double(p.x),double(p.y)};}Point PointFromLParam(LPARAM l){return PointFromPOINT(POINTFromLParam(l));}
#define DECLARE_THUNKS struct ScintillaWin{Status errorStatus=static_cast<Status>(43);explicit ScintillaWin(HWND){NotexWindowsThunksFixtureState::event(7,0,0);NotexWindowsThunksFixtureState::alive.push_back(this);}~ScintillaWin()noexcept(false){auto &alive=NotexWindowsThunksFixtureState::alive;alive.erase(std::find(alive.begin(),alive.end(),this));NotexWindowsThunksFixtureState::event(8,0,0);}static void Prepare(){NotexWindowsThunksFixtureState::event(6,0,0);}sptr_t WndProc(Message m,uptr_t w,sptr_t l){NotexWindowsThunksFixtureState::event(9,static_cast<int>(m),w);return l^0x5678;}void Finalise(){NotexWindowsThunksFixtureState::event(10,0,0);}void CTPaint(HWND){NotexWindowsThunksFixtureState::event(11,0,0);}struct{void MouseClick(Point p){NotexWindowsThunksFixtureState::event(12,static_cast<int>(p.x),static_cast<int>(p.y));}}ct;void CallTipClick(){NotexWindowsThunksFixtureState::event(13,0,0);}static void *PtrFromSPtr(sptr_t p){return reinterpret_cast<void *>(p);}static LRESULT CALLBACK SWndProc(HWND,UINT,WPARAM,LPARAM);static LRESULT CALLBACK CTWndProc(HWND,UINT,WPARAM,LPARAM);LRESULT CTProcessMessage(HWND,UINT,WPARAM,LPARAM);};
// MinGW's native call_once hangs when retried after an exception (a separate
// native-only smoke records this). Synchronization/flag ownership is modeled
// for GNU; MSVC exercises the actual standard-library operation.
#ifdef __GNUC__
namespace OnceModel{using ::std::exception_ptr;using ::std::current_exception;using ::std::rethrow_exception;struct once_flag{bool done=false;};template<class F>void call_once(once_flag &flag,F action){if(!flag.done){action();flag.done=true;}}}
#endif
namespace Original{DECLARE_THUNKS
#ifdef __GNUC__
#define std OnceModel
#endif
#include "notex_reference_windows_thunks.inc"
#undef std
}
namespace Port{DECLARE_THUNKS
#ifdef __GNUC__
#define std OnceModel
#endif
#include "notex_windows_thunks_adapter.inc"
#undef std
}
struct Result{std::vector<std::tuple<int,ptrdiff_t,ptrdiff_t>> events;std::string exception;ptrdiff_t result=0;int pointer=0,status=0,alive=0;bool operator==(const Result &b)const{return events==b.events&&exception==b.exception&&result==b.result&&pointer==b.pointer&&status==b.status&&alive==b.alive;}};
template<class D>Result Run(int kind,UINT message,bool existing,int fault,int exception){using namespace NotexWindowsThunksFixtureState;Result r;event=[](int,ptrdiff_t,ptrdiff_t){};D *initial=(existing||kind==2)?new D(nullptr):nullptr;window=existing?initial:nullptr;CREATESTRUCT created{};created.lpCreateParams=reinterpret_cast<void *>(19);const LPARAM l=message==WM_CREATE?reinterpret_cast<LPARAM>(&created):MAKELPARAM(35,49);
 event=[&](int op,ptrdiff_t a,ptrdiff_t b){r.events.emplace_back(op,a,b);if(op==fault){if(exception==0)throw std::bad_alloc();if(exception==1)throw Failure{static_cast<Status>(79)};throw std::runtime_error("window thunk operation");}};
 try{switch(kind){case 0:r.result=D::SWndProc(nullptr,message,0x123456789,l);break;case 1:r.result=D::CTWndProc(nullptr,message,0x123456789,l);break;case 2:r.result=initial->CTProcessMessage(nullptr,message,0x123456789,l);break;}}catch(const Failure &){r.exception="failure";}catch(const std::bad_alloc &){r.exception="allocation";}catch(const std::exception &e){r.exception=e.what();}
 // The original default procedure sees the caller's CREATESTRUCT address;
 // normalize that pointer-valued result, not any call/effect ordering.
 if(message==WM_CREATE&&(r.result==(l^0x1234)||r.result==(l^0x5678)))r.result=r.result==(l^0x1234)?17:19;
 r.pointer=window==nullptr?0:window==reinterpret_cast<void *>(19)?3:window==initial?1:2;r.alive=static_cast<int>(alive.size());if(initial&&std::find(alive.begin(),alive.end(),initial)!=alive.end())r.status=static_cast<int>(initial->errorStatus);
 event=[](int,ptrdiff_t,ptrdiff_t){};while(!alive.empty())delete static_cast<D *>(alive.back());window=nullptr;return r;
}
extern "C" bool notex_compare_windows_thunks_reference(){size_t cases=0;
 for(int exception=0;exception<3;++exception){if(!(Run<Original::ScintillaWin>(0,WM_CREATE,false,6,exception)==Run<Port::ScintillaWin>(0,WM_CREATE,false,6,exception)))return false;++cases;}
 for(int kind=0;kind<3;++kind)for(UINT message:{UINT(0),UINT(WM_CREATE),UINT(WM_NCDESTROY),UINT(WM_PAINT),UINT(WM_NCLBUTTONDOWN),UINT(WM_NCLBUTTONDBLCLK),UINT(WM_LBUTTONDOWN),UINT(WM_SETCURSOR),UINT(WM_NCHITTEST),UINT(0xffffffff)})for(bool existing:{false,true})for(int fault=-1;fault<14;++fault)for(int exception=0;exception<3;++exception){if(!(Run<Original::ScintillaWin>(kind,message,existing,fault,exception)==Run<Port::ScintillaWin>(kind,message,existing,fault,exception))){std::fprintf(stderr,"window thunk mismatch kind=%d message=%x existing=%d fault=%d exception=%d\n",kind,message,existing,fault,exception);return false;}++cases;}
 std::printf("Windows object/calltip thunk original differential passed: %zu cases\n",cases);return true;}
}


