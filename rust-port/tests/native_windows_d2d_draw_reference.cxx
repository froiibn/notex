#ifndef NOMINMAX
#define NOMINMAX
#endif
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <windowsx.h>
#include <d2d1_1.h>
#include <d3d11_1.h>
#include <dwrite_1.h>
#include <wrl.h>
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>
#include "ScintillaTypes.h"
#include "Geometry.h"
#include "Platform.h"
#include "Debugging.h"
#include "UniConversion.h"
#include "SurfaceGDI.h"
using Microsoft::WRL::ComPtr;
#include "SurfaceD2D.h"
using namespace Scintilla;using namespace Scintilla::Internal;
namespace Scintilla::Internal{
bool NotexD2DOriginalLoadD2D()noexcept;
HRESULT NotexD2DOriginalCreateDCRenderTarget(const D2D1_RENDER_TARGET_PROPERTIES*,DCRenderTarget&)noexcept;
std::unique_ptr<Surface>NotexD2DOriginalFactory(Technology);
std::shared_ptr<Font>NotexD2DOriginalFont(const FontParameters&);
#ifdef NOTEX_D2D_DRAW_STANDALONE
bool NotexD2DPortLoadD2D()noexcept;
HRESULT NotexD2DPortCreateDCRenderTarget(const D2D1_RENDER_TARGET_PROPERTIES*,DCRenderTarget&)noexcept;
std::unique_ptr<Surface>NotexD2DPortFactory(Technology);
std::shared_ptr<Font>NotexD2DPortFont(const FontParameters&);
#else
inline bool NotexD2DPortLoadD2D()noexcept{return LoadD2D();}
inline HRESULT NotexD2DPortCreateDCRenderTarget(const D2D1_RENDER_TARGET_PROPERTIES*p,DCRenderTarget&rt)noexcept{return CreateDCRenderTarget(p,rt);}
inline std::unique_ptr<Surface>NotexD2DPortFactory(Technology technology){return Surface::Allocate(technology);}
inline std::shared_ptr<Font>NotexD2DPortFont(const FontParameters&fp){return Font::Allocate(fp);}
#endif
}
#ifdef NOTEX_D2D_DRAW_STANDALONE
#include "windows_d2d_draw_sdk_fixture.inc"
#endif
namespace{
struct Canvas{
 HDC dc=CreateCompatibleDC(nullptr);HBITMAP bitmap{},old{};DWORD*pixels{};DCRenderTarget target;std::unique_ptr<Surface>surface;
 explicit Canvas(bool port):surface(port?NotexD2DPortFactory(Technology::DirectWrite):NotexD2DOriginalFactory(Technology::DirectWrite)){
  BITMAPINFO info{};info.bmiHeader.biSize=sizeof(BITMAPINFOHEADER);info.bmiHeader.biWidth=96;info.bmiHeader.biHeight=-72;info.bmiHeader.biPlanes=1;info.bmiHeader.biBitCount=32;info.bmiHeader.biCompression=BI_RGB;
  void*bits=nullptr;bitmap=CreateDIBSection(dc,&info,DIB_RGB_COLORS,&bits,nullptr,0);pixels=static_cast<DWORD*>(bits);if(!dc||!bitmap||!pixels)throw std::runtime_error("D2D test DC allocation");old=SelectBitmap(dc,bitmap);
  const D2D1_RENDER_TARGET_PROPERTIES props=D2D1::RenderTargetProperties(D2D1_RENDER_TARGET_TYPE_DEFAULT,D2D1::PixelFormat(DXGI_FORMAT_B8G8R8A8_UNORM,D2D1_ALPHA_MODE_IGNORE),96,96);
  HRESULT hr=port?NotexD2DPortCreateDCRenderTarget(&props,target):NotexD2DOriginalCreateDCRenderTarget(&props,target);if(FAILED(hr))throw std::runtime_error("D2D DC render target unavailable");const RECT rect{0,0,96,72};if(FAILED(target->BindDC(dc,&rect)))throw std::runtime_error("D2D BindDC");surface->Init(target.Get(),nullptr);
 }
 ~Canvas(){surface.reset();target.Reset();SelectBitmap(dc,old);DeleteObject(bitmap);DeleteDC(dc);}
 void begin(){target->BeginDraw();target->SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);target->Clear(D2D1::ColorF(0.125f,0.25f,0.375f));}
 bool end(){const HRESULT hr=target->EndDraw();GdiFlush();return SUCCEEDED(hr);}
};
bool same(Canvas&a,Canvas&b,int kind,unsigned index){for(size_t i=0;i<96*72;i++)if(a.pixels[i]!=b.pixels[i]){std::fprintf(stderr,"D2D raster kind%d case%u pixel%zu original%08lx rust%08lx\n",kind,index,i,a.pixels[i],b.pixels[i]);return false;}return true;}
void draw(Surface&s,int kind,unsigned index){
 const double fraction=(index%4)*0.25-0.5;const PRectangle rc(4+fraction,5-fraction,12+(index%63)+fraction,13+(index%47)-fraction);const unsigned alpha[]={0,1,63,127,192,254,255};
 const ColourRGBA fill(31,172,225,alpha[index%7]),line=index%3?ColourRGBA(246,39,114,alpha[(index/7)%7]):fill;const FillStroke fs(fill,line,double(index%5)+0.5);const Stroke stroke(line,fs.stroke.width);
 const Point pts[]={Point(4.5+fraction,5.25),Point(27.75,38+fraction),Point(42.25,7.75),Point(63.5,44.25),Point(79.75,12.5)};
 switch(kind){case 0:s.LineDraw(pts[0],pts[2],stroke);break;case 1:s.PolyLine(pts,2+index%4,stroke);break;case 2:s.Polygon(pts,3+index%3,fs);break;case 3:s.RectangleDraw(rc,fs);break;case 4:s.RectangleFrame(rc,stroke);break;case 5:s.FillRectangle(rc,fill);break;case 6:s.FillRectangleAligned(rc,fill);break;case 8:s.RoundedRectangle(rc,fs);break;case 9:s.AlphaRectangle(rc,double(int(index%15)-3),fs);break;case 12:s.Ellipse(rc,fs);break;}
}
}
extern "C" int notex_compare_windows_d2d_draw_reference(){
 try{
  if(!NotexD2DOriginalLoadD2D()||!NotexD2DPortLoadD2D())return 1;
  Canvas original(false),port(true);
  size_t count=0;
  for(int kind:{0,1,2,3,4,5,6,8,9,12})for(unsigned index=0;index<196;index++){
   original.begin();port.begin();draw(*original.surface,kind,index);draw(*port.surface,kind,index);if(!original.end()||!port.end())return 2;if(!same(original,port,kind,index))return 3;count++;
  }
  std::printf("real Direct2D original/Rust: %zu exact bitmap rasters passed\n",count);return 0;
 }catch(const std::exception&e){std::fprintf(stderr,"D2D raster test: %s\n",e.what());return 4;}
}
