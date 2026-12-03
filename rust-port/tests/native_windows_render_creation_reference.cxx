#define NOMINMAX
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <d2d1_1.h>
#include <d3d11_1.h>
#include <algorithm>
#include <array>
#include <cassert>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <stdexcept>
#include <tuple>
#include <utility>
#include <vector>
#undef IID_PPV_ARGS
#define IID_PPV_ARGS(value) value
extern "C" intptr_t notex_windows_render_creation(void*,bool(*)(void*,unsigned int,intptr_t,intptr_t*)noexcept,unsigned int)noexcept;
namespace NativeWindowsRenderCreationReference {
enum class Technology{Default,DirectWrite,DirectWriteRetain,DirectWriteDC,DirectWrite1};
constexpr float dpiDefault=96.0f;
struct Environment{std::vector<intptr_t>trace;unsigned failures=0;int mutation=0;Technology*technology=nullptr;HRESULT step(int code){trace.push_back(code);return (failures&(1u<<(code%8)))?E_FAIL:S_OK;}};
thread_local Environment*current=nullptr;
template<typename T>struct ComPtr;
struct IDXGISurface{};struct ID2D1Bitmap1{};struct ID3D11Device{};
struct IDXGIAdapter;struct IDXGIFactory2;struct IDXGISwapChain1;struct IDXGIDevice;struct ID2D1DeviceContext;struct ID2D1Device;
template<typename T>T*instance(){static T value;return &value;}
template<typename T>struct ComPtr{
	T*pointer=nullptr;ComPtr()=default;ComPtr(const ComPtr&)=delete;ComPtr&operator=(const ComPtr&)=delete;
	~ComPtr(){reset();}void reset(){if(pointer)current->trace.push_back(900);pointer=nullptr;}
	ComPtr(ComPtr&&other)noexcept:pointer(std::exchange(other.pointer,nullptr)){}
	ComPtr&operator=(ComPtr&&other)noexcept{reset();pointer=std::exchange(other.pointer,nullptr);return *this;}
	ComPtr&operator=(std::nullptr_t)noexcept{reset();return *this;}
	explicit operator bool()const noexcept{return pointer!=nullptr;}T*Get()const noexcept{return pointer;}T*operator->()const noexcept{return pointer;}T**GetAddressOf()noexcept{return &pointer;}T**ReleaseAndGetAddressOf()noexcept{reset();return &pointer;}
	template<typename U>HRESULT As(ComPtr<U>*output)const{output->pointer=instance<U>();return current->step(101);}
};
struct IDXGISwapChain1{HRESULT GetBuffer(int,IDXGISurface**output){*output=instance<IDXGISurface>();return current->step(103);}};
struct IDXGIFactory2{HRESULT CreateSwapChainForHwnd(ID3D11Device*,HWND,const DXGI_SWAP_CHAIN_DESC1*description,void*,void*,IDXGISwapChain1**output){current->trace.push_back(description->Width);current->trace.push_back(description->Height);current->trace.push_back(description->Format);current->trace.push_back(description->Stereo);current->trace.push_back(description->SampleDesc.Count);current->trace.push_back(description->SampleDesc.Quality);current->trace.push_back(description->BufferUsage);current->trace.push_back(description->BufferCount);current->trace.push_back(description->Scaling);current->trace.push_back(description->SwapEffect);current->trace.push_back(description->Flags);*output=instance<IDXGISwapChain1>();return current->step(106);}};
struct IDXGIAdapter{HRESULT GetParent(IDXGIFactory2**output){*output=instance<IDXGIFactory2>();return current->step(105);}};
struct IDXGIDevice{HRESULT GetAdapter(IDXGIAdapter**output){*output=instance<IDXGIAdapter>();return current->step(104);}};
struct ID2D1DeviceContext{HRESULT CreateBitmapFromDxgiSurface(IDXGISurface*,const D2D1_BITMAP_PROPERTIES1*properties,ID2D1Bitmap1**output){current->trace.push_back(static_cast<int>(properties->dpiX));current->trace.push_back(static_cast<int>(properties->dpiY));current->trace.push_back(properties->bitmapOptions);current->trace.push_back(properties->pixelFormat.format);current->trace.push_back(properties->pixelFormat.alphaMode);*output=instance<ID2D1Bitmap1>();return current->step(107);}void SetTarget(ID2D1Bitmap1*){current->trace.push_back(108);}};
struct ID2D1Device{HRESULT CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS,ID2D1DeviceContext**output){*output=instance<ID2D1DeviceContext>();return current->step(109);}};
struct FakeFactory{HRESULT CreateDevice(IDXGIDevice*,ID2D1Device**output){*output=instance<ID2D1Device>();return current->step(102);}};
FakeFactory factory;FakeFactory*pD2DFactory=&factory;
HRESULT CreateD3D(ComPtr<ID3D11Device>&output){output.pointer=instance<ID3D11Device>();return current->step(100);}
struct RenderTarget{};using HwndRenderTarget=ComPtr<RenderTarget>;using DCRenderTarget=ComPtr<RenderTarget>;
struct Targets{HwndRenderTarget pHwndRT;DCRenderTarget pDCRT;ComPtr<ID2D1DeviceContext>pDeviceContext;void Release(){current->trace.push_back(110);pHwndRT=nullptr;pDCRT=nullptr;pDeviceContext=nullptr;}};
HRESULT CreateDCRenderTarget(const D2D1_RENDER_TARGET_PROPERTIES*properties,DCRenderTarget&output){current->trace.push_back(properties->pixelFormat.format);current->trace.push_back(properties->pixelFormat.alphaMode);current->trace.push_back(static_cast<int>(properties->dpiX));current->trace.push_back(static_cast<int>(properties->dpiY));output.pointer=instance<RenderTarget>();return current->step(111);}
HRESULT CreateHwndRenderTarget(const D2D1_RENDER_TARGET_PROPERTIES*properties,const D2D1_HWND_RENDER_TARGET_PROPERTIES*window,HwndRenderTarget&output){current->trace.push_back(properties->pixelFormat.format);current->trace.push_back(properties->pixelFormat.alphaMode);current->trace.push_back(static_cast<int>(properties->dpiX));current->trace.push_back(static_cast<int>(properties->dpiY));current->trace.push_back(window->pixelSize.width);current->trace.push_back(window->pixelSize.height);current->trace.push_back(window->presentOptions);output.pointer=instance<RenderTarget>();return current->step(112);}
UINT DpiForWindow(HWND){current->trace.push_back(113);return 144;}
RECT GetClientRect(HWND){current->trace.push_back(114);if(current->mutation&1)*current->technology=Technology::DirectWriteRetain;return {0,0,320,200};}
D2D1_SIZE_U SizeFromRect(const RECT&rect,int scale){return {static_cast<uint32_t>((rect.right-rect.left)*scale),static_cast<uint32_t>((rect.bottom-rect.top)*scale)};}
namespace Platform{void DebugPrintf(const char*,long value){current->trace.push_back(115);current->trace.push_back(value);}}
}
static D2D1_SIZE_U GetSizeUFromRect(const RECT&rect,int scale){return NativeWindowsRenderCreationReference::SizeFromRect(rect,scale);}
namespace NativeWindowsRenderCreationReference {
namespace Original {
struct DirectDevice{ComPtr<ID3D11Device>pDirect3DDevice;ComPtr<ID2D1Device>pDirect2DDevice;ComPtr<IDXGIDevice>pDXGIDevice;HRESULT CreateDevice()noexcept;};
struct ScintillaWin{Technology technology=Technology::Default;DirectDevice device;Targets targets;ComPtr<IDXGISwapChain1>pDXGISwapChain;HWND MainHWND(){current->trace.push_back(116);return reinterpret_cast<HWND>(17);}int GetFirstIntegralMultipleDeviceScaleFactor(){current->trace.push_back(117);if(current->mutation&2)technology=Technology::DirectWrite;return 2;}HRESULT Create3D(){device.pDirect2DDevice.pointer=instance<ID2D1Device>();return current->step(118);}HRESULT SetBackBuffer(HWND,IDXGISwapChain1*);HRESULT CreateSwapChain(HWND);void CreateRenderTarget();};
#include "notex_reference_windows_render_creation.inc"
}
namespace Port {
struct DirectDevice{ComPtr<ID3D11Device>pDirect3DDevice;ComPtr<ID2D1Device>pDirect2DDevice;ComPtr<IDXGIDevice>pDXGIDevice;HRESULT CreateDevice()noexcept;};
struct ScintillaWin{Technology technology=Technology::Default;DirectDevice device;Targets targets;ComPtr<IDXGISwapChain1>pDXGISwapChain;HWND MainHWND(){current->trace.push_back(116);return reinterpret_cast<HWND>(17);}int GetFirstIntegralMultipleDeviceScaleFactor(){current->trace.push_back(117);if(current->mutation&2)technology=Technology::DirectWrite;return 2;}HRESULT Create3D(){device.pDirect2DDevice.pointer=instance<ID2D1Device>();return current->step(118);}HRESULT SetBackBuffer(HWND,IDXGISwapChain1*);HRESULT CreateSwapChain(HWND);void CreateRenderTarget();};
#include "notex_windows_render_creation_methods.inc"
}
template<typename T>std::array<bool,7>State(const T&value){return {bool(value.device.pDirect3DDevice),bool(value.device.pDirect2DDevice),bool(value.device.pDXGIDevice),bool(value.targets.pHwndRT),bool(value.targets.pDCRT),bool(value.targets.pDeviceContext),bool(value.pDXGISwapChain)};}
template<typename T>void Init(T&value,unsigned flags,int technology){value.technology=static_cast<Technology>(technology);if(flags&1)value.device.pDirect3DDevice.pointer=instance<ID3D11Device>();if(flags&2)value.device.pDirect2DDevice.pointer=instance<ID2D1Device>();if(flags&4)value.device.pDXGIDevice.pointer=instance<IDXGIDevice>();if(flags&8)value.targets.pHwndRT.pointer=instance<RenderTarget>();if(flags&16)value.targets.pDCRT.pointer=instance<RenderTarget>();if(flags&32)value.targets.pDeviceContext.pointer=instance<ID2D1DeviceContext>();if(flags&64)value.pDXGISwapChain.pointer=instance<IDXGISwapChain1>();}
template<typename T>HRESULT Run(T&value,int kind){switch(kind){case 0:return value.device.CreateDevice();case 1:value.targets.pDeviceContext.pointer=instance<ID2D1DeviceContext>();return value.SetBackBuffer(reinterpret_cast<HWND>(17),instance<IDXGISwapChain1>());case 2:value.device.pDXGIDevice.pointer=instance<IDXGIDevice>();return value.CreateSwapChain(reinterpret_cast<HWND>(17));default:value.CreateRenderTarget();return S_OK;}}
bool Compare(){size_t checked=0;for(unsigned failures=0;failures<256;++failures)for(unsigned flags=0;flags<128;++flags)for(int technology=0;technology<5;++technology)for(int kind=0;kind<4;++kind)for(int mutation=0;mutation<4;++mutation){Environment first,second;first.failures=second.failures=failures;first.mutation=second.mutation=mutation;std::array<bool,7>a{},b{};HRESULT x,y;current=&first;{Original::ScintillaWin value;Init(value,flags,technology);first.technology=&value.technology;x=Run(value,kind);a=State(value);}current=&second;{Port::ScintillaWin value;Init(value,flags,technology);second.technology=&value.technology;y=Run(value,kind);b=State(value);}++checked;if(x!=y||a!=b||first.trace!=second.trace){std::fprintf(stderr,"Render creation mismatch kind=%d flags=%u technology=%d failures=%u mutation=%d result=%ld/%ld trace=%zu/%zu\n",kind,flags,technology,failures,mutation,static_cast<long>(x),static_cast<long>(y),first.trace.size(),second.trace.size());return false;}}std::printf("PASS Windows render creation %zu original HRESULT/COM state and lifetime scenarios\n",checked);return true;}
}
extern "C" bool notex_compare_windows_render_creation_reference(){try{return NativeWindowsRenderCreationReference::Compare();}catch(const std::exception&error){std::fprintf(stderr,"Render creation fixture error: %s\n",error.what());return false;}}
