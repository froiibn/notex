#define NOMINMAX
#include <windows.h>
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <functional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <utility>
#include <vector>
namespace NotexWindowsCodecFixtureState{std::function<void(int,int,size_t)> event;int flags=0;}
int NotexWindowsCodecMap(LCID locale,DWORD flags,LPCWSTR source,int length,LPWSTR out,int capacity){using namespace NotexWindowsCodecFixtureState;event(out?5:4,static_cast<int>(flags),length);if(NotexWindowsCodecFixtureState::flags&1)return 0;if(!out&&(NotexWindowsCodecFixtureState::flags&2))return -1;return ::LCMapStringW(locale,flags,source,length,out,capacity);}
#define LCMapStringW NotexWindowsCodecMap
namespace NotexWindowsCodecFixture{
constexpr int CpUtf8=65001;
int MultiByteLenFromWideChar(UINT page,std::wstring_view in){using namespace NotexWindowsCodecFixtureState;event(0,page,in.size());if(flags&1)return 0;if(flags&2)return -1;return ::WideCharToMultiByte(page,0,in.data(),static_cast<int>(in.size()),nullptr,0,nullptr,nullptr);}
int MultiByteFromWideChar(UINT page,std::wstring_view in,char *out,ptrdiff_t cap){NotexWindowsCodecFixtureState::event(1,page,in.size());return ::WideCharToMultiByte(page,0,in.data(),static_cast<int>(in.size()),out,static_cast<int>(cap),nullptr,nullptr);}
int WideCharLenFromMultiByte(UINT page,std::string_view in){using namespace NotexWindowsCodecFixtureState;event(2,page,in.size());if(flags&1)return 0;if(flags&2)return -1;return ::MultiByteToWideChar(page,0,in.data(),static_cast<int>(in.size()),nullptr,0);}
int WideCharFromMultiByte(UINT page,std::string_view in,wchar_t *out,ptrdiff_t cap){NotexWindowsCodecFixtureState::event(3,page,in.size());return ::MultiByteToWideChar(page,0,in.data(),static_cast<int>(in.size()),out,static_cast<int>(cap));}
enum class CaseConversion{fold,upper,lower};std::string CaseConvertString(const std::string &s,CaseConversion c){NotexWindowsCodecFixtureState::event(6,static_cast<int>(c),s.size());return std::string(c==CaseConversion::upper?"UP:":"LOW:")+s;}
struct Base{enum class CaseMapping{same,upper,lower};mutable int page=1252;bool unicode=false;bool IsUnicodeMode()const{NotexWindowsCodecFixtureState::event(7,0,0);return unicode;}UINT CodePageOfDocument()const{NotexWindowsCodecFixtureState::event(8,0,0);return page;}};
#define DECLARE_CODEC struct ScintillaWin:Base{std::string UTF8FromEncoded(std::string_view)const;std::string EncodedFromUTF8(std::string_view)const;std::string CaseMapString(const std::string &,CaseMapping);};
namespace Original{DECLARE_CODEC
#include "notex_reference_windows_codec.inc"
}
namespace Port{DECLARE_CODEC
#include "notex_windows_codec_adapter.inc"
}
struct Result{std::vector<std::tuple<int,int,size_t>> events;std::string narrow,error;std::wstring wide;bool operator==(const Result &b)const{return events==b.events&&narrow==b.narrow&&wide==b.wide&&error==b.error;}};
template<class D>Result Run(int kind,int page,const std::string &input,const std::wstring &wide,int map,int flags,int action,int fault){D d;Result r;d.page=page;d.unicode=flags&4;NotexWindowsCodecFixtureState::flags=flags;int count=0;NotexWindowsCodecFixtureState::event=[&](int op,int arg,size_t length){r.events.emplace_back(op,arg,length);if(count++==fault)throw std::runtime_error("codec operation");if(action==1&&op==2)d.page=932;if(action==2&&op==4)d.page=65001;};
 try{switch(kind){case 0:if constexpr(std::is_same_v<D,Original::ScintillaWin>)r.narrow=Original::StringEncode(wide,page);else r.narrow=Port::StringEncode(wide,page);break;case 1:if constexpr(std::is_same_v<D,Original::ScintillaWin>)r.wide=Original::StringDecode(input,page);else r.wide=Port::StringDecode(input,page);break;case 2:if constexpr(std::is_same_v<D,Original::ScintillaWin>)r.wide=Original::StringMapCase(wide,map);else r.wide=Port::StringMapCase(wide,map);break;case 3:r.narrow=d.UTF8FromEncoded(input);break;case 4:r.narrow=d.EncodedFromUTF8(input);break;case 5:r.narrow=d.CaseMapString(input,static_cast<typename D::CaseMapping>(map));break;}}catch(const std::exception &e){r.error=e.what();}return r;}
extern "C" bool notex_compare_windows_codec_reference(){size_t cases=0;const std::vector<std::string> texts={"","ASCII",std::string("a\0b",3),"\xc3\xa9\xed\x95\x9c","\x82\xa0\x82\xa2","\xff\x80"};const std::vector<std::wstring> wide={L"",L"Ascii",std::wstring(L"a\0b",3),L"\u00e9\ud55c",L"\xd83d\xdca9"};
 for(int kind=0;kind<6;++kind)for(int page:{0,932,1252,65001})for(const auto &text:texts)for(const auto &w:wide)for(int map:{0,1,2,7})for(int flags=0;flags<8;++flags)for(int action=0;action<3;++action)for(int fault=-1;fault<8;++fault){if(!(Run<Original::ScintillaWin>(kind,page,text,w,map,flags,action,fault)==Run<Port::ScintillaWin>(kind,page,text,w,map,flags,action,fault))){std::fprintf(stderr,"codec mismatch kind=%d page=%d n=%zu w=%zu map=%d flags=%d action=%d fault=%d\n",kind,page,text.size(),w.size(),map,flags,action,fault);
 return false;
 }++cases;
 }std::printf("Windows codec/case wrapper original differential passed: %zu cases\n",cases);
 return true;
 }
}
