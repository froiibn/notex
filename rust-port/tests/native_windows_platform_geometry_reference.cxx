#define NOMINMAX
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <array>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <tuple>
#include <vector>
#include "notex_windows_platform_geometry_ffi.h"
namespace NativeWindowsPlatformGeometryReference{
using XYPOSITION=double;using WindowID=void*;
struct Point{double x,y;};struct PRectangle{double left=0,top=0,right=0,bottom=0;PRectangle()=default;PRectangle(double l,double t,double r,double b):left(l),top(t),right(r),bottom(b){}void Move(double x,double y){left+=x;right+=x;top+=y;bottom+=y;}bool operator==(const PRectangle&other)const{return std::tie(left,top,right,bottom)==std::tie(other.left,other.top,other.right,other.bottom);}};
RECT RectFromPRectangle(PRectangle rect){return {static_cast<LONG>(rect.left),static_cast<LONG>(rect.top),static_cast<LONG>(rect.right),static_cast<LONG>(rect.bottom)};}
struct Environment{std::vector<int64_t>trace;unsigned flags=0;int mutation=0;LONG x=0,y=0;void**relative=nullptr;RECT monitor{-1920,-80,0,1080},fallback{0,0,800,600};void event(int code){trace.push_back(code);}};
thread_local Environment*current=nullptr;
HWND HwndFromWindowID(WindowID window){return static_cast<HWND>(window);}template<typename T>HWND HwndFromWindow(const T&window){return static_cast<HWND>(window.wid);}
DWORD GetWindowStyle(HWND window){current->event(100);current->trace.push_back(reinterpret_cast<intptr_t>(window));if((current->mutation&1)&&current->relative)*current->relative=reinterpret_cast<void*>(31);return (current->flags&1)?WS_POPUP:WS_CHILD;}
}
static BOOL NotexGeoGetMonitorInfo(HMONITOR monitor,MONITORINFO*info){using namespace NativeWindowsPlatformGeometryReference;current->event(101);current->trace.push_back(reinterpret_cast<intptr_t>(monitor));current->trace.push_back(info->cbSize);info->rcWork=current->monitor;return (current->flags&2)?TRUE:FALSE;}
static BOOL NotexGeoSystemParametersInfoA(UINT action,UINT unused,void*rectangle,UINT flags){using namespace NativeWindowsPlatformGeometryReference;current->event(102);current->trace.push_back(action);current->trace.push_back(unused);current->trace.push_back(flags);*static_cast<RECT*>(rectangle)=current->fallback;return (current->flags&4)?TRUE:FALSE;}
static BOOL NotexGeoClientToScreen(HWND window,POINT*point){using namespace NativeWindowsPlatformGeometryReference;current->event(103);current->trace.push_back(reinterpret_cast<intptr_t>(window));current->trace.push_back(point->x);current->trace.push_back(point->y);point->x+=current->x;point->y+=current->y;return TRUE;}
static HMONITOR NotexGeoMonitorFromRect(const RECT*rectangle,DWORD flags){using namespace NativeWindowsPlatformGeometryReference;current->event(104);current->trace.push_back(rectangle->left);current->trace.push_back(rectangle->top);current->trace.push_back(rectangle->right);current->trace.push_back(rectangle->bottom);current->trace.push_back(flags);return reinterpret_cast<HMONITOR>(43);}
static HMONITOR NotexGeoMonitorFromPoint(POINT point,DWORD flags){using namespace NativeWindowsPlatformGeometryReference;current->event(105);current->trace.push_back(point.x);current->trace.push_back(point.y);current->trace.push_back(flags);return reinterpret_cast<HMONITOR>(47);}
#undef GetMonitorInfo
#define GetMonitorInfo NotexGeoGetMonitorInfo
#define SystemParametersInfoA NotexGeoSystemParametersInfoA
#define ClientToScreen NotexGeoClientToScreen
#define MonitorFromRect NotexGeoMonitorFromRect
#define MonitorFromPoint NotexGeoMonitorFromPoint
namespace NativeWindowsPlatformGeometryReference{
#define NOTEX_PLATFORM_GEOMETRY_WINDOW \
struct Window{WindowID wid=reinterpret_cast<WindowID>(17);PRectangle position{-50.5,20.25,300.5,200.75};PRectangle GetPosition()const{current->event(106);return position;}void SetPosition(PRectangle rect){current->event(107);position=rect;}void SetPositionRelative(PRectangle,const Window*);PRectangle GetMonitorRect(Point);};
namespace Original{NOTEX_PLATFORM_GEOMETRY_WINDOW
#include "notex_reference_windows_platform_geometry.inc"
}
namespace Port{NOTEX_PLATFORM_GEOMETRY_WINDOW
#include "notex_windows_platform_geometry_methods.inc"
}
#undef NOTEX_PLATFORM_GEOMETRY_WINDOW
bool Compare(){size_t checked=0;
 for(unsigned flags=0;flags<8;++flags)for(int mutation=0;mutation<2;++mutation)for(LONG x:{LONG(-2500),LONG(-200),LONG(0),LONG(300),LONG(2000)})for(LONG y:{LONG(-150),LONG(0),LONG(800)})for(int shape=0;shape<8;++shape){
  Environment first,second;first.flags=second.flags=flags;first.mutation=second.mutation=mutation;first.x=second.x=x;first.y=second.y=y;if(shape&4){first.monitor.right=second.monitor.right=first.monitor.left;first.fallback.right=second.fallback.right=first.fallback.left;}
  const PRectangle rectangle{-100.25,-20.5,(shape&1)?2500.75:100.75,(shape&2)?1800.25:80.25};Original::Window original,relativeA;Port::Window port,relativeB;first.relative=&relativeA.wid;second.relative=&relativeB.wid;
  current=&first;const auto a=Original::RectFromMonitor(reinterpret_cast<HMONITOR>(53));original.SetPositionRelative(rectangle,(flags&1)?&relativeA:nullptr);const auto p=original.GetMonitorRect({double(x)+0.25,double(y)-0.75});
  current=&second;const auto b=Port::RectFromMonitor(reinterpret_cast<HMONITOR>(53));port.SetPositionRelative(rectangle,(flags&1)?&relativeB:nullptr);const auto q=port.GetMonitorRect({double(x)+0.25,double(y)-0.75});++checked;
  if(std::memcmp(&a,&b,sizeof(a))!=0||!(original.position==port.position)||!(p==q)||relativeA.wid!=relativeB.wid||first.trace!=second.trace){std::fprintf(stderr,"Platform geometry mismatch flags=%u mutation=%d x=%ld y=%ld shape=%d trace=%zu/%zu\n",flags,mutation,x,y,shape,first.trace.size(),second.trace.size());return false;}
 }
 std::printf("PASS Windows platform geometry %zu original monitor fallback, popup fitting and reentry cases\n",checked);return true;
}
}
extern "C" bool notex_compare_windows_platform_geometry_reference(){try{return NativeWindowsPlatformGeometryReference::Compare();}catch(...){return false;}}
