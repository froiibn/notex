#define NOMINMAX
#include <windows.h>
#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <functional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <vector>
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/UniConversion.h"
#undef Scintilla
namespace Sci {using Position=ptrdiff_t;using Line=ptrdiff_t;}
using uptr_t=uintptr_t;using sptr_t=intptr_t;
namespace {
using namespace NotexReferenceScintilla::Internal;
constexpr int CpUtf8=65001;using Event=std::tuple<int,int64_t,int64_t>;
std::function<void(int,int64_t,int64_t,bool)> event;
void Tick(int op,int64_t a=0,int64_t b=0,bool fail=false){if(event)event(op,a,b,fail);}
int MultiByteFromWideChar(UINT page,std::wstring_view text,LPSTR out,ptrdiff_t size)noexcept{Tick(10,page,size);return ::WideCharToMultiByte(page,0,text.data(),static_cast<int>(text.size()),out,static_cast<int>(size),nullptr,nullptr);}
int MultiByteLenFromWideChar(UINT page,std::wstring_view text)noexcept{return MultiByteFromWideChar(page,text,nullptr,0);}
int WideCharFromMultiByte(UINT page,std::string_view text,LPWSTR out,ptrdiff_t size)noexcept{Tick(11,page,size);return ::MultiByteToWideChar(page,0,text.data(),static_cast<int>(text.size()),out,static_cast<int>(size));}
int WideCharLenFromMultiByte(UINT page,std::string_view text)noexcept{return WideCharFromMultiByte(page,text,nullptr,0);}
std::wstring StringDecode(std::string_view text,int page){int length=text.empty()?0:WideCharLenFromMultiByte(page,text);std::wstring value(length,0);if(length)WideCharFromMultiByte(page,text,value.data(),length);return value;}
std::string StringEncode(std::wstring_view text,int page){int length=text.empty()?0:MultiByteLenFromWideChar(page,text);std::string value(length,0);if(length)MultiByteFromWideChar(page,text,value.data(),length);return value;}
void *PtrFromSPtr(sptr_t ptr){return reinterpret_cast<void *>(ptr);}
struct StubPosition {Sci::Position position=0;Sci::Position Position()const noexcept{return position;}};
struct Range {StubPosition start,end;Sci::Position Length()const noexcept{return std::abs(end.position-start.position);}};
struct Doc {int dbcsCodePage=65001;std::string bytes="ab\ncd\r\nef";Sci::Position Length()const noexcept{return bytes.size();}void GetCharRange(char *out,Sci::Position start,Sci::Position length)const{Tick(1,start,length,true);if(length)memcpy(out,bytes.data()+start,static_cast<size_t>(length));}Sci::Line LinesTotal()const noexcept{return 1+std::count(bytes.begin(),bytes.end(),'\n');}Sci::Position LineStart(Sci::Line line)const noexcept{if(line<=0)return 0;size_t pos=0;for(Sci::Line n=0;n<line;++n){pos=bytes.find('\n',pos);if(pos==std::string::npos)return bytes.size();++pos;}return static_cast<Sci::Position>(pos);}Sci::Position CountUTF16(Sci::Position start,Sci::Position end)const noexcept{return dbcsCodePage?static_cast<Sci::Position>(UTF16Length(std::string_view(bytes).substr(static_cast<size_t>(start),static_cast<size_t>(end-start)))):end-start;}Sci::Position GetRelativePositionUTF16(Sci::Position start,Sci::Position count)const noexcept{Tick(3,start,count);size_t pos=static_cast<size_t>(start);while(count>0&&pos<bytes.size()){const int status=UTF8Classify(bytes.data()+pos,bytes.size()-pos);const int width=status&UTF8MaskInvalid?1:status&UTF8MaskWidth;pos+=width;count-=width==4?2:1;}return count!=0?-1:static_cast<Sci::Position>(pos);}};
struct Base {Doc document;Doc *pdoc=&document;Range targetRange{{0},{3}};Sci::Position lengthForEncode=-1;UINT actualPage=1252;bool IsUnicodeMode()const noexcept{return pdoc->dbcsCodePage==65001;}UINT CodePageOfDocument()const noexcept{Tick(2,actualPage);return actualPage;}std::string RangeText(Sci::Position start,Sci::Position end)const{Tick(4,start,end,true);return pdoc->bytes.substr(static_cast<size_t>(start),static_cast<size_t>(end-start));}};
#define DECLARE_WINDOW struct ScintillaWin:Base {Sci::Position TargetAsUTF8(char *)const;Sci::Position EncodedFromUTF8(const char *,char *)const;sptr_t GetTextLength();sptr_t GetText(uptr_t,sptr_t);std::string EncodeWString(std::wstring_view);};
namespace Original {DECLARE_WINDOW
#include "notex_reference_windows_text.inc"
}
namespace Port {DECLARE_WINDOW
#include "notex_windows_text_adapter.inc"
}
struct Result {std::vector<Event> events;std::string error,encoded;std::array<char,512> bytes;std::array<wchar_t,512> wide;Sci::Position result=0;bool operator==(const Result &b)const{return events==b.events&&error==b.error&&encoded==b.encoded&&bytes==b.bytes&&wide==b.wide&&result==b.result;}};
template<class D>Result Run(int mode,int page,int sample,int requested,int flags,int failure){D d;Result r;r.bytes.fill('z');r.wide.fill(L'z');const std::string texts[]={"","abc","ab\ncd\r\nef",std::string("A\0B\nC",5),"\xed\x95\x9c\xea\xb8\x80\n\xf0\x9f\x98\x80",std::string("\x81\x40\n\x82\xa0",5)};d.pdoc->bytes=texts[sample];d.pdoc->dbcsCodePage=page;d.actualPage=page==932?932:1252;d.targetRange.end.position=static_cast<Sci::Position>(d.pdoc->bytes.size());d.lengthForEncode=flags&1?static_cast<Sci::Position>(d.pdoc->bytes.size()):-1;int count=0;
	event=[&](int op,int64_t a,int64_t b,bool mayThrow){r.events.emplace_back(op,a,b);if(mayThrow&&count++==failure)throw std::runtime_error("text");};
	try{switch(mode){case 0:r.result=d.TargetAsUTF8(flags&2?nullptr:r.bytes.data());break;case 1:r.result=d.EncodedFromUTF8(d.pdoc->bytes.c_str(),flags&2?nullptr:r.bytes.data());break;case 2:r.result=d.GetTextLength();break;case 3:r.result=d.GetText(requested,flags&2?0:reinterpret_cast<sptr_t>(r.wide.data()));break;case 4:{const std::wstring text=sample%2?L"\ud55c\uae00\U0001f600":L"abc";r.encoded=d.EncodeWString(text);break;}}}catch(const std::exception &e){r.error=e.what();}event={};return r;
}
}
extern "C" bool notex_compare_windows_text_reference(){size_t cases=0;for(int mode=0;mode<5;++mode)for(int page:{0,932,65001})for(int sample=0;sample<6;++sample)for(int requested=0;requested<18;++requested)for(int flags=0;flags<4;++flags)for(int failure=-1;failure<5;++failure){if(!(Run<Original::ScintillaWin>(mode,page,sample,requested,flags,failure)==Run<Port::ScintillaWin>(mode,page,sample,requested,flags,failure))){std::fprintf(stderr,"Windows text mismatch %d %d %d %d %d %d\n",mode,page,sample,requested,flags,failure);return false;}++cases;}std::printf("Windows text encoding/retrieval original differential passed: %zu cases\n",cases);return true;}
