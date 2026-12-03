use std::{fs,path::Path};
pub fn postprocess(path:&Path,output:&Path){
 let mut source=fs::read_to_string(path).unwrap().replace("\r\n","\n");
 let bridge=Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/windows_render_basic_bridge.inc");println!("cargo:rerun-if-changed={}",bridge.display());let bridge=fs::read_to_string(bridge).unwrap().replace("notex_windows_render_basic","notex_windows_render_creation");
 let mut originals=String::new();let mut methods=String::new();
 for(signature,kind,locals,operations,result)in[
 ("HRESULT DirectDevice::CreateDevice() noexcept",0,"",r#"
 case 0:return static_cast<bool>(pDirect2DDevice);case 1:return E_FAIL;
 case 2:return CreateD3D(pDirect3DDevice);case 3:return pDirect3DDevice.As(&pDXGIDevice);
 case 4:Platform::DebugPrintf("Failed to create DXGI device 0x%lx\n",static_cast<long>(argument));break;
 case 5:return pD2DFactory->CreateDevice(pDXGIDevice.Get(),pDirect2DDevice.ReleaseAndGetAddressOf());
 case 6:Platform::DebugPrintf("Failed to create D2D device 0x%lx\n",static_cast<long>(argument));break;
 "#,"return static_cast<HRESULT>(result);"),
 ("HRESULT ScintillaWin::SetBackBuffer(HWND hwnd, IDXGISwapChain1 *pSwapChain)",1,"ComPtr<IDXGISurface>dxgiBackBuffer;ComPtr<ID2D1Bitmap1>pDirect2DBackBuffer;",r#"
 case 0:assert(targets.pDeviceContext);break;
 case 1:return pSwapChain->GetBuffer(0,IID_PPV_ARGS(dxgiBackBuffer.GetAddressOf()));
 case 2:{const FLOAT dpi=static_cast<FLOAT>(DpiForWindow(hwnd));const D2D1_BITMAP_PROPERTIES1 properties=D2D1::BitmapProperties1(D2D1_BITMAP_OPTIONS_TARGET|D2D1_BITMAP_OPTIONS_CANNOT_DRAW,D2D1::PixelFormat(DXGI_FORMAT_B8G8R8A8_UNORM,D2D1_ALPHA_MODE_IGNORE),dpi,dpi);return targets.pDeviceContext->CreateBitmapFromDxgiSurface(dxgiBackBuffer.Get(),&properties,pDirect2DBackBuffer.GetAddressOf());}
 case 3:targets.pDeviceContext->SetTarget(pDirect2DBackBuffer.Get());break;
 "#,"return static_cast<HRESULT>(result);"),
 ("HRESULT ScintillaWin::CreateSwapChain(HWND hwnd)",2,"ComPtr<IDXGIAdapter>dxgiAdapter;ComPtr<IDXGIFactory2>dxgiFactory;ComPtr<IDXGISwapChain1>pSwapChain;",r#"
 case 0:pDXGISwapChain=nullptr;assert(device.pDXGIDevice);break;
 case 1:return device.pDXGIDevice->GetAdapter(dxgiAdapter.GetAddressOf());
 case 2:return dxgiAdapter->GetParent(IID_PPV_ARGS(dxgiFactory.GetAddressOf()));
 case 3:{DXGI_SWAP_CHAIN_DESC1 description{};description.Width=0;description.Height=0;description.Format=DXGI_FORMAT_B8G8R8A8_UNORM;description.Stereo=false;description.SampleDesc.Count=1;description.SampleDesc.Quality=0;description.BufferUsage=DXGI_USAGE_RENDER_TARGET_OUTPUT;description.BufferCount=2;description.Scaling=DXGI_SCALING_STRETCH;description.SwapEffect=DXGI_SWAP_EFFECT_DISCARD;description.Flags=0;return dxgiFactory->CreateSwapChainForHwnd(device.pDirect3DDevice.Get(),hwnd,&description,nullptr,nullptr,pSwapChain.GetAddressOf());}
 case 4:return SetBackBuffer(hwnd,pSwapChain.Get());case 5:pDXGISwapChain=std::move(pSwapChain);break;
 "#,"return static_cast<HRESULT>(result);"),
 ("void ScintillaWin::CreateRenderTarget()",3,"HWND hw{};RECT rect{};int scale=0;D2D1_RENDER_TARGET_PROPERTIES properties{};",r#"
 case 0:hw=MainHWND();break;case 1:return technology==Technology::DirectWriteDC;
 case 2:{const D2D1_RENDER_TARGET_PROPERTIES properties=D2D1::RenderTargetProperties(D2D1_RENDER_TARGET_TYPE_DEFAULT,{DXGI_FORMAT_B8G8R8A8_UNORM,D2D1_ALPHA_MODE_IGNORE},dpiDefault,dpiDefault);return CreateDCRenderTarget(&properties,targets.pDCRT);}
 case 3:Platform::DebugPrintf("Failed CreateDCRenderTarget 0x%lx\n",static_cast<long>(argument));break;
 case 4:targets.Release();break;case 5:return technology==Technology::DirectWrite1;case 6:return Create3D();
 case 7:return device.pDirect2DDevice->CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE,targets.pDeviceContext.ReleaseAndGetAddressOf());
 case 8:Platform::DebugPrintf("Failed CreateDeviceContext 0x%lx\n",static_cast<long>(argument));break;
 case 9:return CreateSwapChain(hw);case 10:Platform::DebugPrintf("Failed CreateSwapChain 0x%lx\n",static_cast<long>(argument));break;
 case 11:{rect=GetClientRect(hw);scale=GetFirstIntegralMultipleDeviceScaleFactor();const FLOAT dpi=dpiDefault*static_cast<float>(scale);properties=D2D1::RenderTargetProperties(D2D1_RENDER_TARGET_TYPE_DEFAULT,{DXGI_FORMAT_UNKNOWN,D2D1_ALPHA_MODE_UNKNOWN},dpi,dpi);break;}
 case 12:return technology==Technology::DirectWriteRetain;
 case 13:{const D2D1_HWND_RENDER_TARGET_PROPERTIES windowProperties=D2D1::HwndRenderTargetProperties(hw,::GetSizeUFromRect(rect,scale),static_cast<D2D1_PRESENT_OPTIONS>(argument));return CreateHwndRenderTarget(&properties,&windowProperties,targets.pHwndRT);}
 case 14:Platform::DebugPrintf("Failed CreateHwndRenderTarget 0x%lx\n",static_cast<long>(argument));break;
 "#,""),
 ]{
  let first=source.find(signature).expect(signature);let open=first+source[first..].find('{').unwrap();let end=open+source[open..].find("\n}\n").unwrap()+2;originals.push_str(&source[first..end]);originals.push('\n');
  let body=bridge.replace("$LOCALS",locals).replace("$OPERATIONS",operations).replace("$KIND",&kind.to_string()).replace("$RESULT",result);let replacement=format!("{signature}{{{body}}}\n");source.replace_range(first..end,&replacement);methods.push_str(&replacement);
 }
 fs::write(output.join("notex_reference_windows_render_creation.inc"),originals).unwrap();fs::write(output.join("notex_windows_render_creation_methods.inc"),methods).unwrap();
 source.insert_str(0,"#include <cstdint>\n#include <exception>\nextern \"C\" intptr_t notex_windows_render_creation(void*,bool(*)(void*,unsigned int,intptr_t,intptr_t*)noexcept,unsigned int)noexcept;\n");fs::write(path,source).unwrap();
}
