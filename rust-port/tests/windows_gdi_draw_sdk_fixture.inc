// Test-only Win32 bitmap ownership dependency, copied from pristine PlatWin.cxx.
// The drawing oracle and port share actual GDI calls, never mocked rasterization.
namespace Scintilla::Internal {
UINT DpiForWindow(WindowID) noexcept { return 96; }
namespace {
constexpr BITMAPV5HEADER GdiTestHeader(int width,int height) noexcept {
 BITMAPV5HEADER bi{};bi.bV5Size=sizeof(bi);bi.bV5Width=width;bi.bV5Height=height;
 bi.bV5Planes=1;bi.bV5BitCount=32;bi.bV5Compression=BI_BITFIELDS;
 bi.bV5RedMask=0x00ff0000;bi.bV5GreenMask=0x0000ff00;bi.bV5BlueMask=0x000000ff;bi.bV5AlphaMask=0xff000000;
 return bi;
}
}
GDIBitMap::~GDIBitMap()noexcept{Release();}
void GDIBitMap::Create(HDC base,int width,int height,DWORD**pixels)noexcept{
 Release();hdc=CreateCompatibleDC(base);if(!hdc)return;
 const auto bi=GdiTestHeader(width,height);void*image=nullptr;
 hbm=CreateDIBSection(hdc,reinterpret_cast<const BITMAPINFO*>(&bi),DIB_RGB_COLORS,&image,{},0);
 if(pixels)*pixels=static_cast<DWORD*>(image);if(!hbm)return;hbmOriginal=SelectBitmap(hdc,hbm);
}
void GDIBitMap::Release()noexcept{
 if(hbmOriginal)SelectBitmap(hdc,hbmOriginal);hbmOriginal={};
 if(hbm)DeleteObject(hbm);hbm={};if(hdc)DeleteDC(hdc);hdc={};
}
HBITMAP GDIBitMap::Extract()noexcept{HBITMAP ret=hbm;if(hbmOriginal){SelectBitmap(hdc,hbmOriginal);hbmOriginal={};}return ret;}
}
