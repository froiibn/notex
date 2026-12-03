use std::{fs,path::Path};
pub fn postprocess(path:&Path,output:&Path){
 let mut source=fs::read_to_string(path).unwrap().replace("\r\n","\n");
 let bridge=Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/windows_render_basic_bridge.inc");
 println!("cargo:rerun-if-changed={}",bridge.display());
 let bridge=fs::read_to_string(bridge).unwrap();
 let mut originals=String::new();let mut methods=String::new();
 for (signature,kind,locals,operations,result)in [
 ("HRESULT ScintillaWin::Create3D() noexcept",0,"",r#"
 case 0:return static_cast<bool>(device.pDirect2DDevice);
 case 1:targets.Release();break;case 2:pDXGISwapChain=nullptr;break;
 case 3:device.Release();break;case 4:return device.CreateDevice();
 "#,"return static_cast<HRESULT>(result);"),
 ("void ScintillaWin::EnsureRenderTarget(HDC hdc)",1,"",r#"
 case 0:return targets.valid;case 1:DropRenderTarget();break;case 2:targets.valid=true;break;
 case 3:return reinterpret_cast<intptr_t>(targets.RenderTarget());case 4:CreateRenderTarget();break;case 5:DropGraphics();break;
 case 6:return technology==Technology::DirectWriteDC;case 7:return static_cast<bool>(targets.pDCRT);
 case 8:{const RECT rect=GetClientRect(MainHWND());return targets.pDCRT->BindDC(hdc,&rect);}
 case 9:Platform::DebugPrintf("BindDC failed 0x%lx\n",static_cast<long>(argument));break;
 "#,""),
 ("void ScintillaWin::SizeWindow()",2,"",r#"
 case 0:rectangleClient=wMain.GetClientPosition();break;
 case 1:return E_FAIL;case 2:return technology==Technology::DirectWrite;case 3:return technology==Technology::DirectWriteRetain;
 case 4:return static_cast<bool>(targets.pHwndRT);
 case 5:return targets.pHwndRT->Resize(::GetSizeUFromRect(GetClientRect(MainHWND()),GetFirstIntegralMultipleDeviceScaleFactor()));
 case 6:Platform::DebugPrintf("Failed to Resize ID2D1HwndRenderTarget 0x%lx\n",static_cast<long>(argument));break;
 case 7:return technology==Technology::DirectWrite1;case 8:return static_cast<bool>(pDXGISwapChain);case 9:return static_cast<bool>(targets.pDeviceContext);
 case 10:return paintState==PaintState::notPainting;case 11:targets.pDeviceContext->SetTarget(nullptr);break;
 case 12:return pDXGISwapChain->ResizeBuffers(0,0,0,DXGI_FORMAT_UNKNOWN,0);
 case 13:return SetBackBuffer(MainHWND(),pDXGISwapChain.Get());
 case 14:Platform::DebugPrintf("Failed ResizeBuffers 0x%lx\n",static_cast<long>(argument));break;
 case 15:DropRenderTarget();break;case 16:targets.valid=false;break;case 17:ChangeSize();break;
 "#,""),
 ("void ScintillaWin::FullPaint()",3,"HDC hdc{};",r#"
 case 0:return technology==Technology::Default;case 1:return technology==Technology::DirectWriteDC;
 case 2:hdc=::GetDC(MainHWND());break;case 3:FullPaintDC(hdc);break;case 4: ::ReleaseDC(MainHWND(),hdc);break;
 case 5:FullPaintDC({});break;
 "#,""),
 ("void ScintillaWin::FullPaintDC(HDC hdc)",4,"",r#"
 case 0:paintState=PaintState::painting;break;case 1:rcPaint=GetClientRectangle();break;
 case 2:paintingAllText=true;break;case 3:PaintDC(hdc);break;case 4:paintState=PaintState::notPainting;break;
 "#,""),
 ("bool ScintillaWin::IsCompatibleDC(HDC hOtherDC) noexcept",5,"HDC hdc{};",r#"
 case 0:hdc=::GetDC(MainHWND());break;case 1:return ::GetDeviceCaps(hdc,static_cast<int>(argument));
 case 2:return ::GetDeviceCaps(hOtherDC,static_cast<int>(argument));case 3: ::ReleaseDC(MainHWND(),hdc);break;
 "#,"return result!=0;"),
 ]{
  let first=source.find(signature).expect(signature);let open=first+source[first..].find('{').unwrap();let end=open+source[open..].find("\n}\n").unwrap()+2;
  let original=&source[first..end];
  // SizeWindow's non-D2D variant is retained below. Other selected D2D-only
  // methods already sit inside the original USE_D2D guard.
  originals.push_str(original);originals.push('\n');
  let operations=if kind==2{format!("\n#if defined(USE_D2D)\n{operations}\n#else\ncase 0:rectangleClient=wMain.GetClientPosition();break;case 1:return 0;case 2:return 0;case 3:return 0;case 7:return 0;case 17:ChangeSize();break;\n#endif\n")}else{operations.to_owned()};
  let body=bridge.replace("$LOCALS",locals).replace("$OPERATIONS",&operations).replace("$KIND",&kind.to_string()).replace("$RESULT",result);
  let replacement=format!("{signature}{{{body}}}\n");source.replace_range(first..end,&replacement);methods.push_str(&replacement);
 }
 fs::write(output.join("notex_reference_windows_render_basic.inc"),originals).unwrap();
 fs::write(output.join("notex_windows_render_basic_methods.inc"),methods).unwrap();
 source.insert_str(0,"#include <cstdint>\n#include <exception>\nextern \"C\" intptr_t notex_windows_render_basic(void*,bool(*)(void*,unsigned int,intptr_t,intptr_t*)noexcept,unsigned int)noexcept;\n");
 fs::write(path,source).unwrap();
}
