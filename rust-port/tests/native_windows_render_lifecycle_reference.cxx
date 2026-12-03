#include <array>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
#define USE_D2D
extern "C" intptr_t notex_windows_render_lifecycle(void*,bool(*)(void*,unsigned int,intptr_t,intptr_t*)noexcept,unsigned int)noexcept;
extern "C" uint64_t notex_windows_scaled_rect(int32_t,int32_t,int32_t,int32_t,int32_t)noexcept;
namespace NativeWindowsRenderLifecycleReference {
using HWND=void*;using HMODULE=void*;using HRESULT=int32_t;using UINT32=uint32_t;
constexpr HRESULT E_FAIL=static_cast<int32_t>(0x80004005u);
bool SUCCEEDED(HRESULT value){return value>=0;}
struct Environment{std::vector<intptr_t>trace;uint32_t blink=500;HRESULT ole=0;int throwAt=-1;void event(int code){trace.push_back(code);if(static_cast<int>(trace.size())==throwAt)throw std::runtime_error("lifecycle boundary");}};
thread_local Environment*current=nullptr;
template<typename T>T Handle(intptr_t value){return reinterpret_cast<T>(value);}
unsigned DpiForWindow(HWND){current->event(100);return 144;}
int RegisterClipboardType(const wchar_t*text){current->event(101);current->trace.push_back(text[0]);current->trace.push_back(std::wstring(text).size());return static_cast<int>(current->trace.size());}
using SetCoalescableTimerSig=void(*)();
template<typename T>T DLLFunction(HMODULE,const char*name){current->event(102);current->trace.push_back(std::string(name).size());return Handle<T>(77);}
enum class IndicatorStyle{Hidden,Dots,CompositionThick,StraightBox};
constexpr int IndicatorUnknown=0,IndicatorInput=1,IndicatorConverted=2,IndicatorTarget=3,colourIME=0x123456;
struct Indicator{IndicatorStyle style{};int colour=0;Indicator()=default;Indicator(IndicatorStyle s,int c):style(s),colour(c){}};
struct ScintillaBase{enum class TickReason{caret,scroll,widen,dwell,platform};void Finalise(){current->event(103);}};
struct Fields:ScintillaBase{
	bool lastKeyDownConsumed=true;uint16_t lastHighSurrogateChar=17;bool capturedMouse=true,trackedMouseLeave=true;int typingWithoutCursor=1;bool cursorIsHidden=true;SetCoalescableTimerSig SetCoalescableTimerFn=Handle<SetCoalescableTimerSig>(9);unsigned linesPerScroll=17,charsPerScroll=19,dpi=96;void*hRgnUpdate=Handle<void*>(3);bool hasOKText=true;int cfColumnSelect=0,cfBorlandIDEBlockType=0,cfLineSelect=0,cfVSLineTag=0;HRESULT hrOle=E_FAIL;HWND wMain=nullptr;struct{void*sci=nullptr;}dob,ds,dt;void*sysCaretBitmap=Handle<void*>(5);int sysCaretWidth=17,sysCaretHeight=19;bool styleIdleInQueue=true;void*hCurrentMonitor=Handle<void*>(7);struct{int period=17;}caret;struct{std::array<Indicator,4>indicators;}vs;
	HWND MainHWND()const{return wMain;}
	void FineTickerCancel(TickReason reason){current->event(104);current->trace.push_back(static_cast<int>(reason));}
	void SetIdle(bool value){current->event(105);current->trace.push_back(value);}
	void DropRenderTarget(){current->event(106);}
	std::vector<intptr_t>Snapshot(const void*self)const{std::vector<intptr_t>result{lastKeyDownConsumed,lastHighSurrogateChar,capturedMouse,trackedMouseLeave,typingWithoutCursor,cursorIsHidden,reinterpret_cast<intptr_t>(SetCoalescableTimerFn),linesPerScroll,charsPerScroll,dpi,reinterpret_cast<intptr_t>(hRgnUpdate),hasOKText,cfColumnSelect,cfBorlandIDEBlockType,cfLineSelect,cfVSLineTag,hrOle,reinterpret_cast<intptr_t>(wMain),dob.sci==self,ds.sci==self,dt.sci==self,reinterpret_cast<intptr_t>(sysCaretBitmap),sysCaretWidth,sysCaretHeight,styleIdleInQueue,reinterpret_cast<intptr_t>(hCurrentMonitor),caret.period};for(const auto &indicator:vs.indicators){result.push_back(static_cast<int>(indicator.style));result.push_back(indicator.colour);}return result;}
};
struct ID2D1RenderTarget{};
struct Pointer{ID2D1RenderTarget*value=nullptr;explicit operator bool()const{return value!=nullptr;}ID2D1RenderTarget*Get()const{return value;}};
struct RECT{int32_t left,top,right,bottom;};struct SIZE{int32_t cx,cy;};struct D2D1_SIZE_U{uint32_t width,height;};
SIZE SizeOfRect(const RECT&rectangle){return {rectangle.right-rectangle.left,rectangle.bottom-rectangle.top};}
namespace D2D1{D2D1_SIZE_U SizeU(uint32_t width,uint32_t height){return {width,height};}}
}
static uint32_t GetCaretBlinkTime(){using namespace NativeWindowsRenderLifecycleReference;current->event(107);return current->blink;}
static int32_t OleInitialize(void*){using namespace NativeWindowsRenderLifecycleReference;current->event(108);return current->ole;}
static void*GetModuleHandleW(const wchar_t*text){using namespace NativeWindowsRenderLifecycleReference;current->event(109);current->trace.push_back(std::wstring(text).size());return Handle<void*>(11);}
static int32_t RevokeDragDrop(void*window){using namespace NativeWindowsRenderLifecycleReference;current->event(110);current->trace.push_back(reinterpret_cast<intptr_t>(window));return 0;}
static void OleUninitialize(){NativeWindowsRenderLifecycleReference::current->event(111);}
static bool DeleteObject(void*bitmap){using namespace NativeWindowsRenderLifecycleReference;current->trace.push_back(112);current->trace.push_back(reinterpret_cast<intptr_t>(bitmap));return true;}
namespace NativeWindowsRenderLifecycleReference {
namespace Original{
struct ScintillaWin:Fields{explicit ScintillaWin(HWND);~ScintillaWin();void Finalise();};
#include "notex_reference_windows_render_lifecycle.inc"
struct Targets{Pointer pHwndRT,pDCRT,pDeviceContext;
#include "notex_reference_windows_render_target.inc"
};
#include "notex_reference_windows_scaled_rect.inc"
}
namespace Port{
struct ScintillaWin:Fields{explicit ScintillaWin(HWND);~ScintillaWin();void Finalise();};
#include "notex_windows_render_lifecycle_methods.inc"
struct Targets{Pointer pHwndRT,pDCRT,pDeviceContext;
#include "notex_windows_render_target.inc"
};
#include "notex_windows_scaled_rect.inc"
}
bool Compare(){size_t checked=0;
	for(uint32_t blink:{0u,1u,500u,0x7fffffffu,0x80000000u,0xffffffffu})for(HRESULT ole:{HRESULT(0),HRESULT(1),E_FAIL,HRESULT(0x80010106u)})for(bool bitmap:{false,true})for(int failure=-1;failure<35;++failure){
		Environment first,second;first.blink=second.blink=blink;first.ole=second.ole=ole;first.throwAt=second.throwAt=failure;std::vector<intptr_t>a,b;bool x=false,y=false;
		current=&first;try{Original::ScintillaWin value(Handle<HWND>(17));value.sysCaretBitmap=bitmap?Handle<void*>(29):nullptr;value.Finalise();a=value.Snapshot(&value);}catch(...){x=true;}
		current=&second;try{Port::ScintillaWin value(Handle<HWND>(17));value.sysCaretBitmap=bitmap?Handle<void*>(29):nullptr;value.Finalise();b=value.Snapshot(&value);}catch(...){y=true;}
		++checked;if(x!=y||a!=b||first.trace!=second.trace){std::fprintf(stderr,"Windows lifecycle mismatch blink=%u ole=%d bitmap=%d failure=%d thrown=%d/%d traces=%zu/%zu\n",blink,ole,bitmap,failure,x,y,first.trace.size(),second.trace.size());return false;}
	}
	for(int hwnd=0;hwnd<4;++hwnd)for(int dc=0;dc<4;++dc)for(int device=0;device<4;++device){Original::Targets original;Port::Targets port;original.pHwndRT.value=port.pHwndRT.value=Handle<ID2D1RenderTarget*>(hwnd*16);original.pDCRT.value=port.pDCRT.value=Handle<ID2D1RenderTarget*>(dc*32);original.pDeviceContext.value=port.pDeviceContext.value=Handle<ID2D1RenderTarget*>(device*64);++checked;if(original.RenderTarget()!=port.RenderTarget())return false;}
	uint32_t random=7391;for(int index=0;index<65536;++index){auto coordinate=[&](){random=random*1664525u+1013904223u;return static_cast<int32_t>(random%100001)-50000;};const RECT rectangle{coordinate(),coordinate(),coordinate(),coordinate()};const int scale=index%17-8;const auto a=Original::GetSizeUFromRect(rectangle,scale),b=Port::GetSizeUFromRect(rectangle,scale);++checked;if(a.width!=b.width||a.height!=b.height){std::fprintf(stderr,"Windows scaled rectangle mismatch %d\n",index);return false;}}
	std::printf("PASS Windows render lifecycle %zu original initialization/finalization/target/geometry scenarios\n",checked);return true;
}
}
extern "C" bool notex_compare_windows_render_lifecycle_reference(){try{return NativeWindowsRenderLifecycleReference::Compare();}catch(const std::exception&error){std::fprintf(stderr,"Windows render lifecycle fixture error: %s\n",error.what());return false;}}
