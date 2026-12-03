#define NOMINMAX
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <windowsx.h>
#include <d2d1_1.h>
#include <wrl.h>
#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <iterator>
#include <optional>
#include <vector>
#include "windows_platform_cursor_ffi.h"
namespace NotexCursorReference {
using Microsoft::WRL::ComPtr;
using DCRenderTarget=ComPtr<ID2D1DCRenderTarget>;
using Geometry=ComPtr<ID2D1PathGeometry>;
using GeometrySink=ComPtr<ID2D1GeometrySink>;
using BrushSolid=ComPtr<ID2D1SolidColorBrush>;
thread_local unsigned flags=0;
thread_local bool recording=false;
thread_local std::vector<unsigned>events;
void Hit(unsigned event){if(recording)events.push_back(event);}
ComPtr<ID2D1Factory>factory;
bool LoadD2D()noexcept{Hit(0);if(flags&1)return false;if(!factory){using CreateFactory=HRESULT(WINAPI*)(D2D1_FACTORY_TYPE,REFIID,const D2D1_FACTORY_OPTIONS*,void**);static const HMODULE module=LoadLibraryW(L"d2d1.dll");const FARPROC address=GetProcAddress(module,"D2D1CreateFactory");CreateFactory create=nullptr;static_assert(sizeof(create)==sizeof(address));std::memcpy(&create,&address,sizeof(create));if(!create||FAILED(create(D2D1_FACTORY_TYPE_SINGLE_THREADED,__uuidof(ID2D1Factory),nullptr,reinterpret_cast<void**>(factory.GetAddressOf()))))return false;}return true;}
HRESULT CreateDCRenderTarget(const D2D1_RENDER_TARGET_PROPERTIES*properties,DCRenderTarget&target)noexcept{Hit(1);if(flags&8)return E_FAIL;return factory->CreateDCRenderTarget(properties,target.GetAddressOf());}
Geometry GeometryCreate()noexcept{Hit(2);Geometry geometry;if(!(flags&16))factory->CreatePathGeometry(geometry.GetAddressOf());return geometry;}
GeometrySink GeometrySinkCreate(ID2D1PathGeometry*geometry)noexcept{Hit(3);GeometrySink sink;if(!(flags&32))geometry->Open(sink.GetAddressOf());return sink;}
BrushSolid BrushSolidCreate(ID2D1RenderTarget*target,COLORREF colour)noexcept{Hit(4);BrushSolid brush;const bool fill=colour==RGB(0xff,0xff,0xfe);if(!(flags&(fill?64:128)))target->CreateSolidColorBrush(D2D1::ColorF(float(GetRValue(colour))/255.f,float(GetGValue(colour))/255.f,float(GetBValue(colour))/255.f),brush.GetAddressOf());return brush;}
class GDIBitMap {
 HDC dc{};HBITMAP bitmap{},old{};
public:
 ~GDIBitMap(){if(old)SelectBitmap(dc,old);if(bitmap)DeleteObject(bitmap);if(dc)DeleteDC(dc);}
 void Create(HDC,int width,int height,DWORD**pixels){dc=CreateCompatibleDC(nullptr);BITMAPV5HEADER header{};header.bV5Size=sizeof(header);header.bV5Width=width;header.bV5Height=-height;header.bV5Planes=1;header.bV5BitCount=32;header.bV5Compression=BI_BITFIELDS;header.bV5RedMask=0xff0000;header.bV5GreenMask=0xff00;header.bV5BlueMask=0xff;header.bV5AlphaMask=0xff000000;void*image=nullptr;bitmap=CreateDIBSection(dc,reinterpret_cast<BITMAPINFO*>(&header),DIB_RGB_COLORS,&image,nullptr,0);if(pixels)*pixels=static_cast<DWORD*>(image);if(bitmap)old=SelectBitmap(dc,bitmap);}
 explicit operator bool()const{return dc&&bitmap;}HDC DC()const{return dc;}HBITMAP Extract(){if(old){SelectBitmap(dc,old);old=nullptr;}return bitmap;}
};
HBITMAP Mask(int width,int height,UINT planes,UINT bits,const void*data){Hit(5);return(flags&2)?nullptr: ::CreateBitmap(width,height,planes,bits,data);}
HCURSOR Icon(PICONINFO info){Hit(6);return(flags&4)?nullptr:static_cast<HCURSOR>(::CreateIconIndirect(info));}
}
#define CreateBitmap NotexCursorReference::Mask
#define CreateIconIndirect NotexCursorReference::Icon
#define USE_D2D 1
namespace NotexCursorReference {
namespace Original{
#include "notex_reference_windows_cursor_class.inc"
}
namespace Port{
#include "notex_windows_cursor_class.inc"
}
}
#undef CreateBitmap
#undef CreateIconIndirect
#undef USE_D2D
namespace NotexCursorReference {
std::vector<uint32_t>Snapshot(HCURSOR cursor){
 if(!cursor)return {};
 ICONINFO icon{};
 if(!GetIconInfo(cursor,&icon))return {0xbad};
 BITMAP bitmap{};
 GetObject(icon.hbmColor,sizeof(bitmap),&bitmap);
 std::vector<uint32_t>result{uint32_t(icon.fIcon),icon.xHotspot,icon.yHotspot,uint32_t(bitmap.bmWidth),uint32_t(bitmap.bmHeight)};
 BITMAPINFO info{};info.bmiHeader.biSize=sizeof(BITMAPINFOHEADER);info.bmiHeader.biWidth=bitmap.bmWidth;info.bmiHeader.biHeight=-bitmap.bmHeight;info.bmiHeader.biPlanes=1;info.bmiHeader.biBitCount=32;info.bmiHeader.biCompression=BI_RGB;result.resize(5+size_t(bitmap.bmWidth)*bitmap.bmHeight);HDC dc=CreateCompatibleDC(nullptr);GetDIBits(dc,icon.hbmColor,0,bitmap.bmHeight,result.data()+5,&info,DIB_RGB_COLORS);DeleteDC(dc);DeleteObject(icon.hbmColor);DeleteObject(icon.hbmMask);return result;
}
template<class Cursor>std::vector<uint32_t>Run(int width,int height,bool direct){Cursor helper(width,height);if(!helper)return {0xbad};if(direct){const bool result=helper.DrawD2D(RGB(0xff,0xff,0xfe),RGB(0,0,1));auto cursor=helper.Create();auto pixels=Snapshot(cursor);if(cursor)DestroyCursor(cursor);pixels.push_back(result);return pixels;}helper.Draw(RGB(0xff,0xff,0xfe),RGB(0,0,1));auto cursor=helper.Create();auto pixels=Snapshot(cursor);if(cursor)DestroyCursor(cursor);return pixels;}
bool Compare(){
 size_t count=0;for(unsigned failures=0;failures<256;++failures)for(int size:{16,24,32,48,64,96,128})for(bool direct:{false,true}){
 flags=failures;events.clear();recording=true;auto original=Run<Original::CursorHelper>(size,size,direct);const auto first=events;events.clear();auto port=Run<Port::CursorHelper>(size,size,direct);recording=false;++count;if(original!=port||first!=events){std::fprintf(stderr,"Cursor raster/lifetime mismatch flags=%u size=%d direct=%d pixels=%zu/%zu\n",flags,size,direct,original.size(),port.size());return false;}}
 std::printf("PASS Windows cursor %zu original real-GDI/D2D pixels, hotspot and injected factory failures\n",count);return true;
}
}
extern "C" bool notex_compare_windows_platform_cursor_reference(){try{return NotexCursorReference::Compare();}catch(...){return false;}}
