#include <algorithm>
#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>
#ifndef NOMINMAX
#define NOMINMAX
#endif
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <windowsx.h>
#include "ScintillaTypes.h"
#include "Debugging.h"
#include "Geometry.h"
#include "Platform.h"
#include "UniConversion.h"
namespace GdiTrace{
struct Event{int op;ptrdiff_t a,b,c,d;bool operator==(const Event&o)const{return op==o.op&&a==o.a&&b==o.b&&c==o.c&&d==o.d;}};
struct Trace{std::vector<Event>events;int fail=-1;intptr_t next=100;int technology=DT_RASDISPLAY;};
thread_local Trace*active=nullptr;
void Hit(int op,ptrdiff_t a=0,ptrdiff_t b=0,ptrdiff_t c=0,ptrdiff_t d=0){active->events.push_back({op,a,b,c,d});}
bool Fail(){return active->fail==static_cast<int>(active->events.size());}
template<typename T>T Handle(){return Fail()?nullptr:reinterpret_cast<T>(++active->next);}
}
HDC FakeCreateDC(HDC compatible){GdiTrace::Hit(0,reinterpret_cast<ptrdiff_t>(compatible));return GdiTrace::Handle<HDC>();}
HBITMAP FakeCreateBitmap(HDC compatible,int width,int height){GdiTrace::Hit(1,reinterpret_cast<ptrdiff_t>(compatible),width,height);return GdiTrace::Handle<HBITMAP>();}
HGDIOBJ FakeSelect(HDC dc,HGDIOBJ object){GdiTrace::Hit(2,reinterpret_cast<ptrdiff_t>(dc),reinterpret_cast<ptrdiff_t>(object));return GdiTrace::Handle<HGDIOBJ>();}
BOOL FakeDelete(HGDIOBJ object){GdiTrace::Hit(3,reinterpret_cast<ptrdiff_t>(object));return !GdiTrace::Fail();}
BOOL FakeDeleteDC(HDC dc){GdiTrace::Hit(4,reinterpret_cast<ptrdiff_t>(dc));return !GdiTrace::Fail();}
UINT FakeTextAlign(HDC dc,UINT alignment){GdiTrace::Hit(5,reinterpret_cast<ptrdiff_t>(dc),alignment);return GdiTrace::Fail()?GDI_ERROR:TA_BASELINE;}
int FakeCaps(HDC dc,int kind){GdiTrace::Hit(6,reinterpret_cast<ptrdiff_t>(dc),kind);return GdiTrace::Fail()?0:kind==TECHNOLOGY?GdiTrace::active->technology:192;}
HPEN FakeExtPen(DWORD style,DWORD width,const LOGBRUSH*brush,DWORD count,const DWORD*){GdiTrace::Hit(7,style,width,brush->lbColor,count);return GdiTrace::Handle<HPEN>();}
HPEN FakePen(int style,int width,COLORREF colour){GdiTrace::Hit(8,style,width,colour);return GdiTrace::Handle<HPEN>();}
HBRUSH FakeBrush(COLORREF colour){GdiTrace::Hit(9,colour);return GdiTrace::Handle<HBRUSH>();}
int FakeGetObject(HANDLE font,int size,void*output){GdiTrace::Hit(10,reinterpret_cast<ptrdiff_t>(font),size);if(GdiTrace::Fail())return 0;LOGFONTW value{};value.lfHeight=-17;value.lfWeight=550;value.lfCharSet=129;std::memcpy(output,&value,sizeof(value));return sizeof(value);}
HFONT FakeCreateFont(const LOGFONTW*font){GdiTrace::Hit(11,font->lfHeight,font->lfWeight,font->lfCharSet);return GdiTrace::Handle<HFONT>();}
#define CreateCompatibleDC FakeCreateDC
#define CreateCompatibleBitmap FakeCreateBitmap
#define SelectObject FakeSelect
#define DeleteObject FakeDelete
#define DeleteDC FakeDeleteDC
#define SetTextAlign FakeTextAlign
#define GetDeviceCaps FakeCaps
#define ExtCreatePen FakeExtPen
#define CreatePen FakePen
#define CreateSolidBrush FakeBrush
#define GetObjectW FakeGetObject
#define CreateFontIndirectW FakeCreateFont
namespace PortGDIState{
#include "windows_gdi_state_fixture.inc"
#include "../engine/windows_gdi_state_ffi.inc"
#include "notex_windows_gdi_state_methods.inc"
#include "notex_windows_gdi_quality_adapter.inc"
#include "notex_windows_gdi_log_font_adapter.inc"
static_assert(Win32MapFontQuality(FontQuality::QualityLcdOptimized)==CLEARTYPE_QUALITY);
}
namespace OriginalGDIState{
#include "windows_gdi_state_fixture.inc"
#include "notex_reference_windows_gdi_state.inc"
#include "notex_reference_windows_gdi_quality.inc"
#include "notex_reference_windows_gdi_log_font.inc"
}
namespace PortGDIFontCopy{
using Scintilla::Internal::Font;
extern "C" bool notex_windows_gdi_font_copy(void*,bool(*)(void*,unsigned,ptrdiff_t*)noexcept)noexcept;
struct FontWin:Font{virtual HFONT HFont()const noexcept=0;};
struct FontGDI:FontWin{HFONT hfont=reinterpret_cast<HFONT>(77);
#include "notex_windows_gdi_font_copy_adapter.inc"
};
}
namespace OriginalGDIFontCopy{
using Scintilla::Internal::Font;
struct FontWin:Font{virtual HFONT HFont()const noexcept=0;};
struct FontGDI:FontWin{HFONT hfont=reinterpret_cast<HFONT>(77);
#include "notex_reference_windows_gdi_font_copy.inc"
};
}
#undef CreateCompatibleDC
#undef CreateCompatibleBitmap
#undef SelectObject
#undef DeleteObject
#undef DeleteDC
#undef SetTextAlign
#undef GetDeviceCaps
#undef ExtCreatePen
#undef CreatePen
#undef CreateSolidBrush
#undef GetObjectW
#undef CreateFontIndirectW
namespace{
template<typename S>void Configure(S&s,int mask){s.hdc=reinterpret_cast<HDC>(1);s.hdcOwned=mask&1;s.pen=mask&2?reinterpret_cast<HPEN>(20):nullptr;s.penOld=mask&4?reinterpret_cast<HPEN>(21):nullptr;s.brush=mask&8?reinterpret_cast<HBRUSH>(30):nullptr;s.brushOld=mask&16?reinterpret_cast<HBRUSH>(31):nullptr;s.fontOld=mask&32?reinterpret_cast<HFONT>(41):nullptr;s.bitmap=mask&64?reinterpret_cast<HBITMAP>(50):nullptr;s.bitmapOld=mask&128?reinterpret_cast<HBITMAP>(51):nullptr;}
template<typename S,typename F>int Run(S&s,F&font,int kind,double width){switch(kind){case 0:{S temporary(reinterpret_cast<HDC>(1),33,77,Scintilla::Internal::SurfaceMode(65001,true),192);s.mode=temporary.mode;s.logPixelsY=temporary.logPixelsY;s.hdc=temporary.hdc;s.hdcOwned=temporary.hdcOwned;s.bitmap=temporary.bitmap;s.bitmapOld=temporary.bitmapOld;break;}case 1:s.Clear();break;case 2:return s.SupportsFeature(static_cast<Scintilla::Supports>(static_cast<int>(width)));case 3:return s.Initialised();case 4:s.Init(reinterpret_cast<void*>(2));break;case 5:s.Init(reinterpret_cast<void*>(3),reinterpret_cast<void*>(2));break;case 6:s.PenColour(Scintilla::Internal::ColourRGBA(static_cast<int>(0x80123456)),width);break;case 7:s.BrushColour(Scintilla::Internal::ColourRGBA(static_cast<int>(0x80abcdef)));break;case 8:s.SetFont(&font);break;case 9:return s.PixelDivisions();}return 0;}
template<typename A,typename B>bool Same(const A&a,const B&b){return a.hdc==b.hdc&&a.hdcOwned==b.hdcOwned&&a.pen==b.pen&&a.penOld==b.penOld&&a.brush==b.brush&&a.brushOld==b.brushOld&&a.fontOld==b.fontOld&&a.bitmap==b.bitmap&&a.bitmapOld==b.bitmapOld&&a.logPixelsY==b.logPixelsY&&a.mode.codePage==b.mode.codePage&&a.mode.bidiR2L==b.mode.bidiR2L;}
bool States(){for(int kind=0;kind<10;++kind)for(int mask=0;mask<256;++mask)for(double width:{-3.0,0.0,0.25,1.0,1.01,2.5,4.0,7.0})for(int tech:{DT_RASDISPLAY,DT_RASPRINTER}){PortGDIState::SurfaceGDI a;OriginalGDIState::SurfaceGDI b;Configure(a,mask);Configure(b,mask);PortGDIState::FontGDI af;OriginalGDIState::FontGDI bf;GdiTrace::Trace x,y;x.technology=y.technology=tech;GdiTrace::active=&x;const auto first=Run(a,af,kind,width);GdiTrace::active=&y;const auto last=Run(b,bf,kind,width);if(first!=last||x.events!=y.events||!Same(a,b)){std::fprintf(stderr,"GDI statecase%d/%d/%g/%d\n",kind,mask,width,tech);return false;}}return true;}
bool APIFailures(){for(int kind=0;kind<10;++kind)for(int failure=-1;failure<32;++failure){PortGDIState::SurfaceGDI a;OriginalGDIState::SurfaceGDI b;Configure(a,255);Configure(b,255);PortGDIState::FontGDI af;OriginalGDIState::FontGDI bf;GdiTrace::Trace x,y;x.fail=y.fail=failure;GdiTrace::active=&x;const auto first=Run(a,af,kind,2.5);GdiTrace::active=&y;const auto last=Run(b,bf,kind,2.5);if(first!=last||x.events!=y.events||!Same(a,b))return false;}PortGDIState::SurfaceGDI a;OriginalGDIState::SurfaceGDI b;Scintilla::Internal::Font wrong;bool at=false,bt=false;try{a.SetFont(&wrong);}catch(const std::runtime_error&){at=true;}try{b.SetFont(&wrong);}catch(const std::runtime_error&){bt=true;}return at&&bt;}
bool Fonts(){for(unsigned quality=0;quality<256;++quality)for(int character:{-1,0,1,129,255,256})for(double size:{-17.5,-0.5,0.0,0.5,8.1,12.5,37.4}){LOGFONTW a{},b{};PortGDIState::SetLogFont(a,"Consolas",static_cast<Scintilla::CharacterSet>(character),size,Scintilla::FontWeight::SemiBold,true,static_cast<Scintilla::FontQuality>(quality));OriginalGDIState::SetLogFont(b,"Consolas",static_cast<Scintilla::CharacterSet>(character),size,Scintilla::FontWeight::SemiBold,true,static_cast<Scintilla::FontQuality>(quality));if(std::memcmp(&a,&b,sizeof(a))||PortGDIState::Win32MapFontQuality(static_cast<Scintilla::FontQuality>(quality))!=OriginalGDIState::Win32MapFontQuality(static_cast<Scintilla::FontQuality>(quality)))return false;}
 for(int failure=-1;failure<4;++failure){GdiTrace::Trace x,y;x.fail=y.fail=failure;PortGDIFontCopy::FontGDI a;OriginalGDIFontCopy::FontGDI b;GdiTrace::active=&x;const auto first=a.HFont();GdiTrace::active=&y;const auto last=b.HFont();if(first!=last||x.events!=y.events)return false;}return true;}
}
extern "C" bool notex_compare_windows_gdi_state_reference(){if(!States()||!APIFailures()||!Fonts())return false;std::puts("PASS original GDI complete resource state/API failures, DC/DPI branches, pen/brush/font selection, LOGFONT quality and font cloning");return true;}
