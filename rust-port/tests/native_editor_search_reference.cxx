#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <memory>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <vector>
#include "ScintillaTypes.h"
#include "ScintillaMessages.h"
#include "ScintillaStructures.h"
#include "Sci_Position.h"
#include "Position.h"
#include "Debugging.h"
#include "Selection.h"
#include "CharacterType.h"
#include "notex_editor_search_ffi.h"
namespace NotexEditorSearchReference{
using namespace Scintilla;using namespace Scintilla::Internal;
struct RegexError:std::runtime_error{RegexError():std::runtime_error("injected regex error") {}};
enum class CaseMapping{same,upper,lower};struct CaseFolder{};
struct Model;struct Document{Model*owner;bool folder=false;bool HasCaseFolder();void SetCaseFolder(std::unique_ptr<CaseFolder>);Sci::Position FindText(Sci::Position,Sci::Position,const char*,FindOption,Sci::Position*);Sci::Position Length();};
struct Model{int seed=0,throwAt=-1;bool regexThrow=false;Document document{this},*pdoc=&document;SelectionSegment targetRange{SelectionPosition(0),SelectionPosition(20)};Sci::Position searchAnchor=3;FindOption searchFlags=FindOption::None;Status errorStatus=Status::Ok;Sci::Position selectionStart=-10,selectionEnd=-11;PositionCR*hookStart=nullptr;std::vector<std::tuple<int,Sci::Position,Sci::Position,std::string>>events;
void Hit(int op,Sci::Position a=0,Sci::Position b=0,std::string bytes={}){events.emplace_back(op,a,b,std::move(bytes));if(static_cast<int>(events.size())==throwAt){if(regexThrow)throw RegexError();throw std::runtime_error("injected generic search failure");}}
std::unique_ptr<CaseFolder>CaseFolderForEncoding(){Hit(2);if(seed%7==0){searchAnchor+=5;targetRange.start.Add(2);targetRange.end.Add(3);if(hookStart)*hookStart+=2;}return std::make_unique<CaseFolder>();}
void SetSelection(Sci::Position a,Sci::Position b){Hit(12,a,b);selectionStart=a;selectionEnd=b;}
static void*PtrFromSPtr(sptr_t p){return reinterpret_cast<void*>(p);}static const char*ConstCharPtrFromSPtr(sptr_t p){return reinterpret_cast<const char*>(p);}
};
bool Document::HasCaseFolder(){owner->Hit(1);return folder;}
void Document::SetCaseFolder(std::unique_ptr<CaseFolder>){owner->Hit(13);folder=true;}
Sci::Position Document::Length(){owner->Hit(6);return 83;}
Sci::Position Document::FindText(Sci::Position start,Sci::Position end,const char*pattern,FindOption flags,Sci::Position*length){owner->Hit(5,start,end,std::to_string(static_cast<int>(flags))+":"+std::string(pattern,*length>0?*length:0));if(*length<=0)return start;if(owner->seed%9==4)throw RegexError();if(owner->seed%9==5)throw std::runtime_error("explicit generic matcher error");*length=owner->seed%5;switch(owner->seed%9){case 0:return-1;case 1:return start;case 2:return end;case 3:return (Sci::Position{1}<<34)+7;default:return 9;}}
struct OriginalEditor:Model{Sci::Position FindText(uptr_t,sptr_t);Sci::Position FindTextFull(uptr_t,sptr_t);Sci::Position SearchText(Message,uptr_t,sptr_t);Sci::Position SearchInTarget(const char*,Sci::Position);std::string CaseMapString(const std::string&,CaseMapping);};
struct OwnedEditor:Model{Sci::Position FindText(uptr_t,sptr_t);Sci::Position FindTextFull(uptr_t,sptr_t);Sci::Position SearchText(Message,uptr_t,sptr_t);Sci::Position SearchInTarget(const char*,Sci::Position);std::string CaseMapString(const std::string&,CaseMapping);};
#define Editor OriginalEditor
#include "notex_reference_editor_search_find.inc"
#include "notex_reference_editor_search_full.inc"
#include "notex_reference_editor_search_relative.inc"
#include "notex_reference_editor_search_target.inc"
#include "notex_reference_editor_search_case.inc"
#undef Editor
#define Editor OwnedEditor
Sci::Position Editor::FindText(uptr_t wParam,sptr_t lParam){
#include "notex_editor_search_find_body.inc"
}
Sci::Position Editor::FindTextFull(uptr_t wParam,sptr_t lParam){
#include "notex_editor_search_full_body.inc"
}
Sci::Position Editor::SearchText(Message iMessage,uptr_t wParam,sptr_t lParam){
#include "notex_editor_search_relative_body.inc"
}
Sci::Position Editor::SearchInTarget(const char*text,Sci::Position length){
#include "notex_editor_search_target_body.inc"
}
std::string Editor::CaseMapString(const std::string&s,CaseMapping caseMapping){
#include "notex_editor_search_case_body.inc"
}
#undef Editor
bool Compare(){size_t cases=0;for(int seed=0;seed<300;++seed)for(int kind=0;kind<6;++kind)for(bool regexThrow:{false,true})for(int fail=-1;fail<12;++fail){OriginalEditor a;OwnedEditor b;std::string pattern=seed%11==0?"":std::string("ab\0c",4);TextToFind fta{{seed%7-2,seed%13},pattern.c_str(),{-55,-56}},ftb=fta;TextToFindFull fulla{{seed%7-2,seed%13},pattern.c_str(),{-55,-56}},fullb=fulla;for(Model*m:{static_cast<Model*>(&a),static_cast<Model*>(&b)}){m->seed=seed;m->throwAt=fail;m->regexThrow=regexThrow;m->document.folder=seed%3==0;m->searchAnchor=seed%100-3;m->targetRange={SelectionPosition(seed%10-1,seed%3),SelectionPosition(seed%20,(seed/2)%3)};m->searchFlags=static_cast<FindOption>(seed*0x12345);m->errorStatus=static_cast<Status>(seed%4);}a.hookStart=kind==0?&fta.chrg.cpMin:kind==1?&fulla.chrg.cpMin:nullptr;b.hookStart=kind==0?&ftb.chrg.cpMin:kind==1?&fullb.chrg.cpMin:nullptr;Sci::Position pa=-99,pb=-99;bool fa=false,fb=false;const uptr_t flags=(uptr_t{1}<<48)|static_cast<unsigned int>(seed*0x12345);auto run=[&](auto&e,TextToFind&ft,TextToFindFull&full){switch(kind){case 0:return e.FindText(flags,reinterpret_cast<sptr_t>(&ft));case 1:return e.FindTextFull(flags,reinterpret_cast<sptr_t>(&full));case 2:return e.SearchText(Message::SearchNext,flags,reinterpret_cast<sptr_t>(pattern.c_str()));case 3:return e.SearchText(Message::SearchPrev,flags,reinterpret_cast<sptr_t>(pattern.c_str()));case 4:return e.SearchInTarget(pattern.data(),pattern.size());default:return e.SearchInTarget(pattern.data(),-1);}};try{pa=run(a,fta,fulla);}catch(...){fa=true;}try{pb=run(b,ftb,fullb);}catch(...){fb=true;}
if(fa!=fb||pa!=pb||a.events!=b.events||a.errorStatus!=b.errorStatus||a.document.folder!=b.document.folder||a.selectionStart!=b.selectionStart||a.selectionEnd!=b.selectionEnd||!(a.targetRange==b.targetRange)||fta.chrgText.cpMin!=ftb.chrgText.cpMin||fta.chrgText.cpMax!=ftb.chrgText.cpMax||fulla.chrgText.cpMin!=fullb.chrgText.cpMin||fulla.chrgText.cpMax!=fullb.chrgText.cpMax){std::fprintf(stderr,"editor search mismatch seed=%d kind=%d throw=%d regexThrow=%d failures=%d/%d position=%lld/%lld status=%d/%d events=%zu/%zu\n",seed,kind,fail,regexThrow,fa,fb,static_cast<long long>(pa),static_cast<long long>(pb),static_cast<int>(a.errorStatus),static_cast<int>(b.errorStatus),a.events.size(),b.events.size());for(const auto&[op,x,y,text]:a.events)std::fprintf(stderr," A %d %lld %lld bytes=%zu\n",op,static_cast<long long>(x),static_cast<long long>(y),text.size());for(const auto&[op,x,y,text]:b.events)std::fprintf(stderr," B %d %lld %lld bytes=%zu\n",op,static_cast<long long>(x),static_cast<long long>(y),text.size());return false;}++cases;}
for(int mapping=-1;mapping<=4;++mapping)for(int seed=0;seed<256;++seed){std::string text;for(int i=0;i<256;++i)text+=static_cast<char>((seed+i)%256);OriginalEditor a;OwnedEditor b;if(a.CaseMapString(text,static_cast<CaseMapping>(mapping))!=b.CaseMapString(text,static_cast<CaseMapping>(mapping)))return false;++cases;}
std::printf("PASS editor search: %zu legacy/full/relative/target/regex-error-scope/factory/alias/case-map cases\n",cases);return true;}
}
extern "C" bool notex_compare_editor_search_reference(){return NotexEditorSearchReference::Compare();}
