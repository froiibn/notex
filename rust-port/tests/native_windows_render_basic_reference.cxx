#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <stdexcept>
#include <tuple>
#include <vector>
#define USE_D2D
extern "C" intptr_t notex_windows_render_basic(void*,bool(*)(void*,unsigned int,intptr_t,intptr_t*)noexcept,unsigned int)noexcept;
namespace NativeWindowsRenderBasicReference {
using HRESULT=int32_t;using HWND=intptr_t;using HDC=intptr_t;
constexpr HRESULT S_OK=0,E_FAIL=static_cast<int32_t>(0x80004005u);
constexpr int DXGI_FORMAT_UNKNOWN=0,TECHNOLOGY=2,LOGPIXELSY=90,LOGPIXELSX=88,BITSPIXEL=12,PLANES=14;
inline bool FAILED(HRESULT value){return value<0;}inline bool SUCCEEDED(HRESULT value){return value>=0;}
enum class Technology{Default,DirectWrite,DirectWriteRetain,DirectWriteDC,DirectWrite1};
enum class PaintState{notPainting,painting,abandoned};
struct Rect{int left=0,top=0,right=320,bottom=200;bool operator==(const Rect&other)const{return std::tie(left,top,right,bottom)==std::tie(other.left,other.top,other.right,other.bottom);}};
using RECT=Rect;struct D2D1_SIZE_U{uint32_t width,height;};
struct Environment{std::vector<intptr_t>trace;HRESULT create=S_OK,resize=S_OK,buffers=S_OK,back=S_OK,bind=S_OK;int mismatch=-1;int mutation=0;int throwAt=-1;void event(int code){trace.push_back(code);if(throwAt==static_cast<int>(trace.size()))throw std::runtime_error("render boundary");}};
thread_local Environment*current=nullptr;
HWND MainHWNDValue=17;
HDC AcquireDC(HWND window){current->event(100);current->trace.push_back(window);return 29;}
int ReleaseDC(HWND window,HDC dc){current->event(101);current->trace.push_back(window);current->trace.push_back(dc);return 1;}
int GetDeviceCaps(HDC dc,int index){current->event(200+index);current->trace.push_back(dc);return index+(dc==43&&current->mismatch==index?1:0);}
RECT GetClientRect(HWND window){current->event(102);current->trace.push_back(window);return {};}
D2D1_SIZE_U GetSizeUFromRect(const RECT &rect,int scale){return {static_cast<uint32_t>((rect.right-rect.left)*scale),static_cast<uint32_t>((rect.bottom-rect.top)*scale)};}
namespace Platform{void DebugPrintf(const char*,long value){current->event(103);current->trace.push_back(value);}}
struct Object{
	HRESULT Resize(D2D1_SIZE_U size){current->event(110);current->trace.push_back(size.width);current->trace.push_back(size.height);return current->resize;}
	HRESULT BindDC(HDC dc,const RECT*){current->event(111);current->trace.push_back(dc);return current->bind;}
	void SetTarget(std::nullptr_t){current->event(112);}
	HRESULT ResizeBuffers(int,int,int,int,int){current->event(113);return current->buffers;}
};
Object object;
struct Pointer{bool present=false;explicit operator bool()const{return present;}Pointer&operator=(std::nullptr_t){current->event(114);present=false;return *this;}Object*operator->()const{return &object;}Object*Get()const{return present?&object:nullptr;}};
struct Targets{Pointer pHwndRT,pDCRT,pDeviceContext;bool valid=true;Object*RenderTarget()const{if(pHwndRT)return pHwndRT.Get();if(pDCRT)return pDCRT.Get();if(pDeviceContext)return pDeviceContext.Get();return nullptr;}void Release(){current->event(115);pHwndRT.present=false;pDCRT.present=false;pDeviceContext.present=false;}};
struct Device{Pointer pDirect2DDevice;void Release(){current->event(116);pDirect2DDevice.present=false;}HRESULT CreateDevice(){current->event(117);pDirect2DDevice.present=true;return current->create;}};
struct Window{Rect GetClientPosition(){current->event(118);return {0,0,640,480};}};
class State {
public:
	Technology technology=Technology::Default;PaintState paintState=PaintState::notPainting;
	Device device;Targets targets;Pointer pDXGISwapChain;Window wMain;Rect rectangleClient,rcPaint;bool paintingAllText=false;
	HWND MainHWND()const{return MainHWNDValue;}
	int GetFirstIntegralMultipleDeviceScaleFactor()const{return 2;}
	void DropRenderTarget(){current->event(119);targets.Release();}
	void CreateRenderTarget(){current->event(120);targets.pDCRT.present=true;if(current->mutation&1)technology=Technology::DirectWriteDC;}
	void DropGraphics(){current->event(121);if(current->mutation&2)targets.pDCRT.present=false;}
	HRESULT SetBackBuffer(HWND window,Object*){current->event(122);current->trace.push_back(window);return current->back;}
	void ChangeSize(){current->event(123);}
	Rect GetClientRectangle()const{current->event(124);return rectangleClient;}
	bool PaintDC(HDC dc){current->event(125);current->trace.push_back(dc);return false;}
	bool same(const State&other)const{return std::tie(technology,paintState,device.pDirect2DDevice.present,targets.valid,targets.pHwndRT.present,targets.pDCRT.present,targets.pDeviceContext.present,pDXGISwapChain.present,paintingAllText)==std::tie(other.technology,other.paintState,other.device.pDirect2DDevice.present,other.targets.valid,other.targets.pHwndRT.present,other.targets.pDCRT.present,other.targets.pDeviceContext.present,other.pDXGISwapChain.present,other.paintingAllText)&&rectangleClient==other.rectangleClient&&rcPaint==other.rcPaint;}
};
}
static intptr_t GetDC(intptr_t window){return NativeWindowsRenderBasicReference::AcquireDC(window);}
static int ReleaseDC(intptr_t window,intptr_t dc){return NativeWindowsRenderBasicReference::ReleaseDC(window,dc);}
static int GetDeviceCaps(intptr_t dc,int index){return NativeWindowsRenderBasicReference::GetDeviceCaps(dc,index);}
static auto GetClientRect(intptr_t window){return NativeWindowsRenderBasicReference::GetClientRect(window);}
static auto GetSizeUFromRect(const NativeWindowsRenderBasicReference::RECT&rect,int scale){return NativeWindowsRenderBasicReference::GetSizeUFromRect(rect,scale);}
namespace NativeWindowsRenderBasicReference {
namespace Original {
bool CompareDevCap(HDC dc,HDC other,int index)noexcept{return NativeWindowsRenderBasicReference::GetDeviceCaps(dc,index)==NativeWindowsRenderBasicReference::GetDeviceCaps(other,index);}
struct ScintillaWin:State{HRESULT Create3D()noexcept;void EnsureRenderTarget(HDC);void SizeWindow();void FullPaint();void FullPaintDC(HDC);bool IsCompatibleDC(HDC)noexcept;};
#include "notex_reference_windows_render_basic.inc"
}
namespace Port {
struct ScintillaWin:State{HRESULT Create3D()noexcept;void EnsureRenderTarget(HDC);void SizeWindow();void FullPaint();void FullPaintDC(HDC);bool IsCompatibleDC(HDC)noexcept;};
#include "notex_windows_render_basic_methods.inc"
}
bool Compare(){
	size_t checked=0;
	for(unsigned flags=0;flags<128;++flags)for(int technology=0;technology<5;++technology)for(int status=0;status<16;++status)for(int mutation=0;mutation<4;++mutation){
		Original::ScintillaWin original;Port::ScintillaWin port;State initial;initial.technology=static_cast<Technology>(technology);initial.paintState=(flags&1)?PaintState::painting:PaintState::notPainting;initial.targets.valid=flags&2;initial.targets.pHwndRT.present=flags&4;initial.targets.pDCRT.present=flags&8;initial.targets.pDeviceContext.present=flags&16;initial.pDXGISwapChain.present=flags&32;initial.device.pDirect2DDevice.present=flags&64;
		Environment settings;settings.create=(status&1)?E_FAIL:S_OK;settings.resize=(status&2)?E_FAIL:S_OK;settings.buffers=(status&4)?E_FAIL:S_OK;settings.back=(status&8)?E_FAIL:S_OK;settings.bind=(status&2)?E_FAIL:S_OK;settings.mutation=mutation;settings.mismatch=(status%6==0)?-1:std::vector<int>{2,90,88,12,14}[(status%6)-1];
		for(int kind=0;kind<6;++kind){static_cast<State&>(original)=initial;static_cast<State&>(port)=initial;Environment first=settings,second=settings;current=&first;intptr_t a=0,b=0;switch(kind){case 0:a=original.Create3D();break;case 1:original.EnsureRenderTarget(31);break;case 2:original.SizeWindow();break;case 3:original.FullPaint();break;case 4:original.FullPaintDC(31);break;case 5:a=original.IsCompatibleDC(43);break;}current=&second;switch(kind){case 0:b=port.Create3D();break;case 1:port.EnsureRenderTarget(31);break;case 2:port.SizeWindow();break;case 3:port.FullPaint();break;case 4:port.FullPaintDC(31);break;case 5:b=port.IsCompatibleDC(43);break;}++checked;if(a!=b||!original.same(port)||first.trace!=second.trace){std::fprintf(stderr,"Render basic mismatch kind=%d flags=%u tech=%d status=%d mutation=%d trace=%zu/%zu\n",kind,flags,technology,status,mutation,first.trace.size(),second.trace.size());return false;}}
	}
	std::printf("PASS Windows render basic %zu original recovery/resize/full-paint/DC scenarios\n",checked);return true;
}
}
extern "C" bool notex_compare_windows_render_basic_reference(){try{return NativeWindowsRenderBasicReference::Compare();}catch(const std::exception&error){std::fprintf(stderr,"Render basic fixture error: %s\n",error.what());return false;}}
