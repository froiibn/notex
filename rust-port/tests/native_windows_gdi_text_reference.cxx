#include <algorithm>
#include <array>
#include <climits>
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
#include <tuple>
#include <type_traits>
#include <utility>
#include <vector>
#ifndef NOMINMAX
#define NOMINMAX
#endif
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include "ScintillaTypes.h"
#include "Geometry.h"
#include "Platform.h"
#include "UniConversion.h"
namespace GdiTextAPI{
struct Interface{virtual~Interface()=default;virtual void Hit(int,ptrdiff_t,ptrdiff_t,ptrdiff_t,std::string)=0;virtual int Fit(int)=0;virtual bool Success()=0;virtual void FitPointers(int*,SIZE*)=0;virtual void Background(int)=0;};
thread_local Interface*active=nullptr;
}
BOOL FakeExtentExW(HDC,const wchar_t*text,int length,int maximum,int*fit,int*positions,SIZE*size){GdiTextAPI::active->Hit(10,length,maximum,0,{});for(int i=0;i<length;++i)positions[i]=(i+1)*9;*fit=GdiTextAPI::active->Fit(length);*size=SIZE{length*9,13};GdiTextAPI::active->FitPointers(fit,size);return GdiTextAPI::active->Success();}
BOOL FakeExtentExA(HDC,const char*text,int length,int maximum,int*fit,int*positions,SIZE*size){GdiTextAPI::active->Hit(11,length,maximum,0,std::string(text,std::max(length,0)));for(int i=0;i<length;++i)positions[i]=(i+1)*5;*fit=GdiTextAPI::active->Fit(length);*size=SIZE{length*5,13};GdiTextAPI::active->FitPointers(fit,size);return GdiTextAPI::active->Success();}
BOOL FakeExtentW(HDC,const wchar_t*,int length,SIZE*size){GdiTextAPI::active->Hit(12,length,0,0,{});*size=SIZE{length*9,13};GdiTextAPI::active->FitPointers(nullptr,size);return GdiTextAPI::active->Success();}
BOOL FakeExtentA(HDC,const char*text,int length,SIZE*size){GdiTextAPI::active->Hit(13,length,0,0,std::string(text,std::max(length,0)));*size=SIZE{length*5,13};GdiTextAPI::active->FitPointers(nullptr,size);return GdiTextAPI::active->Success();}
BOOL FakeTextW(HDC,int x,int y,UINT options,const RECT*rect,const wchar_t*,UINT length,const INT*){GdiTextAPI::active->Hit(14,x,y,options,std::to_string(rect->left)+":"+std::to_string(length));return GdiTextAPI::active->Success();}
BOOL FakeTextA(HDC,int x,int y,UINT options,const RECT*rect,const char*text,UINT length,const INT*){GdiTextAPI::active->Hit(15,x,y,options,std::string(text,length));return GdiTextAPI::active->Success();}
COLORREF FakeTextColor(HDC,COLORREF colour){GdiTextAPI::active->Hit(16,colour,0,0,{});return colour;}COLORREF FakeBkColor(HDC,COLORREF colour){GdiTextAPI::active->Hit(17,colour,0,0,{});return colour;}
int FakeBkMode(HDC,int mode){GdiTextAPI::active->Hit(18,mode,0,0,{});GdiTextAPI::active->Background(mode);return OPAQUE;}
BOOL FakeMetrics(HDC,TEXTMETRIC*metrics){GdiTextAPI::active->Hit(19,0,0,0,{});*metrics=TEXTMETRIC{};metrics->tmAscent=11;metrics->tmDescent=3;metrics->tmInternalLeading=2;metrics->tmHeight=14;metrics->tmAveCharWidth=7;return GdiTextAPI::active->Success();}
int FakeSave(HDC){GdiTextAPI::active->Hit(20,0,0,0,{});return 1;}int FakeClip(HDC,int left,int top,int right,int bottom){GdiTextAPI::active->Hit(21,left,top,right,std::to_string(bottom));return SIMPLEREGION;}BOOL FakeRestore(HDC,int value){GdiTextAPI::active->Hit(22,value,0,0,{});return TRUE;}
int FakeMulDiv(int value,int numerator,int denominator){GdiTextAPI::active->Hit(23,value,numerator,denominator,{});return ::MulDiv(value,numerator,denominator);}
#define GetTextExtentExPointW FakeExtentExW
#define GetTextExtentExPointA FakeExtentExA
#define GetTextExtentPoint32W FakeExtentW
#define GetTextExtentPoint32A FakeExtentA
#define ExtTextOutW FakeTextW
#define ExtTextOutA FakeTextA
#define SetTextColor FakeTextColor
#define SetBkColor FakeBkColor
#define SetBkMode FakeBkMode
#undef GetTextMetrics
#define GetTextMetrics FakeMetrics
#define SaveDC FakeSave
#define IntersectClipRect FakeClip
#define RestoreDC FakeRestore
#define MulDiv FakeMulDiv
namespace PortGDIText{
#include "windows_gdi_text_fixture.inc"
#include "../engine/windows_gdi_text_ffi.inc"
#include "notex_windows_gdi_text_methods.inc"
#include "notex_windows_gdi_layout_adapter.inc"
}
namespace OriginalGDIText{
#include "windows_gdi_text_fixture.inc"
#include "notex_reference_windows_gdi_text.inc"
}
#undef GetTextExtentExPointW
#undef GetTextExtentExPointA
#undef GetTextExtentPoint32W
#undef GetTextExtentPoint32A
#undef ExtTextOutW
#undef ExtTextOutA
#undef SetTextColor
#undef SetBkColor
#undef SetBkMode
#undef GetTextMetrics
#undef SaveDC
#undef IntersectClipRect
#undef RestoreDC
#undef MulDiv
namespace{
template<typename S>struct API:GdiTextAPI::Interface{S&surface;explicit API(S&s):surface(s){}void Hit(int op,ptrdiff_t a,ptrdiff_t b,ptrdiff_t c,std::string text)override{surface.trace.Hit(op,a,b,c,std::move(text));}int Fit(int length)override{return surface.trace.fitLimit<0?length:std::min(length,surface.trace.fitLimit);}bool Success()override{return surface.trace.sdkSuccess;}void FitPointers(int*fit,SIZE*size)override{surface.trace.lastFit=fit;surface.trace.lastSize=size;}void Background(int mode)override{surface.trace.bkMode=mode;}};
template<typename S>double Run(S&s,int kind,std::string_view text,std::vector<double>&positions){using namespace Scintilla::Internal;API<S>api(s);GdiTextAPI::active=&api;const Font*font=nullptr;const PRectangle rect(1.25,2.5,250.75,40.5);const ColourRGBA fore(static_cast<int>(0x80123456)),back(static_cast<int>(0x40abcdef));switch(kind){case 0:s.DrawTextCommon(rect,font,17.75,text,6);break;case 1:s.DrawTextNoClip(rect,font,17.75,text,fore,back);break;case 2:s.DrawTextClipped(rect,font,17.75,text,fore,back);break;case 3:s.DrawTextTransparent(rect,font,17.75,text,fore);break;case 4:s.MeasureWidths(font,text,positions.data());break;case 5:return s.WidthText(font,text);case 6:s.DrawTextCommonUTF8(rect,font,17.75,text,6);break;case 7:s.DrawTextNoClipUTF8(rect,font,17.75,text,fore,back);break;case 8:s.DrawTextClippedUTF8(rect,font,17.75,text,fore,back);break;case 9:s.DrawTextTransparentUTF8(rect,font,17.75,text,fore);break;case 10:s.MeasureWidthsUTF8(font,text,positions.data());break;case 11:return s.WidthTextUTF8(font,text);case 12:return s.Ascent(font);case 13:return s.Descent(font);case 14:return s.InternalLeading(font);case 15:return s.Height(font);case 16:return s.AverageCharWidth(font);case 17:s.SetClip(rect);break;case 18:s.PopClip();break;case 19:s.FlushCachedState();break;case 20:return s.DeviceHeightFont(13);}return 0;}
template<typename A,typename B>bool Same(A&a,B&b){if(a.trace.events!=b.trace.events){std::fprintf(stderr,"GDI text trace size%zu/%zu\n",a.trace.events.size(),b.trace.events.size());for(size_t i=0;i<std::min(a.trace.events.size(),b.trace.events.size());++i)if(a.trace.events[i]!=b.trace.events[i]){std::fprintf(stderr,"GDI text event%zu op%d/%d\n",i,std::get<0>(a.trace.events[i]),std::get<0>(b.trace.events[i]));break;}return false;}return a.pen==b.pen&&a.brush==b.brush&&a.trace.bkMode==b.trace.bkMode;}
std::vector<std::string>Samples(){return{""," ","   ","text",std::string("A\0B",3),std::string("\xC3\xA9",2),std::string("\xED\x95\x9C\xEA\xB8\x80",6),std::string("A\xF0\x9F\x98\x80Z",6),std::string(401,'x'),std::string(65536,'y')};}
bool Policies(){const auto samples=Samples();for(int kind=0;kind<21;++kind)for(const auto&text:samples)for(int page:{0,1252,932,65001})for(int fit:{-1,0,1,2})for(bool success:{false,true}){if(text.size()>1000&&(kind==4||kind==10))continue;PortGDIText::SurfaceGDI a;OriginalGDIText::SurfaceGDI b;a.mode.codePage=b.mode.codePage=page;a.trace.fitLimit=b.trace.fitLimit=fit;a.trace.sdkSuccess=b.trace.sdkSuccess=success;std::vector<double>x(text.size()+2,77),y(text.size()+2,77);PortGDIText::activeTrace=&a.trace;const auto first=Run(a,kind,text,x);OriginalGDIText::activeTrace=&b.trace;const auto last=Run(b,kind,text,y);if(first!=last||x!=y||!Same(a,b)){std::fprintf(stderr,"GDI textcase%d/%zu/%d/%d/%d\n",kind,text.size(),page,fit,success);return false;}}return true;}
bool Failures(){for(int kind=0;kind<21;++kind)for(int failure=-1;failure<28;++failure)for(bool wrong:{false,true}){const std::string text="A\xF0\x9F\x98\x80Z";PortGDIText::SurfaceGDI a;OriginalGDIText::SurfaceGDI b;a.trace.fail=b.trace.fail=failure;a.trace.wrongFont=b.trace.wrongFont=wrong;std::vector<double>x(text.size()+2,77),y(text.size()+2,77);bool at=false,bt=false;double first=0,last=0;PortGDIText::activeTrace=&a.trace;try{first=Run(a,kind,text,x);}catch(const std::runtime_error&){at=true;}OriginalGDIText::activeTrace=&b.trace;try{last=Run(b,kind,text,y);}catch(const std::runtime_error&){bt=true;}if(at!=bt||(!at&&first!=last)||x!=y||!Same(a,b)){std::fprintf(stderr,"GDI textfail%d/%d/%d\n",kind,failure,wrong);return false;}}return true;}
template<typename Trace>void ScopeMutation(Trace*trace){if(!trace->events.empty()&&std::get<0>(trace->events.back())==1){if(trace->lastFit)*trace->lastFit=std::min(*trace->lastFit,1);if(trace->lastSize)trace->lastSize->cx=123;trace->mutate=nullptr;}}
bool ScopesAndMalformed(){for(int kind:{4,5,10,11}){const std::string text="ABC";PortGDIText::SurfaceGDI a;OriginalGDIText::SurfaceGDI b;a.trace.mutate=ScopeMutation<PortGDIText::Trace>;b.trace.mutate=ScopeMutation<OriginalGDIText::Trace>;std::vector<double>x(5,77),y(5,77);PortGDIText::activeTrace=&a.trace;const auto first=Run(a,kind,text,x);OriginalGDIText::activeTrace=&b.trace;const auto last=Run(b,kind,text,y);if(first!=last||x!=y||!Same(a,b))return false;}for(const auto&text:{std::string("\xF0",1),std::string("\xF0\x9F",2),std::string("\xF0 \x80\x80",4)})for(int kind:{4,10}){PortGDIText::SurfaceGDI surface;std::vector<double>positions(text.size()+2,77);PortGDIText::activeTrace=&surface.trace;Run(surface,kind,text,positions);for(size_t i=0;i<text.size();++i)if(!std::isfinite(positions[i]))return false;if(positions[text.size()]!=77||positions[text.size()+1]!=77)return false;}return true;}
}
extern "C" bool notex_compare_windows_gdi_text_reference(){if(!Policies()||!Failures()||!ScopesAndMalformed())return false;std::puts("PASS original GDI text/UTF8/partial-fit/transparent/metrics/clip policies and native temporary scopes; malformed UTF8 guarded separately");return true;}
