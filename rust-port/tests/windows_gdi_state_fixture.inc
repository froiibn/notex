using namespace Scintilla;using namespace Scintilla::Internal;
struct FontGDI:Font{HFONT hfont=reinterpret_cast<HFONT>(77);};
struct SurfaceGDI{
 SurfaceMode mode;HDC hdc{};bool hdcOwned=false;HPEN pen{},penOld{};HBRUSH brush{},brushOld{};HFONT fontOld{};HBITMAP bitmap{},bitmapOld{};int logPixelsY=96;
 SurfaceGDI()=default;SurfaceGDI(HDC hdcCompatible,int width,int height,SurfaceMode mode_,int logPixelsY_)noexcept;
 void Clear()noexcept;void Release()noexcept{Clear();}int SupportsFeature(Supports feature)noexcept;bool Initialised();void Init(WindowID wid);void Init(SurfaceID sid,WindowID wid);void PenColour(ColourRGBA fore,XYPOSITION widthStroke)noexcept;void BrushColour(ColourRGBA back)noexcept;void SetFont(const Font*font_);int PixelDivisions();
};
#include "notex_reference_windows_gdi_supports.inc"
inline UINT DpiForWindow(WindowID window)noexcept{GdiTrace::Hit(30,reinterpret_cast<ptrdiff_t>(window));return GdiTrace::Fail()?0:144;}
