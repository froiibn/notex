#define NOMINMAX
#include <windows.h>
#include <richedit.h>
#include <imm.h>
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <tuple>
#include <vector>
#include "../../scintilla/include/ScintillaTypes.h"
#include "../../scintilla/include/ScintillaMessages.h"
namespace NotexWindowsInputTablesFixtureState {std::string code="949";bool valid=true;std::vector<std::tuple<int,uint64_t,int>> events;}
HKL NotexWindowsInputTablesGetKeyboardLayout(DWORD id){NotexWindowsInputTablesFixtureState::events.emplace_back(0,id,0);return reinterpret_cast<HKL>(0x12340412);}
int NotexWindowsInputTablesGetLocaleInfoA(LCID locale,LCTYPE type,LPSTR out,int capacity){using namespace NotexWindowsInputTablesFixtureState;events.emplace_back(1,static_cast<uint64_t>(locale)<<32|type,capacity);if(!valid||code.size()+1>static_cast<size_t>(capacity))return 0;memcpy(out,code.c_str(),code.size()+1);return static_cast<int>(code.size()+1);}
#define GetKeyboardLayout NotexWindowsInputTablesGetKeyboardLayout
#define GetLocaleInfoA NotexWindowsInputTablesGetLocaleInfoA
namespace NotexWindowsInputTablesFixture {
using namespace Scintilla;
constexpr int codePageWindowsLatin=1252,cp949=949,cp1361=1361,IndicatorInput=32,IndicatorTarget=33,IndicatorConverted=34,IndicatorUnknown=35;
constexpr bool IsControl(int ch)noexcept{return (ch>=0&&ch<=31)||ch==127;}
namespace Original {struct ScintillaWin{static bool KoreanIME()noexcept;};int InputCodePage()noexcept;
#include "notex_reference_windows_input_tables.inc"
}
namespace Port {struct ScintillaWin{static bool KoreanIME()noexcept;};int InputCodePage()noexcept;
#include "notex_windows_input_tables_adapter.inc"
}
extern "C" bool notex_compare_windows_input_tables_reference(){size_t cases=0;
	for(int set=-5;set<4096;++set)for(UINT page:{UINT(0),UINT(1),UINT(932),UINT(936),UINT(949),UINT(65001),UINT(0xffffffff)}){if(Original::CodePageFromCharSet(static_cast<CharacterSet>(set),page)!=Port::CodePageFromCharSet(static_cast<CharacterSet>(set),page))return false;++cases;}
	for(unsigned int value=0;value<65536;++value){if(Original::SciMessageFromEM(value)!=Port::SciMessageFromEM(value)||Original::IsVisualCharacter(static_cast<wchar_t>(value))!=Port::IsVisualCharacter(static_cast<wchar_t>(value)))return false;++cases;}
	for(unsigned int message:{0xffffffffu,0x80000000u,0x100000u})if(Original::SciMessageFromEM(message)!=Port::SciMessageFromEM(message))return false;
	uint32_t random=13;for(size_t length=0;length<=512;++length){std::vector<BYTE> attributes(length);for(auto &attribute:attributes){random=random*1664525+1013904223;attribute=static_cast<BYTE>(random>>24);}if(Original::MapImeIndicators(attributes)!=Port::MapImeIndicators(attributes))return false;++cases;}
	for(int attribute=0;attribute<256;++attribute){const std::vector<BYTE> data(5,static_cast<BYTE>(attribute));if(Original::MapImeIndicators(data)!=Port::MapImeIndicators(data))return false;++cases;}
	for(const std::string code:{"949","1361","65001","1252","0","932"," 949","-1","garbage","1234567890"})for(bool valid:{false,true}){using namespace NotexWindowsInputTablesFixtureState;NotexWindowsInputTablesFixtureState::code=code;NotexWindowsInputTablesFixtureState::valid=valid;events.clear();const int a=Original::InputCodePage();const bool ka=Original::ScintillaWin::KoreanIME();const auto first=events;events.clear();const int b=Port::InputCodePage();const bool kb=Port::ScintillaWin::KoreanIME();if(a!=b||ka!=kb||first!=events)return false;++cases;}
	std::printf("Windows charset/message/IME tables original differential passed: %zu cases\n",cases);return true;
}
}
