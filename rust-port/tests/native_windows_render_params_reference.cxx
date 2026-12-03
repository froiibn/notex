#include <array>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <memory>
#include <new>
#include <tuple>
#include <utility>
#include <vector>
extern "C" intptr_t notex_windows_render_params(void*,bool(*)(void*,unsigned int,intptr_t,intptr_t*)noexcept,unsigned int)noexcept;
namespace NativeWindowsRenderParamsReference {
using HWND=void*;using HMONITOR=void*;using HRESULT=int32_t;using UINT=uint32_t;using FLOAT=float;
constexpr int GA_ROOT=2,SPI_GETFONTSMOOTHINGCONTRAST=0x200c;constexpr HRESULT E_FAIL=static_cast<int32_t>(0x80004005u);
bool FAILED(HRESULT value){return value<0;}bool SUCCEEDED(HRESULT value){return value>=0;}
uint32_t Bits(float value){uint32_t bits;std::memcpy(&bits,&value,4);return bits;}float FromBits(uint32_t bits){float value;std::memcpy(&value,&bits,4);return value;}
struct Environment{std::vector<intptr_t>trace;unsigned flags=0;UINT contrast=1400;uint32_t scale=0x3fc00000;int mutation=0;bool active=false;HMONITOR*monitorLocation=nullptr;float*factorLocation=nullptr;void event(int code){trace.push_back(code);}};
thread_local Environment*current=nullptr;
struct IDWriteRenderingParams{};
struct IDWriteRenderingParams1{float GetEnhancedContrast(){current->event(100);return 1.2f;}float GetGrayscaleEnhancedContrast(){current->event(101);return 1.3f;}float GetClearTypeLevel(){current->event(102);return 0.5f;}int GetPixelGeometry(){current->event(103);return 2;}int GetRenderingMode(){current->event(104);return 3;}};
template<typename T>T*Instance(){static T value;return &value;}
template<typename T>struct ComPtr{
	T*pointer=nullptr;int identity=0;ComPtr()=default;ComPtr(const ComPtr&)=delete;ComPtr&operator=(const ComPtr&)=delete;
	~ComPtr(){reset();}void reset(){if(pointer){current->event(105);current->trace.push_back(identity);}pointer=nullptr;identity=0;}
	ComPtr(ComPtr&&other)noexcept:pointer(std::exchange(other.pointer,nullptr)),identity(std::exchange(other.identity,0)){}
	ComPtr&operator=(ComPtr&&other)noexcept{reset();pointer=std::exchange(other.pointer,nullptr);identity=std::exchange(other.identity,0);return *this;}
	explicit operator bool()const{return pointer!=nullptr;}T*operator->()const{return pointer;}T**GetAddressOf(){return &pointer;}
	template<typename U>HRESULT As(ComPtr<U>*output){current->event(106);output->pointer=(current->flags&32)?nullptr:Instance<U>();output->identity=2;return (current->flags&16)?E_FAIL:0;}
};
using WriteRenderingParams=ComPtr<IDWriteRenderingParams1>;
struct RenderingParams{
	WriteRenderingParams defaultRenderingParams,customRenderingParams;
	RenderingParams(){current->event(107);if(current->active&&(current->flags&128))throw std::bad_alloc();}
	~RenderingParams(){current->event(108);}
};
struct Factory{
	HRESULT CreateMonitorRenderingParams(HMONITOR monitor,IDWriteRenderingParams**output){current->event(109);current->trace.push_back(reinterpret_cast<intptr_t>(monitor));*output=Instance<IDWriteRenderingParams>();return (current->flags&8)?E_FAIL:0;}
	HRESULT CreateCustomRenderingParams(float gamma,float enhanced,float grayscale,float level,int geometry,int mode,IDWriteRenderingParams1**output){current->event(110);current->trace.push_back(Bits(gamma));current->trace.push_back(Bits(enhanced));current->trace.push_back(Bits(grayscale));current->trace.push_back(Bits(level));current->trace.push_back(geometry);current->trace.push_back(mode);*output=(current->flags&256)?nullptr:Instance<IDWriteRenderingParams1>();return (current->flags&256)?E_FAIL:0;}
};
Factory factory;Factory*pIDWriteFactory=&factory;
namespace Internal{
HMONITOR MonitorFromWindowHandleScaling(HWND root){current->event(111);current->trace.push_back(reinterpret_cast<intptr_t>(root));const HMONITOR monitor=reinterpret_cast<HMONITOR>(43);if(current->mutation&1)*current->monitorLocation=monitor;return monitor;}
float GetDeviceScaleFactorWhenGdiScalingActive(HWND root){current->event(112);current->trace.push_back(reinterpret_cast<intptr_t>(root));const float next=FromBits(current->scale);if(current->mutation&2)*current->factorLocation=next;if(current->mutation&4)*current->factorLocation=-0.0f;return next;}
}
struct State{
	std::shared_ptr<RenderingParams>renderingParams;HMONITOR hCurrentMonitor=nullptr;float deviceScaleFactor=1.0f;struct{bool valid=true;}targets;
	HWND MainHWND()const{current->event(113);return reinterpret_cast<HWND>(17);}
	void Init(){if(current->flags&1){renderingParams=std::make_shared<RenderingParams>();if(current->flags&4){renderingParams->defaultRenderingParams.pointer=Instance<IDWriteRenderingParams1>();renderingParams->defaultRenderingParams.identity=3;}renderingParams->customRenderingParams.pointer=Instance<IDWriteRenderingParams1>();renderingParams->customRenderingParams.identity=4;}if(current->flags&2)hCurrentMonitor=reinterpret_cast<HMONITOR>(43);current->monitorLocation=&hCurrentMonitor;current->factorLocation=&deviceScaleFactor;}
	std::array<intptr_t,6>Snapshot()const{return {bool(renderingParams),renderingParams?bool(renderingParams->defaultRenderingParams):false,renderingParams?bool(renderingParams->customRenderingParams):false,reinterpret_cast<intptr_t>(hCurrentMonitor),Bits(deviceScaleFactor),targets.valid};}
};
}
static void*GetAncestor(void*window,int flag){using namespace NativeWindowsRenderParamsReference;current->event(114);current->trace.push_back(reinterpret_cast<intptr_t>(window));current->trace.push_back(flag);return reinterpret_cast<void*>(31);}
static int SystemParametersInfo(int action,int unused,uint32_t*contrast,int flags){using namespace NativeWindowsRenderParamsReference;current->event(115);current->trace.push_back(action);current->trace.push_back(unused);current->trace.push_back(flags);*contrast=current->contrast;return (current->flags&64)?0:1;}
namespace NativeWindowsRenderParamsReference {
namespace Original{
struct ScintillaWin:State{bool UpdateRenderingParams(bool)noexcept;};
#include "notex_reference_windows_render_params.inc"
}
namespace Port{
struct ScintillaWin:State{bool UpdateRenderingParams(bool)noexcept;};
#include "notex_windows_render_params_method.inc"
}
bool Compare(){size_t checked=0;
	for(unsigned flags=0;flags<512;++flags)for(UINT contrast:{0u,999u,1000u,1400u,2200u,2201u,0xffffffffu})for(uint32_t scale:{0u,0x80000000u,0x3f800000u,0x3fc00000u,0x40000000u,0x7fc00001u})for(int mutation=0;mutation<8;++mutation)for(bool force:{false,true}){
		Environment first,second;first.flags=second.flags=flags;first.contrast=second.contrast=contrast;first.scale=second.scale=scale;first.mutation=second.mutation=mutation;std::array<intptr_t,6>a{},b{};bool x,y;
		current=&first;{Original::ScintillaWin value;value.Init();first.active=true;x=value.UpdateRenderingParams(force);a=value.Snapshot();}
		current=&second;{Port::ScintillaWin value;value.Init();second.active=true;y=value.UpdateRenderingParams(force);b=value.Snapshot();}
		++checked;if(x!=y||a!=b||first.trace!=second.trace){std::fprintf(stderr,"Render parameter mismatch flags=%u contrast=%u scale=%08x mutation=%d force=%d result=%d/%d trace=%zu/%zu\n",flags,contrast,scale,mutation,force,x,y,first.trace.size(),second.trace.size());return false;}
	}
	std::printf("PASS Windows rendering parameters %zu original allocation/monitor/contrast/DPI/COM scenarios\n",checked);return true;
}
}
extern "C" bool notex_compare_windows_render_params_reference(){try{return NativeWindowsRenderParamsReference::Compare();}catch(const std::exception&error){std::fprintf(stderr,"Render parameter fixture error: %s\n",error.what());return false;}}
