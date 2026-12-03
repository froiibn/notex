use std::{fs,path::Path};
pub fn postprocess(path:&Path,output:&Path){
 let mut source=fs::read_to_string(path).unwrap().replace("\r\n","\n");let file=Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/windows_render_basic_bridge.inc");println!("cargo:rerun-if-changed={}",file.display());let bridge=fs::read_to_string(file).unwrap().replace("notex_windows_render_basic","notex_windows_render_params");
 let signature="bool ScintillaWin::UpdateRenderingParams(bool force) noexcept";let first=source.find(signature).unwrap();let open=first+source[first..].find('{').unwrap();let end=open+source[open..].find("\n}\n").unwrap()+2;fs::write(output.join("notex_reference_windows_render_params.inc"),&source[first..end]).unwrap();
 let locals="HWND root{};HMONITOR monitor{};ComPtr<IDWriteRenderingParams>params;WriteRenderingParams monitorParams,custom;UINT contrast=0;float nextScale=0;";
 let operations=r#"
 case 0:return static_cast<bool>(renderingParams);
 case 1:try{renderingParams=std::make_shared<RenderingParams>();return 1;}catch(const std::bad_alloc&){return 0;}
 case 2:root=::GetAncestor(MainHWND(),GA_ROOT);break;
 case 3:monitor=Internal::MonitorFromWindowHandleScaling(root);return reinterpret_cast<intptr_t>(monitor);
 case 4:return reinterpret_cast<intptr_t>(hCurrentMonitor);case 5:return static_cast<bool>(renderingParams->defaultRenderingParams);
 case 6:return pIDWriteFactory->CreateMonitorRenderingParams(monitor,params.GetAddressOf());
 case 7:return params.As(&monitorParams);case 8:return static_cast<bool>(monitorParams);
 case 9:return ::SystemParametersInfo(SPI_GETFONTSMOOTHINGCONTRAST,0,&contrast,0);case 10:return contrast;
 case 11:{uint32_t bits=static_cast<uint32_t>(argument);float gamma;std::memcpy(&gamma,&bits,sizeof(gamma));pIDWriteFactory->CreateCustomRenderingParams(gamma,monitorParams->GetEnhancedContrast(),monitorParams->GetGrayscaleEnhancedContrast(),monitorParams->GetClearTypeLevel(),monitorParams->GetPixelGeometry(),monitorParams->GetRenderingMode(),custom.GetAddressOf());break;}
 case 12:hCurrentMonitor=monitor;break;
 case 13:{nextScale=Internal::GetDeviceScaleFactorWhenGdiScalingActive(root);uint32_t bits;std::memcpy(&bits,&nextScale,sizeof(bits));return bits;}
 case 14:{uint32_t bits;std::memcpy(&bits,&deviceScaleFactor,sizeof(bits));return bits;}
 case 15:deviceScaleFactor=nextScale;break;case 16:targets.valid=false;break;
 case 17:renderingParams->defaultRenderingParams=std::move(monitorParams);break;case 18:renderingParams->customRenderingParams=std::move(custom);break;
 "#;
 let body=bridge.replace("$LOCALS",locals).replace("$OPERATIONS",operations).replace("$KIND","force?1u:0u").replace("$RESULT","return result!=0;");let changed=format!("{signature}{{{body}}}\n");source.replace_range(first..end,&changed);fs::write(output.join("notex_windows_render_params_method.inc"),changed).unwrap();source.insert_str(0,"#include <cstdint>\n#include <cstring>\n#include <exception>\nextern \"C\" intptr_t notex_windows_render_params(void*,bool(*)(void*,unsigned int,intptr_t,intptr_t*)noexcept,unsigned int)noexcept;\n");fs::write(path,source).unwrap();
}
