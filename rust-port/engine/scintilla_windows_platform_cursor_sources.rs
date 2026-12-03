use std::{fs,path::Path};
fn bounds(source:&str,signature:&str)->(usize,usize){let start=source.find(signature).expect(signature);let brace=start+source[start..].find('{').unwrap();let mut depth=0;for(offset,byte)in source.as_bytes()[brace..].iter().enumerate(){match byte{b'{'=>depth+=1,b'}'=>{depth-=1;if depth==0{return(start,brace+offset+1)}},_=>{}}}panic!("cursor body {signature}")}
pub fn postprocess(path:&Path,manifest:&Path,output:&Path){
 let mut source=fs::read_to_string(path).unwrap().replace("\r\n","\n");
 let ffi=manifest.join("engine/windows_platform_cursor_ffi.h");println!("cargo:rerun-if-changed={}",ffi.display());fs::copy(ffi,output.join("windows_platform_cursor_ffi.h")).unwrap();
 let start=source.find("class CursorHelper {").unwrap();let end=start+source[start..].find("\n};").unwrap()+3;
 fs::write(output.join("notex_reference_windows_cursor_class.inc"),&source[start..end]).unwrap();
 source=source.replace("scale{ static_cast<float>(width) / baseSize }","scale{ notex_windows_cursor_scale(width_) }");
 let mut reference=String::new();let mut methods=String::new();
 for(signature,kind,locals,operations,result)in[
 ("HCURSOR Create() noexcept",0,"HBITMAP mono{},bitmap{};ICONINFO info{};",r#"
 case 0:mono=::CreateBitmap(width,height,1,1,nullptr);v.a=reinterpret_cast<intptr_t>(mono);break;
 case 1:bitmap=bm.Extract();break;case 2:v.a=width;break;
 case 3:info={false,static_cast<DWORD>(v.a),0,mono,bitmap};break;
 case 4:v.a=reinterpret_cast<intptr_t>(::CreateIconIndirect(&info));break;case 5: ::DeleteObject(mono);break;
 "#,"return reinterpret_cast<HCURSOR>(result);"),
 ("bool DrawD2D(COLORREF fillColour, COLORREF strokeColour) noexcept",1,"DCRenderTarget target;D2D1_POINT_2F points[7]{};Geometry geometry;GeometrySink sink;BrushSolid fill,stroke;",r#"
 case 0:v.a=LoadD2D();break;
 case 1:{const auto properties=D2D1::RenderTargetProperties(D2D1_RENDER_TARGET_TYPE_DEFAULT,{DXGI_FORMAT_B8G8R8A8_UNORM,D2D1_ALPHA_MODE_PREMULTIPLIED});v.a=CreateDCRenderTarget(&properties,target);break;}
 case 2:v.a=static_cast<bool>(target);break;case 3:{const RECT rectangle{0,0,width,height};v.a=target->BindDC(bm.DC(),&rectangle);break;}
 case 4:target->BeginDraw();break;case 5:v.x=scale;break;case 6:points[v.a]={v.x,v.y};break;
 case 7:geometry=GeometryCreate();v.a=static_cast<bool>(geometry);break;case 8:sink=GeometrySinkCreate(geometry.Get());v.a=static_cast<bool>(sink);break;
 case 9:sink->BeginFigure(points[0],D2D1_FIGURE_BEGIN_FILLED);break;case 10:sink->AddLine(points[v.a]);break;case 11:sink->EndFigure(D2D1_FIGURE_END_CLOSED);break;case 12:v.a=sink->Close();break;
 case 13:fill=BrushSolidCreate(target.Get(),fillColour);v.a=static_cast<bool>(fill);break;case 14:target->FillGeometry(geometry.Get(),fill.Get());break;case 15:fill.Reset();break;
 case 16:stroke=BrushSolidCreate(target.Get(),strokeColour);v.a=static_cast<bool>(stroke);break;case 17:target->DrawGeometry(geometry.Get(),stroke.Get(),scale);break;case 18:stroke.Reset();break;case 19:v.a=target->EndDraw();break;
 "#,"return result!=0;"),
 ("void Draw(COLORREF fillColour, COLORREF strokeColour) noexcept",2,"POINT points[7]{};HPEN pen{},oldPen{};HBRUSH brush{},oldBrush{};",r#"
 case 0:
 #if defined(USE_D2D)
 v.a=DrawD2D(fillColour,strokeColour);
 #else
 v.a=0;
 #endif
 break;
 case 1:v.x=scale;break;case 2:points[v.a]={std::lround(v.x),std::lround(v.y)};break;
 case 3:v.a=std::lround(scale);break;case 4:{const LOGBRUSH parameters{BS_SOLID,strokeColour,0};pen=::ExtCreatePen(PS_GEOMETRIC|PS_ENDCAP_ROUND|PS_JOIN_MITER,static_cast<DWORD>(v.a),&parameters,0,nullptr);break;}
 case 5:pen=::CreatePen(PS_INSIDEFRAME,1,strokeColour);break;case 6:oldPen=SelectPen(bm.DC(),pen);break;
 case 7:brush=::CreateSolidBrush(fillColour);break;case 8:oldBrush=SelectBrush(bm.DC(),brush);break;case 9: ::Polygon(bm.DC(),points,7);break;
 case 10:SelectPen(bm.DC(),oldPen);break;case 11:SelectBrush(bm.DC(),oldBrush);break;case 12: ::DeleteObject(pen);break;case 13: ::DeleteObject(brush);break;case 14:break;
 case 15:v.a=width;break;case 16:v.a=height;break;case 17:v.a=reinterpret_cast<intptr_t>(pixels);break;case 18:pixels=reinterpret_cast<DWORD*>(v.a);break;
 "#,""),
 ("HCURSOR LoadReverseArrowCursor(UINT dpi) noexcept",3,"HKEY key{};std::optional<DWORD> value;int width=0,height=0;std::optional<CursorHelper> helper;COLORREF fill=0,stroke=0;",r#"
 case 0:v.a=::RegOpenKeyExW(HKEY_CURRENT_USER,L\"Control Panel\\\\Cursors\",0,KEY_QUERY_VALUE,&key);break;
 case 1:value=RegGetDWORD(key,L\"CursorBaseSize\");v.a=value.has_value();break;case 2:v.a=*value;break;case 3: ::RegCloseKey(key);break;
 case 4:width=::MulDiv(static_cast<int>(v.a),dpi,USER_DEFAULT_SCREEN_DPI);break;case 5:height=width;break;
 case 6:width=SystemMetricsForDpi(SM_CXCURSOR,dpi);break;case 7:height=SystemMetricsForDpi(SM_CYCURSOR,dpi);break;case 8:PLATFORM_ASSERT(width==height);break;
 case 9:helper.emplace(width,height);v.a=static_cast<bool>(*helper);break;case 10:fill=RGB(0xff,0xff,0xfe);stroke=RGB(0,0,1);break;
 case 11:v.a=::RegOpenKeyExW(HKEY_CURRENT_USER,L\"Software\\\\Microsoft\\\\Accessibility\",0,KEY_QUERY_VALUE,&key);break;
 case 12:value=RegGetDWORD(key,L\"CursorType\");v.a=value.has_value();break;case 13:v.a=*value;break;
 case 14:std::swap(fill,stroke);break;case 15:value=RegGetDWORD(key,L\"CursorColor\");v.a=value.has_value();break;case 16:fill=*value;break;case 17: ::RegCloseKey(key);break;
 case 18:helper->Draw(fill,stroke);break;case 19:v.a=reinterpret_cast<intptr_t>(helper->Create());break;
 "#,"return reinterpret_cast<HCURSOR>(result);"),
 ("void ChooseCursor(Window::Cursor curs) noexcept",4,"",r#"
 case 0:v.a=static_cast<int>(curs);break;case 1:{static const LPCTSTR identifiers[]={IDC_IBEAM,IDC_UPARROW,IDC_WAIT,IDC_SIZEWE,IDC_SIZENS,IDC_HAND,IDC_ARROW};ChooseCursor(identifiers[v.a]);break;}
 "#,""),
 ("void Platform::Assert(const char *c, const char *file, int line) noexcept",5,"char buffer[lengthDiagnostic]{};",r#"
 case 0:v.a=assertionPopUps;break;case 1:snprintf(buffer,std::size(buffer),\"Assertion [%s] failed at %s %d%s\",c,file,line,static_cast<bool>(v.a)?\"\":\"\\r\\n\");break;
 case 2:v.a=::MessageBoxA({},buffer,\"Assertion failure\",MB_ABORTRETRYIGNORE|MB_ICONHAND|MB_SETFOREGROUND|MB_TASKMODAL);break;
 case 3: ::DebugBreak();break;case 4:abort();break;case 5:Platform::DebugDisplay(buffer);break;
 "#,""),
 ]{
  let(start,end)=bounds(&source,signature);let old=source[start..end].to_owned();let operations=operations.replace("\\\"","\"").replace("\\\\\\\\","\\\\").replace("\\\\r\\\\n","\\r\\n");
  let body=format!("{signature}{{{locals}\nstd::exception_ptr error;auto native=[&](unsigned operation,NotexCursorValue&v){{switch(operation){{{operations}}}}};\nstruct Context{{decltype(native)&callback;std::exception_ptr&error;}}context{{native,error}};const auto invoke=+[](void*opaque,unsigned op,NotexCursorValue*v)noexcept{{auto&ctx=*static_cast<Context*>(opaque);try{{ctx.callback(op,*v);return true;}}catch(...){{ctx.error=std::current_exception();return false;}}}};const auto result=notex_windows_platform_cursor(&context,invoke,{kind});if(error)std::rethrow_exception(error);{result}}}");
  source.replace_range(start..end,&body);if kind>=3{reference.push_str(&old);reference.push('\n');methods.push_str(&body);methods.push('\n');fs::write(output.join(format!("notex_reference_windows_cursor_function_{kind}.inc")),&old).unwrap();fs::write(output.join(format!("notex_windows_cursor_function_{kind}.inc")),&body).unwrap();}
 }
 let start=source.find("class CursorHelper {").unwrap();let end=start+source[start..].find("\n};").unwrap()+3;
 fs::write(output.join("notex_windows_cursor_class.inc"),&source[start..end]).unwrap();
 fs::write(output.join("notex_reference_windows_cursor_functions.inc"),reference).unwrap();fs::write(output.join("notex_windows_cursor_functions.inc"),methods).unwrap();
 source.insert_str(0,"#include <exception>\n#include \"windows_platform_cursor_ffi.h\"\n");fs::write(path,source).unwrap();
}
