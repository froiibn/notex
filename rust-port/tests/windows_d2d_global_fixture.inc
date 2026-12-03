using namespace Scintilla::Internal;
D2D1_DRAW_TEXT_OPTIONS d2dDrawTextOptions=D2D1_DRAW_TEXT_OPTIONS_NONE;
HMODULE hDLLD2D{},hDLLD3D{},hDLLDWrite{};
PFN_D3D11_CREATE_DEVICE fnDCD{};
IDWriteFactory1*pIDWriteFactory=nullptr;ID2D1Factory1*pD2DFactory=nullptr;
namespace Platform{inline void DebugPrintf(const char*message,...)noexcept{D2DGlobalTrace::events.push_back(message[0]=='D'?80:81);}}
template<class T>T DLLFunction(HMODULE module,LPCSTR name)noexcept{if(!module)return nullptr;const FARPROC raw=NotexD2DHookGetProcAddress(module,name);T value{};static_assert(sizeof(value)==sizeof(raw));std::memcpy(&value,&raw,sizeof(value));return value;}
template<class T>void ReleaseUnknown(T*&value)noexcept{if(value)value->Release();value=nullptr;}
inline void ReleaseLibrary(HMODULE&module)noexcept{if(module)FreeLibrary(module);module=nullptr;}
void LoadD2DOnce()noexcept;
