#define NOMINMAX
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <vector>
#include "ScintillaTypes.h"
#include "Geometry.h"
#include "Platform.h"
#include "Debugging.h"

namespace original{
#include "windows_d2d_state_fixture.inc"
constexpr Supports SupportsD2D[]={Supports::LineDrawsFinal,Supports::FractionalStrokeWidth,Supports::TranslucentStroke,Supports::PixelModification,Supports::ThreadSafeMeasureWidths};
#include "notex_reference_windows_d2d_state.inc"
}
namespace port{
#define NOTEX_D2D_POLICY_PORT
#include "windows_d2d_state_fixture.inc"
#undef NOTEX_D2D_POLICY_PORT
#include "windows_d2d_state_ffi.inc"
#include "notex_windows_d2d_quality_adapter.inc"
#include "notex_windows_d2d_state_methods.inc"
}
template<class S>std::vector<double>snapshot(const S&s){return {double(bool(s.pRenderTarget)),double(bool(s.pBitmapRenderTarget)),double(s.clipsActive),double(bool(s.pBrush)),double(static_cast<unsigned>(s.fontQuality)),double(s.logPixelsY),double(s.deviceScaleFactor),double(s.mode.codePage),double(s.mode.bidiR2L)};}
extern "C" int notex_compare_windows_d2d_state_reference(){
 using namespace Scintilla;using namespace Scintilla::Internal;
 size_t count=0;
 for(unsigned flags=0;flags<256;flags++)for(int operation=0;operation<15;operation++)for(unsigned fail=0;fail<8;fail++){
  if(operation==8&&!(flags&1))continue;
  original::SurfaceD2D a;port::SurfaceD2D b;original::ID2D1RenderTarget ta;port::ID2D1RenderTarget tb;original::ID2D1SolidColorBrush ba;port::ID2D1SolidColorBrush bb;
  original::TestRenderingParams ra{1},ca{2};port::TestRenderingParams rb{1},cb{2};
  if(flags&1){a.pRenderTarget=&ta;b.pRenderTarget=&tb;}if(flags&2){a.pBitmapRenderTarget=&ta;b.pBitmapRenderTarget=&tb;}
  a.clipsActive=b.clipsActive=int((flags>>2)&3);if(flags&16){a.pBrush=&ba;b.pBrush=&bb;}
  a.fontQuality=b.fontQuality=static_cast<FontQuality>(flags%7);a.logPixelsY=b.logPixelsY=192;a.deviceScaleFactor=b.deviceScaleFactor=3;
  if(flags&32){a.renderingParams=std::make_shared<original::RenderingParams>();b.renderingParams=std::make_shared<port::RenderingParams>();if(flags&64){a.renderingParams->defaultRenderingParams=&ra;b.renderingParams->defaultRenderingParams=&rb;}if(flags&128){a.renderingParams->customRenderingParams=&ca;b.renderingParams->customRenderingParams=&cb;}}
  original::D2DTrace::events.clear();port::D2DTrace::events.clear();original::D2DTrace::failures=port::D2DTrace::failures=fail;
  original::D2DTrace::clips=&a.clipsActive;port::D2DTrace::clips=&b.clipsActive;original::D2DTrace::mutation=port::D2DTrace::mutation=fail&1;
  intptr_t ar=0,br=0;const auto run=[&](auto&s,auto&target)->intptr_t{switch(operation){
   case 0:return 0;
   case 1:s.Clear();break;case 2:s.SetScale(reinterpret_cast<WindowID>(31));break;case 3:return s.SupportsFeature(static_cast<Supports>(int(flags%11)-2));case 4:return s.Initialised();case 5:s.Init(reinterpret_cast<WindowID>(31));break;case 6:s.Init(&target,reinterpret_cast<WindowID>(31));break;case 7:s.D2DPenColourAlpha(ColourRGBA(13,231,71,flags));break;case 8:s.SetFontQuality(static_cast<FontQuality>(flags%8));break;case 9:s.SetDeviceScaleFactor(&target);break;case 10:return s.PixelDivisions();case 11:return s.DeviceHeightFont(int(flags)-80);case 12:s.SetClip(PRectangle(-1.25,2.5,35.75,44.25));break;case 13:s.PopClip();break;case 14:s.FlushDrawing();break;
  }return 0;};
  if(operation==0){original::SurfaceD2D aa(&ta,int(flags)-20,17,SurfaceMode(65001,true),144);port::SurfaceD2D bb(&tb,int(flags)-20,17,SurfaceMode(65001,true),144);if(snapshot(aa)!=snapshot(bb))return 1;}else{ar=run(a,ta);br=run(b,tb);if(ar!=br||snapshot(a)!=snapshot(b)){std::fprintf(stderr,"D2D state flags%u op%d fail%u\n",flags,operation,fail);return 2;}}
  if(original::D2DTrace::events!=port::D2DTrace::events){std::fprintf(stderr,"D2D SDK order flags%u op%d fail%u\n",flags,operation,fail);return 3;}count++;
 }
 static_assert(port::DWriteMapFontQuality(FontQuality::QualityAntialiased)==port::D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
 for(unsigned quality=0;quality<65536;quality++)if(original::DWriteMapFontQuality(static_cast<FontQuality>(quality))!=int(port::DWriteMapFontQuality(static_cast<FontQuality>(quality))))return 4;
 const int defaults[]={0,15,96,1};for(unsigned slot=0;slot<4;slot++)if(port::notex_windows_d2d_default(slot)!=defaults[slot])return 5;
 std::printf("D2D state original/Rust: %zu SDK failure/reentry + 65536 quality cases passed\n",count);return 0;
}


