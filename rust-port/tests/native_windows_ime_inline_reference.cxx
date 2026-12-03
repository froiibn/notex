#define NOMINMAX
#include <windows.h>
#include <imm.h>
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <functional>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <vector>
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/UniConversion.h"
#undef Scintilla
namespace Sci {using Position=ptrdiff_t;}
using uptr_t=uintptr_t;using sptr_t=intptr_t;
namespace NotexWindowsImeInlineFixture {
using namespace NotexReferenceScintilla::Internal;
enum class CharacterSource{DirectInput=0,TentativeInput=1,ImeResult=2};
constexpr int IndicatorInput=32,IndicatorTarget=33,IndicatorConverted=34,IndicatorUnknown=35;
using Event=std::tuple<int,int64_t,int64_t,std::string>;
struct State {bool valid=true;unsigned int caret=0;std::wstring composition,result;std::vector<BYTE> attributes;std::vector<Event> events;std::function<void(int)> hook;void Tick(int op,int64_t a=0,int64_t b=0,std::string text={},bool fail=true){events.emplace_back(op,a,b,std::move(text));if(fail&&hook)hook(op);}};
State *state=nullptr;
std::string Raw(std::wstring_view value){return {reinterpret_cast<const char *>(value.data()),value.size()*sizeof(wchar_t)};}
std::string StringEncode(std::wstring_view value,int page){state->Tick(16,page,value.size(),Raw(value));return Raw(value);}
std::vector<int> MapImeIndicators(std::vector<BYTE> values){std::vector<int> result;for(BYTE value:values)result.push_back(value==0?IndicatorInput:(value==1||value==3?IndicatorTarget:(value==2?IndicatorConverted:IndicatorUnknown)));return result;}
class IMContext {bool valid;public:explicit IMContext(HWND)noexcept:valid(state->valid){state->Tick(0,valid,0,{},false);}~IMContext(){if(valid)state->Tick(1,0,0,{},false);}explicit operator bool()const noexcept{return valid;}void Notify(bool complete)const noexcept{state->Tick(2,complete,0,{},false);}std::wstring GetCompositionString(DWORD flag)const{state->Tick(3,flag);return flag==GCS_RESULTSTR?state->result:state->composition;}std::vector<BYTE> GetImeAttributes()const{state->Tick(4);return state->attributes;}unsigned int GetImeCaretPos()const noexcept{state->Tick(5,state->caret,0,{},false);return state->caret;}};
struct Doc {bool readonly=false,tentative=false;Sci::Position *current=nullptr;bool IsReadOnly()const noexcept{return readonly;}bool TentativeActive()const noexcept{return tentative;}void TentativeUndo(){state->Tick(6);tentative=false;*current=10;}void TentativeStart()noexcept{state->Tick(7,0,0,{},false);tentative=true;}Sci::Position GetRelativePositionUTF16(Sci::Position p,Sci::Position offset)const noexcept{state->Tick(8,p,offset,{},false);return p+offset*2;}};
struct Base {Sci::Position current=15;Doc document;Doc *pdoc=&document;bool protect=false,korean=false;int page=65001;struct{bool imeCaretBlockOverride=true;}view;Base(){document.current=&current;}HWND MainHWND()const noexcept{return nullptr;}bool SelectionContainsProtected(){state->Tick(9);return protect;}void HideCursorIfPreferred()noexcept{state->Tick(10,0,0,{},false);}void AddWString(std::wstring_view text,CharacterSource source){state->Tick(11,static_cast<int>(source),text.size(),Raw(text));current+=text.size();}void ShowCaretAtCurrentPosition(){state->Tick(12);}void ClearBeforeTentativeStart(){state->Tick(13);}void SetCandidateWindowPos(const IMContext &){state->Tick(14);}int CodePageOfDocument()const noexcept{state->Tick(15,page,0,{},false);return page;}void InsertCharacter(const std::string &text,CharacterSource source){state->Tick(17,static_cast<int>(source),text.size(),text);current+=text.size();}void DrawImeIndicator(int indicator,size_t length){state->Tick(18,indicator,length);}Sci::Position CurrentPosition()const noexcept{return current;}void MoveImeCarets(Sci::Position offset){state->Tick(19,offset);current+=offset;}bool KoreanIME()const noexcept{state->Tick(20,korean,0,{},false);return korean;}void EnsureCaretVisible(){state->Tick(21);}};
#define DECLARE_WINDOW struct ScintillaWin:Base {sptr_t HandleCompositionInline(uptr_t,sptr_t);};
namespace Original {DECLARE_WINDOW
#include "notex_reference_windows_ime_inline.inc"
}
namespace Port {DECLARE_WINDOW
#include "notex_windows_ime_inline_adapter.inc"
}
struct Result {std::vector<Event> events;std::string error;std::vector<int64_t> fields;bool operator==(const Result &b)const{return events==b.events&&error==b.error&&fields==b.fields;}};
template<class D>Result Run(int flags,int messages,int variant,int attributes,unsigned int caret,int action,int failure){D d;State runtime;state=&runtime;runtime.valid=flags&8;d.document.readonly=flags&1;d.protect=flags&2;d.document.tentative=flags&4;d.korean=flags&16;d.view.imeCaretBlockOverride=flags&32;runtime.caret=caret;const std::wstring values[]={L"",L"a",L"ab",L"\U0001f600x",std::wstring{wchar_t(0xdc00),wchar_t(0xd800),L'k'},std::wstring{wchar_t(0xd800)}};runtime.composition=values[variant];runtime.result=L"result";runtime.attributes.resize(runtime.composition.size()+(attributes==3?1:0));for(size_t i=0;i<runtime.attributes.size();++i)runtime.attributes[i]=attributes==0?0:(attributes==1?1:(attributes==2?static_cast<BYTE>(i%4):(i<runtime.composition.size()?1:4)));int count=0;runtime.hook=[&](int op){if(count++==failure)throw std::runtime_error("inline IME");if(action==1&&(op==11||op==17))d.page=932;if(action==2&&op==18)d.current+=1;};sptr_t flagsMessage=(messages&1?GCS_RESULTSTR:0)|(messages&2?GCS_COMPSTR:0)|(messages&4?GCS_CURSORPOS:0)|(messages&8?CS_NOMOVECARET:0);Result r;try{r.fields.push_back(d.HandleCompositionInline(0,flagsMessage));}catch(const std::exception &e){r.error=e.what();}r.events=runtime.events;r.fields.push_back(d.current);r.fields.push_back(d.document.tentative);r.fields.push_back(d.view.imeCaretBlockOverride);state=nullptr;return r;}
extern "C" bool notex_compare_windows_ime_inline_reference(){size_t cases=0;for(int flags=0;flags<64;++flags)for(int messages=0;messages<16;++messages)for(int variant=0;variant<6;++variant)for(int attributes=0;attributes<4;++attributes)for(unsigned int caret:{0u,1u,5u,0xffffffffu})for(int action=0;action<3;++action)for(int failure:{-1,0,3,9}){if(!(Run<Original::ScintillaWin>(flags,messages,variant,attributes,caret,action,failure)==Run<Port::ScintillaWin>(flags,messages,variant,attributes,caret,action,failure))){std::fprintf(stderr,"inline IME mismatch %d %d %d %d %u %d %d\n",flags,messages,variant,attributes,caret,action,failure);return false;}++cases;}
 for(int flags:{8,12,24,28})for(int messages:{2,3,6,7,10,11,14,15})for(int attributes=0;attributes<4;++attributes)for(int failure=-1;failure<31;++failure){if(!(Run<Original::ScintillaWin>(flags,messages,3,attributes,1,2,failure)==Run<Port::ScintillaWin>(flags,messages,3,attributes,1,2,failure)))return false;++cases;}
 std::printf("Windows inline IME original differential passed: %zu cases\n",cases);return true;}
}
