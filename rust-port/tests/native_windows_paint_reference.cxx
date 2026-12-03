#include <cstdint>
#include <cassert>
#include <cstdio>
#include <exception>
#include <memory>
#include <optional>
#include <stdexcept>
#include <tuple>
#include <vector>
#if !defined(NOTEX_TEST_DISABLE_D2D)
#define USE_D2D
#endif
extern "C" intptr_t notex_windows_paint(void*,bool(*)(void*,unsigned int,intptr_t,intptr_t*)noexcept,unsigned int)noexcept;
namespace NativeWindowsPaintReference {
using HRESULT=int32_t;using HDC=intptr_t;using HWND=intptr_t;using HRGN=void*;using sptr_t=intptr_t;
constexpr HRESULT D2DERR_RECREATE_TARGET=static_cast<int32_t>(0x8899000cu);
constexpr int FALSE=0;
inline bool FAILED(HRESULT value){return value<0;}
inline bool SUCCEEDED(HRESULT value){return value>=0;}
enum class Technology{Default,DirectWrite,DirectWriteRetain,DirectWriteDC,DirectWrite1};
enum class PaintState{notPainting,painting,abandoned};
struct Rect{int left=0,top=0,right=320,bottom=200;bool operator==(const Rect&other)const{return std::tie(left,top,right,bottom)==std::tie(other.left,other.top,other.right,other.bottom);}};
using PRectangle=Rect;
struct Environment{std::vector<intptr_t>trace;unsigned flags=0;int mutation=0,throwAt=-1;HRESULT end=0,present=0;bool popup=false;Technology*technology=nullptr;void event(int code){trace.push_back(code);if(throwAt==static_cast<int>(trace.size()))throw std::runtime_error("paint boundary");}};
thread_local Environment*current=nullptr;
namespace Platform{bool ShowAssertionPopUps(bool value){current->event(100);current->trace.push_back(value);const bool previous=current->popup;current->popup=value;return previous;}}
struct ID2D1RenderTarget;
struct Surface{virtual ~Surface(){current->trace.push_back(123);}static std::unique_ptr<Surface>Allocate(Technology technology){current->event(124);current->trace.push_back(static_cast<int>(technology));return std::make_unique<Surface>();}void Release(){current->event(101);}void Init(HDC dc,HWND window){current->event(125);current->trace.push_back(dc);current->trace.push_back(window);}void Init(ID2D1RenderTarget*,HWND window){current->event(126);current->trace.push_back(window);}void SetMode(int mode){current->event(127);current->trace.push_back(mode);}};
struct ISetRenderingParams{virtual void SetRenderingParams(std::shared_ptr<int>)=0;virtual ~ISetRenderingParams()=default;};
struct RenderingSurface:Surface,ISetRenderingParams{void SetRenderingParams(std::shared_ptr<int>)override{current->event(128);}};
struct ID2D1RenderTarget{void BeginDraw(){current->event(102);}HRESULT EndDraw(){current->event(103);return current->end;}};
ID2D1RenderTarget sharedTarget;
using FLOAT=float;using D2D1_PRESENT_OPTIONS=int;
constexpr int D2D1_RENDER_TARGET_TYPE_DEFAULT=0,DXGI_FORMAT_UNKNOWN=0,D2D1_ALPHA_MODE_UNKNOWN=0,D2D1_PRESENT_OPTIONS_RETAIN_CONTENTS=1,D2D1_PRESENT_OPTIONS_NONE=0;
constexpr float dpiDefault=96.0f;
struct Pixel{int format,alphaMode;};struct Size{uint32_t width,height;};
struct D2D1_RENDER_TARGET_PROPERTIES{int type=0;Pixel pixelFormat{};float dpiX=0,dpiY=0;};
struct D2D1_HWND_RENDER_TARGET_PROPERTIES{HWND window;Size pixelSize;int presentOptions;};
namespace D2D1{D2D1_RENDER_TARGET_PROPERTIES RenderTargetProperties(int type,Pixel pixel,float x,float y){return {type,pixel,x,y};}D2D1_HWND_RENDER_TARGET_PROPERTIES HwndRenderTargetProperties(HWND window,Size size,int options){return {window,size,options};}}
struct HwndRenderTarget{ID2D1RenderTarget*pointer=nullptr;~HwndRenderTarget(){if(pointer)current->trace.push_back(129);}explicit operator bool()const{return pointer!=nullptr;}ID2D1RenderTarget*Get()const{return pointer;}ID2D1RenderTarget*operator->()const{return pointer;}};
HRESULT CreateHwndRenderTarget(const D2D1_RENDER_TARGET_PROPERTIES*properties,const D2D1_HWND_RENDER_TARGET_PROPERTIES*window,HwndRenderTarget&target){current->event(130);current->trace.push_back(static_cast<int>(properties->dpiX));current->trace.push_back(static_cast<int>(properties->dpiY));current->trace.push_back(window->pixelSize.width);current->trace.push_back(window->pixelSize.height);current->trace.push_back(window->presentOptions);target.pointer=(current->flags&16)?&sharedTarget:nullptr;return current->present;}
using RECT=PRectangle;
RECT GetClientRect(HWND window){current->event(131);current->trace.push_back(window);if(current->mutation&1)*current->technology=Technology::DirectWriteRetain;return {};}
struct CallTip{void PaintCT(Surface*){current->event(132);}};
struct DXGI_PRESENT_PARAMETERS{};
struct Swap{HRESULT Present1(int interval,int flags,const DXGI_PRESENT_PARAMETERS*){current->event(104);current->trace.push_back(interval);current->trace.push_back(flags);return current->present;}};
Swap sharedSwap;
struct SwapPointer{bool present=false;explicit operator bool()const{return present;}Swap*operator->()const{return &sharedSwap;}};
struct Targets{bool present=false;ID2D1RenderTarget*RenderTarget(){current->event(105);return present?&sharedTarget:nullptr;}};
struct AutoSurface{
	Surface surface;bool valid=true;
	template<typename T>AutoSurface(HDC dc,T*){current->event(106);current->trace.push_back(dc);valid=current->flags&1;}
	template<typename T>AutoSurface(ID2D1RenderTarget*,T*){current->event(107);valid=current->flags&1;}
	~AutoSurface(){current->trace.push_back(108);}AutoSurface(const AutoSurface&)=delete;AutoSurface(AutoSurface&&)=delete;
	explicit operator bool()const{return valid;}operator Surface*(){return &surface;}Surface*operator->(){return &surface;}
};
struct Painter{struct{PRectangle rcPaint{1,2,300,180};HDC hdc=31;}ps;explicit Painter(HWND window){current->event(109);current->trace.push_back(window);}~Painter(){current->trace.push_back(110);}Painter(const Painter&)=delete;Painter(Painter&&)=delete;};
PRectangle PRectangleFromRECT(PRectangle rectangle){return rectangle;}
bool BoundsContains(PRectangle,HRGN,PRectangle){current->event(111);return current->flags&2;}
struct State{
	Technology technology=Technology::Default;PaintState paintState=PaintState::notPainting;Targets targets;SwapPointer pDXGISwapChain;PRectangle rcPaint;bool paintingAllText=false;HRGN hRgnUpdate=nullptr;CallTip ct;std::shared_ptr<int>renderingParams;
	HWND MainHWND()const{return 17;}
	void Paint(Surface*,PRectangle){current->event(112);if(current->mutation&1)paintState=PaintState::abandoned;if(current->mutation&2)technology=Technology::DirectWrite1;if(current->mutation&4)pDXGISwapChain.present=false;}
	void RefreshStyleData(){current->event(113);if(current->mutation&8)technology=Technology::DirectWriteDC;}
	void EnsureRenderTarget(HDC dc){current->event(114);current->trace.push_back(dc);if(current->flags&4)targets.present=true;}
	void DropRenderTarget(){current->event(115);targets.present=false;}
	void SetRenderingParams(Surface*){current->event(116);}
	int CurrentSurfaceMode(){current->event(133);return 7;}
	int GetFirstIntegralMultipleDeviceScaleFactor(){current->event(134);if(current->mutation&2)technology=Technology::DirectWrite1;return 2;}
	PRectangle GetClientRectangle()const{current->event(117);return {};}
	void FullPaint(){current->event(118);paintState=PaintState::notPainting;}
	bool same(const State&other)const{return std::tie(technology,paintState,targets.present,pDXGISwapChain.present,paintingAllText,hRgnUpdate)==std::tie(other.technology,other.paintState,other.targets.present,other.pDXGISwapChain.present,other.paintingAllText,other.hRgnUpdate)&&rcPaint==other.rcPaint;}
};
}
static void*CreateRectRgn(int,int,int,int){auto&environment=*NativeWindowsPaintReference::current;environment.event(119);return (environment.flags&8)?reinterpret_cast<void*>(23):nullptr;}
static int GetUpdateRgn(intptr_t window,void*region,int erase){auto&environment=*NativeWindowsPaintReference::current;environment.event(120);environment.trace.push_back(window);environment.trace.push_back(region?1:0);environment.trace.push_back(erase);return 0;}
static bool DeleteRgn(void*){NativeWindowsPaintReference::current->event(121);return true;}
static bool ValidateRect(intptr_t,const void*){NativeWindowsPaintReference::current->event(122);return true;}
static NativeWindowsPaintReference::Size GetSizeUFromRect(const NativeWindowsPaintReference::RECT&rect,int scale){return {static_cast<uint32_t>((rect.right-rect.left)*scale),static_cast<uint32_t>((rect.bottom-rect.top)*scale)};}
namespace NativeWindowsPaintReference {
namespace Original{
struct ScintillaWin:State{bool PaintDC(HDC);sptr_t WndPaint();void CTPaint(HWND);void SetRenderingParams(Surface*)const;};
#include "notex_reference_windows_paint.inc"
}
namespace Port{
struct ScintillaWin:State{bool PaintDC(HDC);sptr_t WndPaint();void CTPaint(HWND);void SetRenderingParams(Surface*)const;};
#include "notex_windows_paint_methods.inc"
}
bool Compare(){size_t checked=0;
	for(unsigned flags=0;flags<64;++flags)for(int technology=0;technology<5;++technology)for(int status=0;status<6;++status)for(int mutation=0;mutation<16;++mutation)for(int kind=0;kind<3;++kind){
		State initial;initial.technology=static_cast<Technology>(technology);initial.targets.present=flags&16;initial.pDXGISwapChain.present=flags&32;
		Environment settings;settings.flags=flags;settings.mutation=mutation;settings.popup=flags&1;settings.end=(status%3==0)?D2DERR_RECREATE_TARGET:((status%3==1)?-1:0);settings.present=(status&1)?-1:0;
		Environment first=settings,second=settings;Original::ScintillaWin original;Port::ScintillaWin port;static_cast<State&>(original)=initial;static_cast<State&>(port)=initial;first.technology=&original.technology;second.technology=&port.technology;current=&first;const auto a=kind==0?intptr_t(original.PaintDC(31)):(kind==1?original.WndPaint():(original.CTPaint(17),intptr_t(0)));current=&second;const auto b=kind==0?intptr_t(port.PaintDC(31)):(kind==1?port.WndPaint():(port.CTPaint(17),intptr_t(0)));++checked;
		if(a!=b||!original.same(port)||first.trace!=second.trace||first.popup!=second.popup){std::fprintf(stderr,"Windows paint mismatch kind=%d flags=%u technology=%d status=%d mutation=%d result=%td/%td trace=%zu/%zu\n",kind,flags,technology,status,mutation,static_cast<intptr_t>(a),static_cast<intptr_t>(b),first.trace.size(),second.trace.size());return false;}
	}
	// Native callbacks may throw; cleanup must occur at the original lexical
	// boundary, and neither implementation may continue after that failure.
	for(int kind=0;kind<3;++kind)for(int technology=0;technology<5;++technology)for(int point=1;point<27;++point){State initial;initial.technology=static_cast<Technology>(technology);initial.targets.present=true;initial.pDXGISwapChain.present=true;Environment first,second;first.flags=second.flags=63;first.throwAt=second.throwAt=point;Original::ScintillaWin original;Port::ScintillaWin port;static_cast<State&>(original)=initial;static_cast<State&>(port)=initial;first.technology=&original.technology;second.technology=&port.technology;bool a=false,b=false;current=&first;try{if(kind==0)original.PaintDC(31);else if(kind==1)original.WndPaint();else original.CTPaint(17);}catch(...){a=true;}current=&second;try{if(kind==0)port.PaintDC(31);else if(kind==1)port.WndPaint();else port.CTPaint(17);}catch(...){b=true;}++checked;if(a!=b||!original.same(port)||first.trace!=second.trace||first.popup!=second.popup){std::fprintf(stderr,"Windows paint failure mismatch kind=%d technology=%d point=%d thrown=%d/%d trace=%zu/%zu\n",kind,technology,point,a,b,first.trace.size(),second.trace.size());return false;}}
	for(int type=0;type<3;++type){Environment first,second;Original::ScintillaWin original;Port::ScintillaWin port;current=&first;{Surface basic;RenderingSurface rendered;original.SetRenderingParams(type==0?nullptr:(type==1?&basic:&rendered));}current=&second;{Surface basic;RenderingSurface rendered;port.SetRenderingParams(type==0?nullptr:(type==1?&basic:&rendered));}++checked;if(first.trace!=second.trace){std::fprintf(stderr,"Rendering parameter interface mismatch type=%d\n",type);return false;}}
	std::printf("PASS Windows paint %zu original target-loss, repaint, mutation and cleanup scenarios\n",checked);return true;
}
}
extern "C" bool notex_compare_windows_paint_reference(){try{return NativeWindowsPaintReference::Compare();}catch(const std::exception&error){std::fprintf(stderr,"Windows paint fixture error: %s\n",error.what());return false;}}
