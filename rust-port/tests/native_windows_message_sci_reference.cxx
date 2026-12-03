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
#include <tuple>
#include <vector>
#include "../../scintilla/include/ScintillaTypes.h"
#include "../../scintilla/include/ScintillaMessages.h"
namespace NotexWindowsMessageSciFixtureState{std::function<ptrdiff_t(int,int)> call;}
HWND NotexWindowsMessageSciFocus(HWND){NotexWindowsMessageSciFixtureState::call(0,0);return nullptr;}
#define SetFocus NotexWindowsMessageSciFocus
namespace NotexWindowsMessageSciFixture{
using Scintilla::Message;using Scintilla::Technology;using Scintilla::Bidirectional;using uptr_t=uintptr_t;using sptr_t=intptr_t;using Sci_Position=ptrdiff_t;
std::string g_exceptionMessage;
bool LoadD2D(){return NotexWindowsMessageSciFixtureState::call(1,0)!=0;}
struct Base{Technology technology=Technology::Default;Bidirectional bidirectional=Bidirectional::R2L;struct{bool bufferedDraw=true;}view;HWND MainHWND()const{return nullptr;}static char *CharPtrFromSPtr(sptr_t p){return reinterpret_cast<char *>(p);}static const char *ConstCharPtrFromUPtr(uptr_t p){return reinterpret_cast<const char *>(p);}bool UpdateRenderingParams(bool force){NotexWindowsMessageSciFixtureState::call(2,force);return false;}void DropRenderTarget(){NotexWindowsMessageSciFixtureState::call(3,0);}void InvalidateStyleRedraw(){NotexWindowsMessageSciFixtureState::call(4,0);}void SetAppearance(Bidirectional &field,Bidirectional value){NotexWindowsMessageSciFixtureState::call(5,static_cast<int>(value));field=value;}ptrdiff_t TargetAsUTF8(char *out){NotexWindowsMessageSciFixtureState::call(6,out!=nullptr);if(out)std::memcpy(out,"target",7);return 6;}ptrdiff_t EncodedFromUTF8(const char *source,char *out){NotexWindowsMessageSciFixtureState::call(7,source!=nullptr);if(out)std::memcpy(out,"encoded",8);return 7;}};
#define DECLARE_SCI struct ScintillaWin:Base{static void DirectFunction(){}static void DirectStatusFunction(){}sptr_t SciMessage(Message,uptr_t,sptr_t);};
namespace Original{DECLARE_SCI
#include "notex_reference_windows_message_sci.inc"
}
namespace Port{DECLARE_SCI
#include "notex_windows_message_sci_adapter.inc"
}
struct Result{std::vector<std::pair<int,int>> events;std::array<unsigned char,32> bytes;std::string error;ptrdiff_t result=0;int technology=0,bidi=0;bool buffered=false;bool operator==(const Result &b)const{return events==b.events&&bytes==b.bytes&&error==b.error&&result==b.result&&technology==b.technology&&bidi==b.bidi&&buffered==b.buffered;}};
template<class D>Result Run(Message message,uptr_t parameter,int technology,int flags,int fault){D d;Result r;r.bytes.fill(0xa7);d.technology=static_cast<Technology>(technology);d.view.bufferedDraw=flags&1;g_exceptionMessage=flags&2?std::string("regex\0tail",10):"sample regex error";const char *source="encoded source";uptr_t w=message==Message::EncodedFromUTF8?reinterpret_cast<uptr_t>(source):parameter;sptr_t l=flags&4?reinterpret_cast<sptr_t>(r.bytes.data()):0;
 NotexWindowsMessageSciFixtureState::call=[&](int op,int value)->ptrdiff_t{r.events.emplace_back(op,value);if(op==fault)throw std::runtime_error("SCI Windows operation");if(op==1)return flags&8?1:0;if(op==2&&flags&16)d.bidirectional=Bidirectional::L2R;return 0;};try{r.result=d.SciMessage(message,w,l);if(message==Message::GetDirectFunction)r.result=r.result==reinterpret_cast<sptr_t>(D::DirectFunction)?1:-1;if(message==Message::GetDirectStatusFunction)r.result=r.result==reinterpret_cast<sptr_t>(D::DirectStatusFunction)?2:-1;if(message==Message::GetDirectPointer)r.result=r.result==reinterpret_cast<sptr_t>(&d)?3:-1;}catch(const std::exception &e){r.error=e.what();}r.technology=static_cast<int>(d.technology);r.bidi=static_cast<int>(d.bidirectional);r.buffered=d.view.bufferedDraw;return r;}
extern "C" bool notex_compare_windows_message_sci_reference(){size_t cases=0;for(Message message:{Message(0),Message::GetDirectFunction,Message::GetDirectStatusFunction,Message::GetDirectPointer,Message::GetBoostRegexErrmsg,Message::GrabFocus,Message::SetTechnology,Message::SetBidirectional,Message::TargetAsUTF8,Message::EncodedFromUTF8})for(uptr_t parameter:{uptr_t(0),uptr_t(1),uptr_t(2),uptr_t(3),uptr_t(4),uptr_t(5),uptr_t(17),uptr_t(-1),uptr_t(1)<<32})for(int technology=0;technology<5;++technology)for(int flags=0;flags<32;++flags)for(int fault=-1;fault<8;++fault){if(message==Message::GetBoostRegexErrmsg&&(flags&4)&&parameter>32)continue;if(!(Run<Original::ScintillaWin>(message,parameter,technology,flags,fault)==Run<Port::ScintillaWin>(message,parameter,technology,flags,fault))){std::fprintf(stderr,"SCI Windows mismatch message=%d parameter=%llu technology=%d flags=%d fault=%d\n",int(message),(unsigned long long)parameter,technology,flags,fault);return false;}++cases;}std::printf("Windows Scintilla protocol original differential passed: %zu cases\n",cases);return true;}
}
