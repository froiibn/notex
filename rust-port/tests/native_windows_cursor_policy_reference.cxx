#define NOMINMAX
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <iterator>
#include <optional>
#include <string>
#include <vector>
#include "windows_platform_cursor_ffi.h"
namespace NotexCursorPolicyReference {
struct Environment{unsigned flags=0;DWORD base=0,type=0,colour=0;int button=5;bool popup=true,mutate=false;std::vector<int64_t>trace;};
thread_local Environment*current=nullptr;
void Hit(int64_t v){current->trace.push_back(v);}
LSTATUS Open(HKEY,LPCWSTR path,DWORD options,REGSAM access,PHKEY key){const bool cursor=path[0]==L'C';Hit(cursor?1:2);Hit(options);Hit(access);Hit(std::wstring(path)==(cursor?L"Control Panel\\Cursors":L"Software\\Microsoft\\Accessibility"));*key=reinterpret_cast<HKEY>(cursor?31:37);return(current->flags&(cursor?1:2))?ERROR_ACCESS_DENIED:ERROR_SUCCESS;}
LSTATUS Close(HKEY key){Hit(3);Hit(reinterpret_cast<intptr_t>(key));return ERROR_SUCCESS;}
std::optional<DWORD>RegGetDWORD(HKEY key,LPCWSTR name)noexcept{Hit(4);Hit(reinterpret_cast<intptr_t>(key));const bool base=std::wstring(name)==L"CursorBaseSize",type=std::wstring(name)==L"CursorType";Hit(base?0:type?1:2);if(current->flags&(base?4:type?8:16))return {};return base?current->base:type?current->type:current->colour;}
int SystemMetricsForDpi(int index,UINT dpi)noexcept{Hit(5);Hit(index);Hit(dpi);return MulDiv(32,dpi,96);}
void Assert(bool okay){Hit(6);Hit(okay);}
class CursorHelper{int width,height;public:CursorHelper(int w,int h):width(w),height(h){Hit(7);Hit(w);Hit(h);}~CursorHelper(){Hit(8);}explicit operator bool()const{Hit(9);return !(current->flags&32);}void Draw(COLORREF fill,COLORREF stroke){Hit(10);Hit(fill);Hit(stroke);}HCURSOR Create(){Hit(11);return reinterpret_cast<HCURSOR>(uintptr_t(0x1234));}};
struct Window{enum class Cursor{invalid,text,arrow,up,wait,horizontal,vertical,reverseArrow,hand};};
void ChooseCursor(LPCTSTR resource)noexcept{Hit(12);Hit(reinterpret_cast<uintptr_t>(resource));}
void Break(){Hit(13);}void Abort(){Hit(14);}
int Message(HWND,LPCSTR text,LPCSTR title,UINT flags){Hit(15);Hit(std::string(title)=="Assertion failure");Hit(flags);for(const char*at=text;*at;++at)Hit(static_cast<unsigned char>(*at));return current->button;}
constexpr size_t lengthDiagnostic=2000;
#define NOTEX_POLICY_PLATFORM struct Platform{static void Assert(const char*,const char*,int)noexcept;static void DebugDisplay(const char*text)noexcept{Hit(16);for(const char*at=text;*at;++at)Hit(static_cast<unsigned char>(*at));}}
}
#define RegOpenKeyExW NotexCursorPolicyReference::Open
#define RegCloseKey NotexCursorPolicyReference::Close
#define PLATFORM_ASSERT(value) NotexCursorPolicyReference::Assert(value)
#define DebugBreak NotexCursorPolicyReference::Break
#define MessageBoxA NotexCursorPolicyReference::Message
#define abort NotexCursorPolicyReference::Abort
namespace NotexCursorPolicyReference {
namespace Original{NOTEX_POLICY_PLATFORM;bool assertionPopUps=true;using NotexCursorPolicyReference::ChooseCursor;
#include "notex_reference_windows_cursor_function_3.inc"
#include "notex_reference_windows_cursor_function_4.inc"
#include "notex_reference_windows_cursor_function_5.inc"
}
namespace Port{NOTEX_POLICY_PLATFORM;bool assertionPopUps=true;using NotexCursorPolicyReference::ChooseCursor;
#include "notex_windows_cursor_function_3.inc"
#include "notex_windows_cursor_function_4.inc"
#include "notex_windows_cursor_function_5.inc"
}
bool Compare(){size_t count=0;
 for(unsigned flags=0;flags<64;++flags)for(DWORD base:{0ul,15ul,16ul,32ul,48ul,255ul,256ul,512ul,0xfffffffful})for(DWORD type:{0ul,1ul,2ul,3ul,4ul,5ul,6ul,7ul})for(UINT dpi:{96u,144u,192u}){Environment a,b;a.flags=b.flags=flags;a.base=b.base=base;a.type=b.type=type;a.colour=b.colour=0x123456;current=&a;const auto ar=Original::LoadReverseArrowCursor(dpi);current=&b;const auto br=Port::LoadReverseArrowCursor(dpi);++count;if(ar!=br||a.trace!=b.trace){std::fprintf(stderr,"Reverse cursor policy flags=%u base=%lu type=%lu dpi=%u\n",flags,base,type,dpi);return false;}}
 for(int cursor=-8;cursor<24;++cursor){Environment a,b;current=&a;Original::ChooseCursor(static_cast<Window::Cursor>(cursor));current=&b;Port::ChooseCursor(static_cast<Window::Cursor>(cursor));++count;if(a.trace!=b.trace)return false;}
 for(bool popup:{false,true})for(int button:{0,1,3,4,5,9}){Environment a,b;a.button=b.button=button;Original::assertionPopUps=Port::assertionPopUps=popup;current=&a;Original::Platform::Assert("value == 7","file.cxx",123);current=&b;Port::Platform::Assert("value == 7","file.cxx",123);++count;if(a.trace!=b.trace)return false;}
 std::printf("PASS Windows cursor registry/selection/assertion %zu original control traces\n",count);return true;}
}
extern "C" bool notex_compare_windows_cursor_policy_reference(){try{return NotexCursorPolicyReference::Compare();}catch(...){return false;}}
