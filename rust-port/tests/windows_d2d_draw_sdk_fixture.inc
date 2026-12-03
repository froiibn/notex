// Only the independent standalone executable needs these platform dependencies.
// Production/native integration links the actual platform and GDI implementations.
namespace Scintilla::Internal{
UINT DpiForWindow(WindowID)noexcept{return 96;}
UINT CodePageFromCharSet(CharacterSet,unsigned codePage)noexcept{return codePage;}
std::shared_ptr<Font>FontGDI_Allocate(const FontParameters&){return {};}
std::unique_ptr<Surface>SurfaceGDI_Allocate(){return {};}
void Platform::DebugPrintf(const char*,...)noexcept{}
}
