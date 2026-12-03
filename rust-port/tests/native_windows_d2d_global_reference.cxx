#define notex_compare_windows_d2d_draw_reference notex_d2d_global_setup_reference
#include "native_windows_d2d_draw_reference.cxx"
#undef notex_compare_windows_d2d_draw_reference
namespace Scintilla::Internal{
HRESULT NotexD2DOriginalCreateD3D(D3D11Device&)noexcept;
BrushSolid NotexD2DOriginalBrushSolidCreate(ID2D1RenderTarget*,COLORREF)noexcept;
Geometry NotexD2DOriginalGeometryCreate()noexcept;
GeometrySink NotexD2DOriginalGeometrySinkCreate(ID2D1PathGeometry*)noexcept;
StrokeStyle NotexD2DOriginalStrokeStyleCreate(const D2D1_STROKE_STYLE_PROPERTIES&)noexcept;
TextLayout NotexD2DOriginalLayoutCreate(std::wstring_view,IDWriteTextFormat*,FLOAT,FLOAT)noexcept;
extern IDWriteFactory1*NotexD2DOriginalpIDWriteFactory;
#ifdef NOTEX_D2D_DRAW_STANDALONE
HRESULT NotexD2DPortCreateD3D(D3D11Device&)noexcept;
BrushSolid NotexD2DPortBrushSolidCreate(ID2D1RenderTarget*,COLORREF)noexcept;
Geometry NotexD2DPortGeometryCreate()noexcept;
GeometrySink NotexD2DPortGeometrySinkCreate(ID2D1PathGeometry*)noexcept;
StrokeStyle NotexD2DPortStrokeStyleCreate(const D2D1_STROKE_STYLE_PROPERTIES&)noexcept;
TextLayout NotexD2DPortLayoutCreate(std::wstring_view,IDWriteTextFormat*,FLOAT,FLOAT)noexcept;
extern IDWriteFactory1*NotexD2DPortpIDWriteFactory;
#else
inline HRESULT NotexD2DPortCreateD3D(D3D11Device&device)noexcept{return CreateD3D(device);}
inline BrushSolid NotexD2DPortBrushSolidCreate(ID2D1RenderTarget*rt,COLORREF co)noexcept{return BrushSolidCreate(rt,co);}
inline Geometry NotexD2DPortGeometryCreate()noexcept{return GeometryCreate();}
inline GeometrySink NotexD2DPortGeometrySinkCreate(ID2D1PathGeometry*p)noexcept{return GeometrySinkCreate(p);}
inline StrokeStyle NotexD2DPortStrokeStyleCreate(const D2D1_STROKE_STYLE_PROPERTIES&p)noexcept{return StrokeStyleCreate(p);}
inline TextLayout NotexD2DPortLayoutCreate(std::wstring_view text,IDWriteTextFormat*format,FLOAT width,FLOAT height)noexcept{return LayoutCreate(text,format,width,height);}
#define NotexD2DPortpIDWriteFactory pIDWriteFactory
#endif
}
extern "C" int notex_compare_windows_d2d_global_reference(){
 try{
  if(!NotexD2DOriginalLoadD2D()||!NotexD2DPortLoadD2D())return 1;
  Canvas a(false),b(true);
  size_t count=0;
  for(unsigned colour=0;colour<256;colour++){const COLORREF value=colour*0x00010203;auto ba=NotexD2DOriginalBrushSolidCreate(a.target.Get(),value),bb=NotexD2DPortBrushSolidCreate(b.target.Get(),value);if(bool(ba)!=bool(bb)||!ba)return 2;const auto ca=ba->GetColor(),cb=bb->GetColor();if(ca.r!=cb.r||ca.g!=cb.g||ca.b!=cb.b||ca.a!=cb.a)return 3;count++;}
  for(int invalid:{0,1,2}){D2D1_STROKE_STYLE_PROPERTIES p{};p.startCap=invalid==1?static_cast<D2D1_CAP_STYLE>(99):D2D1_CAP_STYLE_ROUND;p.miterLimit=invalid==2?-1.0f:4.0f;auto sa=NotexD2DOriginalStrokeStyleCreate(p),sb=NotexD2DPortStrokeStyleCreate(p);if(bool(sa)!=bool(sb))return 4;count++;}
  auto ga=NotexD2DOriginalGeometryCreate(),gb=NotexD2DPortGeometryCreate();if(!ga||!gb)return 5;auto sa=NotexD2DOriginalGeometrySinkCreate(ga.Get()),sb=NotexD2DPortGeometrySinkCreate(gb.Get());if(!sa||!sb)return 6;sa->Close();sb->Close();auto fa=NotexD2DOriginalGeometrySinkCreate(ga.Get()),fb=NotexD2DPortGeometrySinkCreate(gb.Get());if(bool(fa)!=bool(fb))return 7;
  ComPtr<IDWriteTextFormat>ta,tb;NotexD2DOriginalpIDWriteFactory->CreateTextFormat(L"Consolas",nullptr,DWRITE_FONT_WEIGHT_NORMAL,DWRITE_FONT_STYLE_NORMAL,DWRITE_FONT_STRETCH_NORMAL,12,L"en-us",ta.GetAddressOf());NotexD2DPortpIDWriteFactory->CreateTextFormat(L"Consolas",nullptr,DWRITE_FONT_WEIGHT_NORMAL,DWRITE_FONT_STYLE_NORMAL,DWRITE_FONT_STRETCH_NORMAL,12,L"en-us",tb.GetAddressOf());
  for(bool format:{false,true})for(float width:{-1.0f,0.0f,100.0f})for(float height:{-1.0f,0.0f,100.0f}){auto la=NotexD2DOriginalLayoutCreate(L"Hello",format?ta.Get():nullptr,width,height),lb=NotexD2DPortLayoutCreate(L"Hello",format?tb.Get():nullptr,width,height);if(bool(la)!=bool(lb))return 8;if(la){DWRITE_TEXT_METRICS ma{},mb{};if(la->GetMetrics(&ma)!=lb->GetMetrics(&mb)||ma.width!=mb.width||ma.height!=mb.height)return 9;}count++;}
  D3D11Device da,db;const HRESULT ha=NotexD2DOriginalCreateD3D(da),hb=NotexD2DPortCreateD3D(db);if(ha!=hb||bool(da)!=bool(db))return 10;if(da&&da->GetFeatureLevel()!=db->GetFeatureLevel())return 11;
  if(!NotexD2DOriginalLoadD2D()||!NotexD2DPortLoadD2D())return 12;
  std::printf("real Direct2D global original/Rust: %zu factory/failure cases + D3D device/load-once passed\n",count);return 0;
 }catch(const std::exception&e){std::fprintf(stderr,"D2D global test: %s\n",e.what());return 13;}
}
