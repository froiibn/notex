use std::{fs,path::Path};
pub fn postprocess(path:&Path,output:&Path){
 let mut source=fs::read_to_string(path).unwrap().replace("\r\n","\n");let file=Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/windows_render_basic_bridge.inc");println!("cargo:rerun-if-changed={}",file.display());let bridge=fs::read_to_string(file).unwrap().replace("notex_windows_render_basic","notex_windows_paint");
 let mut originals=String::new();let mut methods=String::new();
 for(signature,kind,locals,operations,result)in[
 ("bool ScintillaWin::PaintDC(HDC hdc)",0,"std::optional<AutoSurface>surface;\n#if defined(USE_D2D)\nID2D1RenderTarget*target=nullptr;\n#endif\n",r#"
 case 0:return technology==Technology::Default;
 case 1:surface.emplace(hdc,this);break;case 2:return static_cast<bool>(*surface);
 case 3:Paint(*surface,rcPaint);break;case 4:(*surface)->Release();break;
 case 5:
 #if defined(USE_D2D)
 return 1;
 #else
 return 0;
 #endif
 #if defined(USE_D2D)
 case 6:RefreshStyleData();break;case 7:EnsureRenderTarget(hdc);break;
 case 8:target=targets.RenderTarget();return reinterpret_cast<intptr_t>(target);
 case 9:surface.emplace(target,this);break;case 10:SetRenderingParams(*surface);break;
 case 11:target->BeginDraw();break;case 12:return target->EndDraw();case 13:return static_cast<HRESULT>(D2DERR_RECREATE_TARGET);
 case 14:DropRenderTarget();break;case 15:return technology==Technology::DirectWrite1;
 case 16:return static_cast<bool>(pDXGISwapChain);case 17:{const DXGI_PRESENT_PARAMETERS parameters{};return pDXGISwapChain->Present1(1,0,&parameters);}
 #endif
 "#,"return result!=0;"),
 ("sptr_t ScintillaWin::WndPaint()",1,"std::optional<Painter>painter;",r#"
 case 0:return Platform::ShowAssertionPopUps(false);case 1:paintState=PaintState::painting;break;
 case 2:hRgnUpdate=::CreateRectRgn(0,0,0,0);break;case 3: ::GetUpdateRgn(MainHWND(),hRgnUpdate,FALSE);break;
 case 4:painter.emplace(MainHWND());break;case 5:rcPaint=PRectangleFromRECT(painter->ps.rcPaint);break;
 case 6:{const PRectangle client=GetClientRectangle();paintingAllText=BoundsContains(rcPaint,hRgnUpdate,client);break;}
 case 7:return PaintDC(painter->ps.hdc);case 8:paintState=PaintState::abandoned;break;
 case 9:painter.reset();break;case 10:return reinterpret_cast<intptr_t>(hRgnUpdate);
 case 11: ::DeleteRgn(hRgnUpdate);break;case 12:hRgnUpdate={};break;
 case 13:return paintState==PaintState::abandoned;case 14:FullPaint();break;case 15: ::ValidateRect(MainHWND(),nullptr);break;
 case 16:paintState=PaintState::notPainting;break;case 17:Platform::ShowAssertionPopUps(argument!=0);break;
 "#,"return static_cast<sptr_t>(result);"),
 ("void ScintillaWin::CTPaint(HWND hWnd)",2,"std::optional<Painter>painter;std::unique_ptr<Surface>surface;RECT rectangle{};\n#if defined(USE_D2D)\nHwndRenderTarget target;D2D1_RENDER_TARGET_PROPERTIES properties{};int scale=0;\n#endif\n",r#"
 case 0:painter.emplace(hWnd);break;case 1:surface=Surface::Allocate(technology);break;case 2:rectangle=GetClientRect(hWnd);break;
 case 3:return technology==Technology::Default;case 4:surface->Init(painter->ps.hdc,hWnd);break;
 case 5:
 #if defined(USE_D2D)
 return 1;
 #else
 return 0;
 #endif
 #if defined(USE_D2D)
 case 6:{scale=GetFirstIntegralMultipleDeviceScaleFactor();const FLOAT dpi=dpiDefault*static_cast<float>(scale);properties=D2D1::RenderTargetProperties(D2D1_RENDER_TARGET_TYPE_DEFAULT,{DXGI_FORMAT_UNKNOWN,D2D1_ALPHA_MODE_UNKNOWN},dpi,dpi);break;}
 case 7:return technology==Technology::DirectWriteRetain;
 case 8:{const D2D1_HWND_RENDER_TARGET_PROPERTIES windowProperties=D2D1::HwndRenderTargetProperties(hWnd,::GetSizeUFromRect(rectangle,scale),static_cast<D2D1_PRESENT_OPTIONS>(argument));return CreateHwndRenderTarget(&properties,&windowProperties,target);}
 case 10:assert(target);break;case 11:return static_cast<bool>(target);case 12:surface->Init(target.Get(),hWnd);break;case 13:target->BeginDraw();break;
 case 18:target->EndDraw();break;
 #else
 case 11:return 0;
 #endif
 case 9:surface->Release();break;case 14:surface->SetMode(CurrentSurfaceMode());break;case 15:SetRenderingParams(surface.get());break;case 16:ct.PaintCT(surface.get());break;
 case 17:
 #if defined(USE_D2D)
 return 1;
 #else
 return 0;
 #endif
 "#,""),
 ("void ScintillaWin::SetRenderingParams([[maybe_unused]] Surface *psurf) const",3,"\n#if defined(USE_D2D)\nISetRenderingParams*setter=nullptr;\n#endif\n",r#"
 #if defined(USE_D2D)
 case 0:return reinterpret_cast<intptr_t>(psurf);case 1:setter=dynamic_cast<ISetRenderingParams*>(psurf);return reinterpret_cast<intptr_t>(setter);case 2:setter->SetRenderingParams(renderingParams);break;
 #endif
 "#,""),
 ]{
  let first=source.find(signature).expect(signature);let open=first+source[first..].find('{').unwrap();let end=open+source[open..].find("\n}\n").unwrap()+2;originals.push_str(&source[first..end]);originals.push('\n');let body=bridge.replace("$LOCALS",locals).replace("$OPERATIONS",operations).replace("$KIND",&kind.to_string()).replace("$RESULT",result);let changed=format!("{signature}{{{body}}}\n");source.replace_range(first..end,&changed);methods.push_str(&changed);
 }
 fs::write(output.join("notex_reference_windows_paint.inc"),originals).unwrap();fs::write(output.join("notex_windows_paint_methods.inc"),methods).unwrap();source.insert_str(0,"#include <cstdint>\n#include <exception>\nextern \"C\" intptr_t notex_windows_paint(void*,bool(*)(void*,unsigned int,intptr_t,intptr_t*)noexcept,unsigned int)noexcept;\n");fs::write(path,source).unwrap();
}
