// Real Win32 memory-DC differential. The original and port are separate TUs so
// their anonymous SurfaceGDI classes, SDK objects and RTTI remain independent.
#define NOMINMAX
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <windowsx.h>
#include <algorithm>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string_view>
#include <vector>
#include "ScintillaTypes.h"
#include "Geometry.h"
#include "Platform.h"
#include "UniConversion.h"
#include "PlatWin.h"
using namespace Scintilla;
using namespace Scintilla::Internal;
std::unique_ptr<Surface> NotexGDIOriginalFactory();
std::unique_ptr<Surface> NotexGDIPortFactory();
std::shared_ptr<Font> NotexGDIOriginalFont(const FontParameters&);
std::shared_ptr<Font> NotexGDIPortFont(const FontParameters&);
#ifdef NOTEX_GDI_DRAW_STANDALONE
#include "windows_gdi_draw_sdk_fixture.inc"
#else
#include "SurfaceGDI.h"
std::unique_ptr<Surface> NotexGDIPortFactory(){return SurfaceGDI_Allocate();}
std::shared_ptr<Font> NotexGDIPortFont(const FontParameters&fp){return FontGDI_Allocate(fp);}
#endif
namespace {
struct Canvas{
 HDC dc=CreateCompatibleDC(nullptr);HBITMAP bitmap{},old{};DWORD*pixels{};
 std::unique_ptr<Surface> surface;
 explicit Canvas(bool port):surface(port?NotexGDIPortFactory():NotexGDIOriginalFactory()){
  BITMAPINFO info{};info.bmiHeader.biSize=sizeof(BITMAPINFOHEADER);info.bmiHeader.biWidth=96;info.bmiHeader.biHeight=-72;info.bmiHeader.biPlanes=1;info.bmiHeader.biBitCount=32;info.bmiHeader.biCompression=BI_RGB;
  void*bits=nullptr;bitmap=CreateDIBSection(dc,&info,DIB_RGB_COLORS,&bits,nullptr,0);pixels=static_cast<DWORD*>(bits);
  if(!dc||!bitmap||!pixels)throw std::runtime_error("GDI test DC allocation");
  old=SelectBitmap(dc,bitmap);
  surface->Init(dc,nullptr);
 }
 ~Canvas(){surface.reset();SelectBitmap(dc,old);DeleteObject(bitmap);DeleteDC(dc);}
 void clear(unsigned seed){GdiFlush();for(size_t i=0;i<96*72;i++)pixels[i]=0xff000000|((unsigned(i)*977+seed*7789)&0xffffff);}
};
bool Same(Canvas&a,Canvas&b,int kind,unsigned index){
 GdiFlush();for(size_t i=0;i<96*72;i++)if(a.pixels[i]!=b.pixels[i]){
  std::fprintf(stderr,"GDI pixels kind=%d case=%u pixel=%zu original=%08lx rust=%08lx\n",kind,index,i,a.pixels[i],b.pixels[i]);return false;
 }return true;
}
void Draw(Surface&s,int kind,unsigned index,Surface&pattern){
 const double fraction=(index%4)*0.25-0.5;
 const PRectangle rc(4+fraction,5-fraction,12+(index%63)+fraction,13+(index%47)-fraction);
 const unsigned alpha[]={0,1,63,127,192,254,255};
 const ColourRGBA fill(31,172,225,alpha[index%7]),line(246,39,114,alpha[(index/7)%7]);
 const FillStroke fs(fill,line,double(index%5)+0.5);const Stroke stroke(line,fs.stroke.width);
 const Point pts[]={Point(4.5+fraction,5.25),Point(27.75,38+fraction),Point(42.25,7.75),Point(63.5,44.25),Point(79.75,12.5)};
 switch(kind){
 case 0:s.LineDraw(pts[0],pts[2],stroke);break;
 case 1:s.PolyLine(pts,index%6,stroke);break;
 case 2:s.Polygon(pts,index%6,fs);break;
 case 3:s.RectangleDraw(rc,fs);break;
 case 4:s.RectangleFrame(rc,stroke);break;
 case 5:s.FillRectangle(rc,fill);break;
 case 6:s.FillRectangleAligned(rc,fill);break;
 case 7:s.FillRectangle(rc,(index%2)?pattern:s);break;
 case 8:s.RoundedRectangle(rc,fs);break;
 case 9:s.AlphaRectangle(rc,double(int(index%15)-3),fs);break;
 case 10:{const std::vector<ColourStop>stops{{0,fill},{0.375,line},{1,ColourRGBA(27,240,40,alpha[(index/3)%7])}};s.GradientRectangle(rc,stops,Surface::GradientOptions(index%3));break;}
 case 11:{const int width=1+index%19,height=1+(index/3)%17;std::vector<unsigned char>pixels(width*height*4);for(size_t i=0;i<pixels.size();i++)pixels[i]=static_cast<unsigned char>(i*73+index);s.DrawRGBAImage(rc,width,height,pixels.data());break;}
 case 12:s.Ellipse(rc,fs);break;
 case 13:s.Stadium(rc,fs,static_cast<Surface::Ends>(index%4));break;
 case 14:s.Copy(rc,Point(0,0),pattern);break;
 }
}
}
extern "C" int notex_compare_windows_gdi_draw_reference(){
 try{
  Canvas original(false),port(true);unsigned count=0;
  auto patternOriginal=original.surface->AllocatePixMap(19,17);auto patternPort=port.surface->AllocatePixMap(19,17);
  for(Surface*p:{patternOriginal.get(),patternPort.get()}){p->FillRectangle(PRectangle(0,0,19,17),ColourRGBA(72,192,11));p->FillRectangle(PRectangle(2,2,8,10),ColourRGBA(123,6,219));}
  for(int kind=0;kind<15;kind++)for(unsigned index=0;index<196;index++){
   original.clear(index);port.clear(index);Draw(*original.surface,kind,index,*patternOriginal);Draw(*port.surface,kind,index,*patternPort);
   if(!Same(original,port,kind,index))return 1;
   count++;
  }
  // Degenerate alpha/gradient/image rectangles must preserve the original SDK
  // failure behavior and avoid writes outside the destination bitmap.
  for(const PRectangle rc:{PRectangle(10,10,10,20),PRectangle(20,20,10,10),PRectangle(10,10,11,11),PRectangle(-4,-3,8,9)}){
   for(int kind:{9,10,11}){original.clear(4);port.clear(4);
    for(Surface*s:{original.surface.get(),port.surface.get()}){
     if(kind==9)s->AlphaRectangle(rc,8,FillStroke(ColourRGBA(12,41,217,127),ColourRGBA(231,77,3,192)));
     if(kind==10)s->GradientRectangle(rc,{{0,ColourRGBA(255,3,7,128)},{1,ColourRGBA(2,91,210,255)}},Surface::GradientOptions::topToBottom);
     if(kind==11){const unsigned char pixel[]={255,5,13,127};s->DrawRGBAImage(rc,1,1,pixel);}
    }if(!Same(original,port,kind,999))return 2;count++;
   }
  }
  // Both unrelated anonymous native types must retain their failed RTTI paths.
  original.clear(7);port.clear(7);original.surface->FillRectangle(PRectangle(1,2,30,40),*patternPort);port.surface->FillRectangle(PRectangle(1,2,30,40),*patternOriginal);
  if(!Same(original,port,7,1000))return 3;
  for(Surface*s:{original.surface.get(),port.surface.get()}){bool threw=false;try{s->Copy(PRectangle(0,0,10,10),Point(),s==original.surface.get()?*patternPort:*patternOriginal);}catch(const std::bad_cast&){threw=true;}if(!threw)return 4;}
  // Exercise the integrated Rust font and text passes with genuine GDI metrics.
  for(int cp:{0,1252,65001})for(int italic:{0,1})for(double size:{9.0,12.5,18.0}){
   FontParameters fp("Consolas",size,FontWeight::Normal,italic!=0,FontQuality::QualityNonAntialiased,Technology::Default,CharacterSet::Ansi,"en-us",FontStretch::Normal);
   auto fa=NotexGDIOriginalFont(fp),fb=NotexGDIPortFont(fp);original.surface->SetMode(SurfaceMode(cp,false));port.surface->SetMode(SurfaceMode(cp,false));
   std::string_view text=cp==65001?"Hello \xED\x95\x9C\xEA\xB8\x80 \xF0\x9F\x98\x80":"Hello Notex 123";
   std::vector<double>a(text.size()),b(text.size());original.surface->MeasureWidths(fa.get(),text,a.data());port.surface->MeasureWidths(fb.get(),text,b.data());
   if(a!=b||original.surface->WidthText(fa.get(),text)!=port.surface->WidthText(fb.get(),text)||original.surface->Ascent(fa.get())!=port.surface->Ascent(fb.get())||original.surface->Descent(fa.get())!=port.surface->Descent(fb.get())||original.surface->Height(fa.get())!=port.surface->Height(fb.get())||original.surface->InternalLeading(fa.get())!=port.surface->InternalLeading(fb.get())||original.surface->AverageCharWidth(fa.get())!=port.surface->AverageCharWidth(fb.get()))return 5;
   for(int draw=0;draw<6;draw++){
    original.clear(27);port.clear(27);const PRectangle rc(3.5,4.25,89.5,44.25);const ColourRGBA fore(225,230,233),back(24,34,44);
    for(auto pair:{std::pair<Surface*,Font*>(original.surface.get(),fa.get()),std::pair<Surface*,Font*>(port.surface.get(),fb.get())})switch(draw){
     case 0:pair.first->DrawTextNoClip(rc,pair.second,26,text,fore,back);break;case 1:pair.first->DrawTextClipped(rc,pair.second,26,text,fore,back);break;case 2:pair.first->DrawTextTransparent(rc,pair.second,26,text,fore);break;
     case 3:pair.first->DrawTextNoClipUTF8(rc,pair.second,26,text,fore,back);break;case 4:pair.first->DrawTextClippedUTF8(rc,pair.second,26,text,fore,back);break;case 5:pair.first->DrawTextTransparentUTF8(rc,pair.second,26,text,fore);break;
    }if(!Same(original,port,20+draw,count))return 6;
   }count++;
  }
  std::printf("real GDI original/Rust: %u drawing/font cases + 108 text rasters + RTTI paths passed\n",count);return 0;
 }catch(const std::exception&e){std::fprintf(stderr,"GDI differential: %s\n",e.what());return 7;}
}

