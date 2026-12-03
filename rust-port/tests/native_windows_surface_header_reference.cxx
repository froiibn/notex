#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <climits>
#include <exception>
#include <memory>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <vector>
#ifndef NOMINMAX
#define NOMINMAX
#endif
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include "ScintillaTypes.h"
#include "UniConversion.h"
namespace PortSurfaceHeader{
using namespace Scintilla;using namespace Scintilla::Internal;
extern "C" bool notex_windows_surface_header_predicate(unsigned,uintptr_t,uintptr_t)noexcept;
extern "C" bool notex_windows_text_wide(void*,int,int*,bool(*)(void*,unsigned,int*)noexcept)noexcept;
extern "C" void notex_windows_size_rect(int,int,int,int,int*)noexcept;
#include "notex_windows_var_buffer_adapter.inc"
#include "notex_windows_text_wide_adapter.inc"
#include "notex_windows_size_rect_adapter.inc"
static_assert(SizeOfRect(RECT{1,2,8,12}).cx==7);
}
namespace OriginalSurfaceHeader{
using namespace Scintilla;using namespace Scintilla::Internal;
#include "notex_reference_windows_var_buffer.inc"
#include "notex_reference_windows_text_wide.inc"
#include "notex_reference_windows_size_rect.inc"
}
namespace{
struct Trace{std::vector<std::tuple<int,int,int>>events;int constructors=0,fail=-1;};
thread_local Trace*trace=nullptr;
struct Item{int id;Item():id(++trace->constructors){trace->events.emplace_back(0,id,std::uncaught_exceptions());if(id==trace->fail)throw std::runtime_error("array item");}~Item()noexcept{trace->events.emplace_back(1,id,std::uncaught_exceptions());}};
template<bool Port,int Stack>std::vector<std::tuple<int,int,int>>Buffer(size_t length,int failure){Trace state;state.fail=failure;trace=&state;try{if constexpr(Port){PortSurfaceHeader::VarBuffer<Item,Stack>buffer(length);state.events.emplace_back(2,static_cast<int>(length),0);}else{OriginalSurfaceHeader::VarBuffer<Item,Stack>buffer(length);state.events.emplace_back(2,static_cast<int>(length),0);}}catch(const std::runtime_error&){state.events.emplace_back(3,0,0);}catch(const std::bad_alloc&){state.events.emplace_back(4,0,0);}return state.events;}
bool Buffers(){for(size_t length:{size_t(0),size_t(1),size_t(3),size_t(4),size_t(400),size_t(401),size_t(-1)})for(int failure=-1;failure<10;++failure){if(Buffer<true,3>(length,failure)!=Buffer<false,3>(length,failure)||Buffer<true,400>(length,failure)!=Buffer<false,400>(length,failure))return false;}return true;}
bool Text(){const std::vector<std::string>samples={"",std::string("A\0B",3),"plain",std::string("\xC3\xA9\xED\x95\x9C\xF0\x9F\x98\x80",9),std::string("\x82\xA0\x82\xA2",4),std::string("\xF0\xFF\x80",3),std::string(400,'X'),std::string(401,'Y'),std::string(2049,'Z')};for(const auto&text:samples)for(int page:{0,1252,932,949,65000,65001,66666}){SetLastError(9876);PortSurfaceHeader::TextWide a(text,page);const DWORD firstError=GetLastError();SetLastError(9876);OriginalSurfaceHeader::TextWide b(text,page);const DWORD lastError=GetLastError();if(a.tlen!=b.tlen||a.AsView()!=b.AsView()||firstError!=lastError)return false;}return true;}
bool Geometry(){for(LONG first:{LONG_MIN,LONG(-1),LONG(0),LONG(1),LONG_MAX})for(LONG second:{LONG_MIN,LONG(-1),LONG(0),LONG(1),LONG_MAX}){const volatile LONG value=first;const RECT rect{value,second,second,first};const auto a=PortSurfaceHeader::SizeOfRect(rect),b=OriginalSurfaceHeader::SizeOfRect(rect);if(a.cx!=b.cx||a.cy!=b.cy)return false;}for(uintptr_t first:{uintptr_t(0),uintptr_t(1),uintptr_t(-1)})for(uintptr_t second:{uintptr_t(0),uintptr_t(1),uintptr_t(-1)}){if(PortSurfaceHeader::notex_windows_surface_header_predicate(2,first,second)!=(first&&second))return false;}return true;}
}
extern "C" bool notex_compare_windows_surface_header_reference(){if(!Buffers()||!Text()||!Geometry())return false;std::puts("PASS original PlatWin VarBuffer generic construction/unwind, actual Windows text codecs/last-error, rectangle constexpr/runtime and bitmap validity");return true;}
