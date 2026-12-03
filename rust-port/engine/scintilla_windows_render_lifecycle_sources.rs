use std::{fs,path::Path};
pub fn postprocess(path:&Path,output:&Path){
 let mut source=fs::read_to_string(path).unwrap().replace("\r\n","\n");let file=Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/windows_render_basic_bridge.inc");println!("cargo:rerun-if-changed={}",file.display());let bridge=fs::read_to_string(file).unwrap().replace("notex_windows_render_basic","notex_windows_render_lifecycle");let mut original=String::new();let mut methods=String::new();
 for(signature,kind,locals,operations)in[
 ("ScintillaWin::ScintillaWin(HWND hwnd)",0,"HMODULE user32{};",r#"
 case 0:lastKeyDownConsumed=false;lastHighSurrogateChar=0;break;
 case 1:capturedMouse=false;trackedMouseLeave=false;break;case 2:typingWithoutCursor=false;cursorIsHidden=false;break;
 case 3:SetCoalescableTimerFn=nullptr;break;case 4:linesPerScroll=0;charsPerScroll=0;break;
 case 5:dpi=DpiForWindow(hwnd);break;case 6:hRgnUpdate={};break;case 7:hasOKText=false;break;
 case 8:cfColumnSelect=RegisterClipboardType(L"MSDEVColumnSelect");break;
 case 9:cfBorlandIDEBlockType=RegisterClipboardType(L"Borland IDE Block Type");break;
 case 10:cfLineSelect=RegisterClipboardType(L"MSDEVLineSelect");break;
 case 11:cfVSLineTag=RegisterClipboardType(L"VisualStudioEditorOperationsLineCutCopyClipboardTag");break;
 case 12:hrOle=E_FAIL;break;case 13:wMain=hwnd;break;case 14:dob.sci=this;break;case 15:ds.sci=this;break;case 16:dt.sci=this;break;
 case 17:sysCaretBitmap={};break;case 18:sysCaretWidth=0;break;case 19:sysCaretHeight=0;break;
 case 20:styleIdleInQueue=false;break;
 case 21:
 #if defined(USE_D2D)
 hCurrentMonitor={};
 #endif
 break;
 case 22:caret.period=::GetCaretBlinkTime();return caret.period;case 23:caret.period=0;break;
 case 24:hrOle=::OleInitialize(nullptr);break;
 case 25:user32=::GetModuleHandleW(L"user32.dll");break;
 case 26:SetCoalescableTimerFn=DLLFunction<SetCoalescableTimerSig>(user32,"SetCoalescableTimer");break;
 case 27:vs.indicators[IndicatorUnknown]=Indicator(IndicatorStyle::Hidden,colourIME);break;
 case 28:vs.indicators[IndicatorInput]=Indicator(IndicatorStyle::Dots,colourIME);break;
 case 29:vs.indicators[IndicatorConverted]=Indicator(IndicatorStyle::CompositionThick,colourIME);break;
 case 30:vs.indicators[IndicatorTarget]=Indicator(IndicatorStyle::StraightBox,colourIME);break;
 "#),
 ("void ScintillaWin::Finalise()",1,"",r#"
 case 0:ScintillaBase::Finalise();break;case 1:FineTickerCancel(static_cast<TickReason>(argument));break;
 case 2:SetIdle(false);break;case 3:DropRenderTarget();break;case 4: ::RevokeDragDrop(MainHWND());break;
 case 5:return hrOle;case 6: ::OleUninitialize();break;
 "#),
 ("ScintillaWin::~ScintillaWin()",2,"",r#"
 case 0:return reinterpret_cast<intptr_t>(sysCaretBitmap);case 1: ::DeleteObject(sysCaretBitmap);break;case 2:sysCaretBitmap={};break;
 "#),
 ]{
  let first=source.find(signature).expect(signature);let open=first+source[first..].find('{').unwrap();let end=open+source[open..].find("\n}\n").unwrap()+2;original.push_str(&source[first..end]);original.push('\n');let body=bridge.replace("$LOCALS",locals).replace("$OPERATIONS",operations).replace("$KIND",&kind.to_string()).replace("$RESULT","");let changed=format!("{signature}{{{body}}}\n");source.replace_range(first..end,&changed);methods.push_str(&changed);
 }
 let signature="[[nodiscard]] ID2D1RenderTarget *RenderTarget() const noexcept";let first=source.find(signature).expect("render target selection");let open=first+source[first..].find('{').unwrap();let end=open+source[open..].find("\n\t}").unwrap()+3;let helper=&source[first..end];fs::write(output.join("notex_reference_windows_render_target.inc"),helper).unwrap();
 let operations=r#"case 0:return static_cast<bool>(pHwndRT);case 1:return reinterpret_cast<intptr_t>(static_cast<ID2D1RenderTarget*>(pHwndRT.Get()));case 2:return static_cast<bool>(pDCRT);case 3:return reinterpret_cast<intptr_t>(static_cast<ID2D1RenderTarget*>(pDCRT.Get()));case 4:return static_cast<bool>(pDeviceContext);case 5:return reinterpret_cast<intptr_t>(static_cast<ID2D1RenderTarget*>(pDeviceContext.Get()));"#;
 let body=bridge.replace("$LOCALS","").replace("$OPERATIONS",operations).replace("$KIND","3").replace("$RESULT","return reinterpret_cast<ID2D1RenderTarget*>(result);");let changed=format!("{signature}{{{body}}}\n");source.replace_range(first..end,&changed);fs::write(output.join("notex_windows_render_target.inc"),changed).unwrap();
 let signature="D2D1_SIZE_U GetSizeUFromRect(const RECT &rc, const int scaleFactor) noexcept";let first=source.find(signature).unwrap();let open=first+source[first..].find('{').unwrap();let end=open+source[open..].find("\n}\n").unwrap()+2;fs::write(output.join("notex_reference_windows_scaled_rect.inc"),&source[first..end]).unwrap();let changed=format!("{signature}{{const auto size=notex_windows_scaled_rect(rc.left,rc.top,rc.right,rc.bottom,scaleFactor);return D2D1::SizeU(static_cast<UINT32>(size),static_cast<UINT32>(size>>32));}}\n");source.replace_range(first..end,&changed);fs::write(output.join("notex_windows_scaled_rect.inc"),changed).unwrap();
 fs::write(output.join("notex_reference_windows_render_lifecycle.inc"),original).unwrap();fs::write(output.join("notex_windows_render_lifecycle_methods.inc"),methods).unwrap();source.insert_str(0,"#include <cstdint>\n#include <exception>\nextern \"C\" intptr_t notex_windows_render_lifecycle(void*,bool(*)(void*,unsigned int,intptr_t,intptr_t*)noexcept,unsigned int)noexcept;\nextern \"C\" uint64_t notex_windows_scaled_rect(int32_t,int32_t,int32_t,int32_t,int32_t)noexcept;\n");fs::write(path,source).unwrap();
}
