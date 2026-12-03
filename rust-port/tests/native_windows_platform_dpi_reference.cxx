#define NOMINMAX
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <shellscalingapi.h>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <tuple>
#include <vector>
#if !defined(NOTEX_TEST_DISABLE_D2D)
#define USE_D2D
#endif
#define PLATFORM_ASSERT(value) ((void)0)
extern "C" intptr_t notex_windows_platform_dpi(void*,bool(*)(void*,unsigned int,intptr_t,intptr_t*)noexcept,unsigned int)noexcept;
namespace NativeWindowsPlatformDpiReference {
struct Environment{std::vector<intptr_t>trace;unsigned mask=0;UINT windowDpi=144,monitorDpi=168,systemDpi=120;HRESULT monitorResult=0,scaleResult=0;int percent=125,metric=23;bool gdiScaled=false,emptyDC=false,nudge=false;UINT*systemLocation=nullptr;DPI_AWARENESS_CONTEXT context=reinterpret_cast<DPI_AWARENESS_CONTEXT>(17);void event(int code){trace.push_back(code);}};
thread_local Environment*current=nullptr;
template<typename T>T Handle(intptr_t value){return reinterpret_cast<T>(value);}
UINT WINAPI DpiWindow(HWND window){current->event(100);current->trace.push_back(reinterpret_cast<intptr_t>(window));return current->windowDpi;}
int WINAPI Metrics(int index,UINT dpi){current->event(101);current->trace.push_back(index);current->trace.push_back(dpi);return current->metric+index+static_cast<int>(dpi);}
BOOL WINAPI Adjust(LPRECT rect,DWORD style,BOOL menu,DWORD extended,UINT dpi){current->event(102);current->trace.push_back(style);current->trace.push_back(menu);current->trace.push_back(extended);current->trace.push_back(dpi);rect->left-=dpi/24;rect->right+=dpi/24;return TRUE;}
DPI_AWARENESS_CONTEXT WINAPI SetContext(DPI_AWARENESS_CONTEXT context){current->event(103);current->trace.push_back(reinterpret_cast<intptr_t>(context));const auto previous=current->context;current->context=context;return previous;}
UINT WINAPI DpiSystem(){current->event(104);return current->systemDpi;}
DPI_AWARENESS_CONTEXT WINAPI GetContext(HWND window){current->event(105);current->trace.push_back(reinterpret_cast<intptr_t>(window));return current->gdiScaled?DPI_AWARENESS_CONTEXT_UNAWARE_GDISCALED:DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2;}
BOOL WINAPI EqualContext(DPI_AWARENESS_CONTEXT first,DPI_AWARENESS_CONTEXT second){current->event(106);current->trace.push_back(reinterpret_cast<intptr_t>(first));current->trace.push_back(reinterpret_cast<intptr_t>(second));return first==second;}
HRESULT WINAPI ScaleMonitor(HMONITOR monitor,DEVICE_SCALE_FACTOR*factor){current->event(107);current->trace.push_back(reinterpret_cast<intptr_t>(monitor));*factor=static_cast<DEVICE_SCALE_FACTOR>(current->percent);return current->scaleResult;}
HRESULT WINAPI DpiMonitor(HMONITOR monitor,int kind,UINT*x,UINT*y){current->event(108);current->trace.push_back(reinterpret_cast<intptr_t>(monitor));current->trace.push_back(kind);*x=96;*y=current->monitorDpi;return current->monitorResult;}
template<typename T>T DLLFunction(HMODULE module,const char*name){
 current->event(109);current->trace.push_back(reinterpret_cast<intptr_t>(module));
 struct Entry{const char*name;unsigned bit;void*function;};const Entry entries[]{{"GetDpiForWindow",1,reinterpret_cast<void*>(DpiWindow)},{"GetSystemMetricsForDpi",2,reinterpret_cast<void*>(Metrics)},{"AdjustWindowRectExForDpi",4,reinterpret_cast<void*>(Adjust)},{"SetThreadDpiAwarenessContext",8,reinterpret_cast<void*>(SetContext)},{"GetDpiForSystem",16,reinterpret_cast<void*>(DpiSystem)},{"GetWindowDpiAwarenessContext",32,reinterpret_cast<void*>(GetContext)},{"AreDpiAwarenessContextsEqual",64,reinterpret_cast<void*>(EqualContext)},{"GetScaleFactorForMonitor",256,reinterpret_cast<void*>(ScaleMonitor)},{"GetDpiForMonitor",512,reinterpret_cast<void*>(DpiMonitor)}};
 for(size_t index=0;index<std::size(entries);++index)if(std::strcmp(name,entries[index].name)==0){current->trace.push_back(index);
 return (current->mask&entries[index].bit)?reinterpret_cast<T>(entries[index].function):nullptr;
 }return nullptr;
}
using WindowID=void*;HWND HwndFromWindowID(WindowID window){return static_cast<HWND>(window);}
void ReleaseLibrary(HMODULE&module){if(module){current->event(110);current->trace.push_back(reinterpret_cast<intptr_t>(module));}module=nullptr;}
void ReleaseD2D(){current->event(111);}void ListBoxX_Unregister(){current->event(112);}
}
static HMODULE NotexDpiGetModuleHandleW(const wchar_t*){using namespace NativeWindowsPlatformDpiReference;current->event(113);return Handle<HMODULE>(11);}
static HMODULE NotexDpiLoadLibraryExW(const wchar_t*,HANDLE,DWORD flags){using namespace NativeWindowsPlatformDpiReference;current->event(114);current->trace.push_back(flags);return (current->mask&128)?Handle<HMODULE>(53):nullptr;}
static HDC NotexDpiCreateCompatibleDC(HDC source){using namespace NativeWindowsPlatformDpiReference;current->event(115);current->trace.push_back(reinterpret_cast<intptr_t>(source));return current->emptyDC?nullptr:Handle<HDC>(59);}
static int NotexDpiGetDeviceCaps(HDC dc,int index){using namespace NativeWindowsPlatformDpiReference;current->event(116);current->trace.push_back(reinterpret_cast<intptr_t>(dc));current->trace.push_back(index);return dc?static_cast<int>(current->systemDpi):0;}
static BOOL NotexDpiDeleteDC(HDC dc){using namespace NativeWindowsPlatformDpiReference;current->event(117);current->trace.push_back(reinterpret_cast<intptr_t>(dc));return TRUE;}
static HMONITOR NotexDpiMonitorFromWindow(HWND window,DWORD flags){using namespace NativeWindowsPlatformDpiReference;current->event(118);current->trace.push_back(reinterpret_cast<intptr_t>(window));current->trace.push_back(flags);return Handle<HMONITOR>(73);}
static BOOL NotexDpiGetWindowRect(HWND window,RECT*rectangle){using namespace NativeWindowsPlatformDpiReference;current->event(119);current->trace.push_back(reinterpret_cast<intptr_t>(window));*rectangle={1,2,301,402};return TRUE;}
static HMONITOR NotexDpiMonitorFromRect(const RECT*rectangle,DWORD flags){using namespace NativeWindowsPlatformDpiReference;current->event(120);current->trace.push_back(rectangle->left);current->trace.push_back(rectangle->top);current->trace.push_back(rectangle->right);current->trace.push_back(rectangle->bottom);current->trace.push_back(flags);return Handle<HMONITOR>(89);}
static HWND NotexDpiGetAncestor(HWND window,UINT mode){using namespace NativeWindowsPlatformDpiReference;current->event(121);current->trace.push_back(reinterpret_cast<intptr_t>(window));current->trace.push_back(mode);return Handle<HWND>(31);}
static int NotexDpiGetSystemMetrics(int index){using namespace NativeWindowsPlatformDpiReference;current->event(122);current->trace.push_back(index);if(current->nudge)*current->systemLocation=144;return current->metric;}
static int NotexDpiMulDiv(int value,int numerator,int denominator){using namespace NativeWindowsPlatformDpiReference;current->event(123);current->trace.push_back(value);current->trace.push_back(numerator);current->trace.push_back(denominator);return ::MulDiv(value,numerator,denominator);}
static BOOL NotexDpiAdjustWindowRectEx(LPRECT rectangle,DWORD style,BOOL menu,DWORD extended){using namespace NativeWindowsPlatformDpiReference;current->event(124);current->trace.push_back(style);current->trace.push_back(menu);current->trace.push_back(extended);rectangle->left-=7;rectangle->right+=7;return TRUE;}
#define GetModuleHandleW NotexDpiGetModuleHandleW
#define LoadLibraryExW NotexDpiLoadLibraryExW
#define CreateCompatibleDC NotexDpiCreateCompatibleDC
#define GetDeviceCaps NotexDpiGetDeviceCaps
#define DeleteDC NotexDpiDeleteDC
#define MonitorFromWindow NotexDpiMonitorFromWindow
#define GetWindowRect NotexDpiGetWindowRect
#define MonitorFromRect NotexDpiMonitorFromRect
#define GetAncestor NotexDpiGetAncestor
#define GetSystemMetrics NotexDpiGetSystemMetrics
#define MulDiv NotexDpiMulDiv
#define AdjustWindowRectEx NotexDpiAdjustWindowRectEx
namespace NativeWindowsPlatformDpiReference {
#define NOTEX_DPI_FIELDS \
 UINT uSystemDPI=USER_DEFAULT_SCREEN_DPI; \
 using GetDpiForWindowSig=UINT(WINAPI*)(HWND);GetDpiForWindowSig fnGetDpiForWindow=nullptr; \
 using GetDpiForMonitorSig=HRESULT(WINAPI*)(HMONITOR,int,UINT*,UINT*);GetDpiForMonitorSig fnGetDpiForMonitor=nullptr; \
 using GetSystemMetricsForDpiSig=int(WINAPI*)(int,UINT);GetSystemMetricsForDpiSig fnGetSystemMetricsForDpi=nullptr; \
 using AdjustWindowRectExForDpiSig=BOOL(WINAPI*)(LPRECT,DWORD,BOOL,DWORD,UINT);AdjustWindowRectExForDpiSig fnAdjustWindowRectExForDpi=nullptr; \
 using AreDpiAwarenessContextsEqualSig=BOOL(WINAPI*)(DPI_AWARENESS_CONTEXT,DPI_AWARENESS_CONTEXT);AreDpiAwarenessContextsEqualSig fnAreDpiAwarenessContextsEqual=nullptr; \
 using GetWindowDpiAwarenessContextSig=DPI_AWARENESS_CONTEXT(WINAPI*)(HWND);GetWindowDpiAwarenessContextSig fnGetWindowDpiAwarenessContext=nullptr; \
 using GetScaleFactorForMonitorSig=HRESULT(WINAPI*)(HMONITOR,DEVICE_SCALE_FACTOR*);GetScaleFactorForMonitorSig fnGetScaleFactorForMonitor=nullptr; \
 using SetThreadDpiAwarenessContextSig=DPI_AWARENESS_CONTEXT(WINAPI*)(DPI_AWARENESS_CONTEXT);SetThreadDpiAwarenessContextSig fnSetThreadDpiAwarenessContext=nullptr; \
 HMODULE hDLLShcore=nullptr; \
 void Reset(){uSystemDPI=current->systemDpi;fnGetDpiForWindow=(current->mask&1)?DpiWindow:nullptr;fnGetSystemMetricsForDpi=(current->mask&2)?Metrics:nullptr;fnAdjustWindowRectExForDpi=(current->mask&4)?Adjust:nullptr;fnSetThreadDpiAwarenessContext=(current->mask&8)?SetContext:nullptr;fnGetWindowDpiAwarenessContext=(current->mask&32)?GetContext:nullptr;fnAreDpiAwarenessContextsEqual=(current->mask&64)?EqualContext:nullptr;fnGetScaleFactorForMonitor=(current->mask&256)?ScaleMonitor:nullptr;fnGetDpiForMonitor=(current->mask&512)?DpiMonitor:nullptr;hDLLShcore=(current->mask&128)?Handle<HMODULE>(53):nullptr;current->systemLocation=&uSystemDPI;} \
 std::vector<intptr_t>Snapshot(){return {uSystemDPI,bool(fnGetDpiForWindow),bool(fnGetDpiForMonitor),bool(fnGetSystemMetricsForDpi),bool(fnAdjustWindowRectExForDpi),bool(fnAreDpiAwarenessContextsEqual),bool(fnGetWindowDpiAwarenessContext),bool(fnGetScaleFactorForMonitor),bool(fnSetThreadDpiAwarenessContext),reinterpret_cast<intptr_t>(hDLLShcore)};}
namespace Original{NOTEX_DPI_FIELDS
#include "notex_reference_windows_platform_dpi.inc"
}
namespace Port{NOTEX_DPI_FIELDS
#include "notex_windows_platform_dpi_methods.inc"
}
#undef NOTEX_DPI_FIELDS
bool Compare(){size_t checked=0;
 for(unsigned mask=0;mask<1024;++mask)for(HRESULT status:{HRESULT(-1),HRESULT(0),HRESULT(1)})for(int kind=0;kind<7;++kind)for(bool state:{false,true}){
  if(kind==2&&(mask&64)&&(!(mask&32)||!(mask&256)))continue;
  Environment first,second;first.mask=second.mask=mask;first.monitorResult=second.monitorResult=status;first.scaleResult=second.scaleResult=status;first.gdiScaled=second.gdiScaled=state;first.emptyDC=second.emptyDC=state;first.nudge=second.nudge=state;first.percent=second.percent=(mask%3==0?100:(mask%3==1?125:175));first.systemDpi=second.systemDpi=(mask&1)?96:120;
  RECT a{10,20,300,400},b=a;intptr_t x=0,y=0;std::vector<intptr_t>sa,sb;current=&first;Original::Reset();switch(kind){case 0:Original::LoadDpiForWindow();break;case 1:x=reinterpret_cast<intptr_t>(Original::MonitorFromWindowHandleScaling(Handle<HWND>(17)));break;case 2:{float value=Original::GetDeviceScaleFactorWhenGdiScalingActive(Handle<HWND>(17));uint32_t bits;std::memcpy(&bits,&value,4);x=bits;break;}case 3:x=Original::DpiForWindow(Handle<WindowID>(17));break;case 4:x=Original::SystemMetricsForDpi(23,state?144:96);break;case 5:Original::AdjustWindowRectForDpi(&a,WS_POPUP,144);break;case 6:Original::Platform_Finalise(state);break;}sa=Original::Snapshot();
  current=&second;Port::Reset();switch(kind){case 0:Port::LoadDpiForWindow();break;case 1:y=reinterpret_cast<intptr_t>(Port::MonitorFromWindowHandleScaling(Handle<HWND>(17)));break;case 2:{float value=Port::GetDeviceScaleFactorWhenGdiScalingActive(Handle<HWND>(17));uint32_t bits;std::memcpy(&bits,&value,4);y=bits;break;}case 3:y=Port::DpiForWindow(Handle<WindowID>(17));break;case 4:y=Port::SystemMetricsForDpi(23,state?144:96);break;case 5:Port::AdjustWindowRectForDpi(&b,WS_POPUP,144);break;case 6:Port::Platform_Finalise(state);break;}sb=Port::Snapshot();++checked;
  if(x!=y||sa!=sb||first.trace!=second.trace||first.context!=second.context||std::memcmp(&a,&b,sizeof(a))!=0){std::fprintf(stderr,"Platform DPI mismatch kind=%d mask=%u status=%ld state=%d values=%td/%td trace=%zu/%zu\n",kind,mask,static_cast<long>(status),state,x,y,first.trace.size(),second.trace.size());return false;}
 }
 std::printf("PASS Windows platform DPI %zu original capability/monitor/context/fallback/finalise cases\n",checked);return true;
}
}
extern "C" bool notex_compare_windows_platform_dpi_reference(){try{return NativeWindowsPlatformDpiReference::Compare();}catch(...){return false;}}
