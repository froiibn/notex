// Keep the drawing oracle's anonymous native classes and quote-included
// PlatWin.h pristine, independently of generated product headers.
#define FontGDI_Allocate NotexOriginalFontAllocate
#define SurfaceGDI_Allocate NotexOriginalSurfaceAllocate
#include "../../scintilla/win32/SurfaceGDI.cxx"
std::unique_ptr<Surface> NotexGDIOriginalFactory(){return NotexOriginalSurfaceAllocate();}
std::shared_ptr<Font> NotexGDIOriginalFont(const FontParameters&fp){return NotexOriginalFontAllocate(fp);}
