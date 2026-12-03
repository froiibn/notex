#define NOMINMAX
#include <windows.h>
#include <windowsx.h>
#include <algorithm>
#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <exception>
#include <functional>
#include <optional>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
namespace NotexWindowsMessageMouseFixtureState{std::function<ptrdiff_t(int,ptrdiff_t,ptrdiff_t)> call;}
HWND NotexWindowsMessageMouseFocus(HWND){NotexWindowsMessageMouseFixtureState::call(0,0,0);return nullptr;}
LONG NotexWindowsMessageMouseTime(){NotexWindowsMessageMouseFixtureState::call(1,0,0);return 100;}
LRESULT NotexWindowsMessageMouseDef(HWND,UINT m,WPARAM,LPARAM l){NotexWindowsMessageMouseFixtureState::call(2,m,l);return 0x1234;}
BOOL NotexWindowsMessageMouseRect(HWND,RECT *r){NotexWindowsMessageMouseFixtureState::call(3,0,0);*r={0,0,100,100};return TRUE;}
BOOL NotexWindowsMessageMousePt(const RECT *,POINT p){return static_cast<BOOL>(NotexWindowsMessageMouseFixtureState::call(4,p.x,p.y));}
LRESULT NotexWindowsMessageMouseSend(HWND,UINT m,WPARAM w,LPARAM){return NotexWindowsMessageMouseFixtureState::call(5,m,w);}
#define SetFocus NotexWindowsMessageMouseFocus
#define GetMessageTime NotexWindowsMessageMouseTime
#undef DefWindowProc
#define DefWindowProc NotexWindowsMessageMouseDef
#define GetWindowRect NotexWindowsMessageMouseRect
#define PtInRect NotexWindowsMessageMousePt
#undef SendMessage
#define SendMessage NotexWindowsMessageMouseSend
namespace NotexWindowsMessageMouseFixture{
using uptr_t=uintptr_t;using sptr_t=intptr_t;
namespace Sci{using Position=ptrdiff_t;using Line=ptrdiff_t;}
enum class Message{ZoomIn=2333,ZoomOut=2334};enum class Wrap{None,Word};
struct Point{double x,y;bool operator!=(Point p)const{return x!=p.x||y!=p.y;}};POINT POINTFromLParam(LPARAM value){return {static_cast<short>(LOWORD(value)),static_cast<short>(HIWORD(value))};}Point PointFromLParam(LPARAM v){auto p=POINTFromLParam(v);return {double(p.x),double(p.y)};}
struct IMContext{bool valid;explicit IMContext(HWND){valid=NotexWindowsMessageMouseFixtureState::call(6,0,0)!=0;}~IMContext(){NotexWindowsMessageMouseFixtureState::call(8,valid,0);}explicit operator bool()const{return valid;}void Notify(bool b){NotexWindowsMessageMouseFixtureState::call(7,b,0);}};
#include "notex_reference_windows_wheel.inc"
struct List{};HWND HwndFromWindow(List &){NotexWindowsMessageMouseFixtureState::call(19,0,0);return nullptr;}
struct Base{bool cursorIsHidden=true,mouseWheelCaptures=true;Point ptMouseLast{0,0};MouseWheelDelta horizontalWheelDelta,verticalWheelDelta;struct{struct{Wrap state=Wrap::None;}wrap;double aveCharWidth=7.25;}vs;struct{List list;List *lb=&list;bool active=false;bool Active()const{NotexWindowsMessageMouseFixtureState::call(18,0,0);return active;}}ac;UINT charsPerScroll=3,linesPerScroll=3;int xOffset=17;Sci::Line topLine=Sci::Line(1)<<35;HWND MainHWND()const{return nullptr;}static int MouseModifiers(uptr_t w){NotexWindowsMessageMouseFixtureState::call(9,w,0);return static_cast<int>(w&15);}void ButtonDownWithModifiers(Point p,LONG,int mods){NotexWindowsMessageMouseFixtureState::call(10,static_cast<int>(p.x),mods);}void ButtonUpWithModifiers(Point p,LONG,int mods){NotexWindowsMessageMouseFixtureState::call(11,static_cast<int>(p.x),mods);}bool PointInSelection(Point p){return NotexWindowsMessageMouseFixtureState::call(20,static_cast<int>(p.x),0)!=0;}void CancelModes(){NotexWindowsMessageMouseFixtureState::call(12,0,0);}ptrdiff_t PositionFromLocation(Point p){NotexWindowsMessageMouseFixtureState::call(21,static_cast<int>(p.x),static_cast<int>(p.y));return static_cast<int>(p.x)*3;}void SetEmptySelection(ptrdiff_t p){NotexWindowsMessageMouseFixtureState::call(13,p,0);}void RightButtonDownWithModifiers(Point p,LONG,int mods){NotexWindowsMessageMouseFixtureState::call(14,static_cast<int>(p.x),mods);}bool tracked=false;void SetTrackMouseLeaveEvent(bool on){NotexWindowsMessageMouseFixtureState::call(15,on,0);tracked=on;}void ButtonMoveWithModifiers(Point p,LONG,int mods){NotexWindowsMessageMouseFixtureState::call(16,static_cast<int>(p.x),mods);ptMouseLast=p;}void MouseLeave(){NotexWindowsMessageMouseFixtureState::call(17,0,0);}void HorizontalScrollToClamped(int value){NotexWindowsMessageMouseFixtureState::call(23,value,0);xOffset=value;}Sci::Line LinesOnScreen(){return NotexWindowsMessageMouseFixtureState::call(22,0,0);}void KeyCommand(Message m){NotexWindowsMessageMouseFixtureState::call(24,static_cast<int>(m),0);}void ScrollTo(Sci::Line line){NotexWindowsMessageMouseFixtureState::call(25,line,0);topLine=line;}};
#define DECLARE_MOUSE struct ScintillaWin:Base{sptr_t MouseMessage(unsigned int,uptr_t,sptr_t);};
namespace Original{DECLARE_MOUSE
#include "notex_reference_windows_message_mouse.inc"
}
namespace Port{DECLARE_MOUSE
#include "notex_windows_message_mouse_adapter.inc"
}
struct Result{std::vector<std::tuple<int,ptrdiff_t,ptrdiff_t>> events;std::string error;std::vector<ptrdiff_t> fields;sptr_t result=0;bool operator==(const Result &b)const{return events==b.events&&error==b.error&&fields==b.fields&&result==b.result;}};
template<class D>Result Run(UINT message,int delta,int mods,int flags,double average,UINT chars,UINT lines,int fault){D d;Result r;d.mouseWheelCaptures=flags&1;d.ac.active=flags&2;d.vs.wrap.state=flags&4?Wrap::Word:Wrap::None;d.vs.aveCharWidth=average;d.charsPerScroll=chars;d.linesPerScroll=lines;d.horizontalWheelDelta.wheelDelta=flags&16?119:-37;d.verticalWheelDelta.wheelDelta=flags&32?-119:37;d.ptMouseLast=flags&64?Point{10,20}:Point{0,0};const uptr_t w=(uptr_t(static_cast<uint16_t>(delta))<<16)|mods;const sptr_t l=MAKELPARAM(10,20);
 NotexWindowsMessageMouseFixtureState::call=[&](int op,ptrdiff_t a,ptrdiff_t b)->ptrdiff_t{r.events.emplace_back(op,a,b);if(op==fault)throw std::runtime_error("mouse operation");if(op==4||op==6||op==20)return flags&8?1:0;if(op==22)return flags&8?1:24;return 0;};try{r.result=d.MouseMessage(message,w,l);}catch(const std::exception &e){r.error=e.what();}r.fields={d.cursorIsHidden,d.tracked,d.horizontalWheelDelta.wheelDelta,d.verticalWheelDelta.wheelDelta,d.xOffset,d.topLine,static_cast<ptrdiff_t>(d.ptMouseLast.x),static_cast<ptrdiff_t>(d.ptMouseLast.y)};return r;}
extern "C" bool notex_compare_windows_message_mouse_reference(){size_t cases=0;for(UINT message:{UINT(0),UINT(WM_LBUTTONDOWN),UINT(WM_LBUTTONUP),UINT(WM_RBUTTONDOWN),UINT(WM_MBUTTONDOWN),UINT(WM_MOUSEMOVE),UINT(WM_MOUSELEAVE),UINT(WM_MOUSEWHEEL),UINT(WM_MOUSEHWHEEL)})for(int delta:{-240,-120,-1,0,1,120,240})for(int mods:{0,MK_SHIFT,MK_CONTROL,MK_SHIFT|MK_CONTROL})for(int flags=0;flags<128;flags+=7)for(double average:{0.5,7.25,10.0})for(UINT chars:{UINT(0),UINT(3),UINT(0xffffffff)})for(UINT lines:{UINT(0),UINT(3),UINT(0xffffffff)})for(int fault:{-1,10,23,25}){if(!(Run<Original::ScintillaWin>(message,delta,mods,flags,average,chars,lines,fault)==Run<Port::ScintillaWin>(message,delta,mods,flags,average,chars,lines,fault))){std::fprintf(stderr,"mouse message mismatch message=%x delta=%d mods=%d flags=%d avg=%g chars=%u lines=%u fault=%d\n",message,delta,mods,flags,average,chars,lines,fault);return false;}++cases;}std::printf("Windows mouse/scroll/zoom message original differential passed: %zu cases\n",cases);return true;}
}
