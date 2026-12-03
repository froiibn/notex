#include <cstddef>
#include <cstdio>
#include <exception>
#include <functional>
#include <map>
#include <memory>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
namespace Sci {using Position=ptrdiff_t;using Line=ptrdiff_t;}
#define PLATFORM_ASSERT(value) ((void)0)
namespace {
enum class Status {OutsideDocument=7};
struct Failure:std::runtime_error {explicit Failure(Status):std::runtime_error("outside") {}};
struct State {std::function<void(int)> truncate;void TruncateUndo(int action){truncate(action);}};
struct Buffer {Sci::Position LineStart(Sci::Line line)const noexcept{return line*7;}};
using Event=std::tuple<int,Sci::Position,Sci::Position>;
struct Base {Buffer cb;std::map<void *,std::shared_ptr<State>> viewData;std::function<bool(int,Sci::Position)> word;
	Sci::Position LengthNoExcept()const noexcept{return 36;}Sci::Line LinesTotal()const noexcept{return 6;}Sci::Line SciLineFromPosition(Sci::Position p)const noexcept{return p<0?0:(p>36?5:p/7);}bool IsWordStartAt(Sci::Position p)const{return word(0,p);}bool IsWordEndAt(Sci::Position p)const{return word(1,p);}
};
#define DECLARE_DOCUMENT struct Document:Base {void TruncateUndoComments(int);Sci::Line LineFromPositionAfter(Sci::Line,Sci::Position)const noexcept;bool IsWordAt(Sci::Position,Sci::Position)const;bool MatchesWordOptions(bool,bool,Sci::Position,Sci::Position)const;void CheckPosition(Sci::Position)const;};
namespace Original {DECLARE_DOCUMENT
#include "notex_reference_document_sequence.inc"
}
namespace Port {DECLARE_DOCUMENT
#include "notex_document_sequence_adapter.inc"
}
struct Result {std::vector<Event> events;std::string error;Sci::Position result=0;std::vector<intptr_t> keys;bool operator==(const Result &b)const{return events==b.events&&error==b.error&&result==b.result&&keys==b.keys;}};
template<class D>Result Word(int mode,int flags,Sci::Position position,Sci::Position length,int failure){D d;Result r;int count=0;d.word=[&](int op,Sci::Position p){r.events.emplace_back(op,p,0);if(count++==failure)throw std::runtime_error("word");return (p%3)==op;};try{if(mode==0)r.result=d.IsWordAt(position,length);if(mode==1)r.result=d.MatchesWordOptions(flags&1,flags&2,position,length);if(mode==2)r.result=d.LineFromPositionAfter(position,length);if(mode==3)d.CheckPosition(position);}catch(const std::exception &e){r.error=e.what();}return r;}
template<class D>Result Truncate(int initial,int action,int failure){D d;Result r;int count=0;
	auto make=[&](int id){auto state=std::make_shared<State>();state->truncate=[&,id](int value){r.events.emplace_back(2,id,value);if(count++==failure)throw std::runtime_error("view");};return state;};
	for(int i=0;i<initial;++i)d.viewData[reinterpret_cast<void *>(static_cast<intptr_t>(i+1))]=make(i+1);
	if(initial){d.viewData.begin()->second->truncate=[&](int value){r.events.emplace_back(2,1,value);if(count++==failure)throw std::runtime_error("view");if(action==1)d.viewData[reinterpret_cast<void *>(9)]=make(9);if(action==2)d.viewData.erase(reinterpret_cast<void *>(3));if(action==3)d.viewData[reinterpret_cast<void *>(4)]=make(44);};}
	try{d.TruncateUndoComments(13);}catch(const std::exception &e){r.error=e.what();}for(const auto &[key,state]:d.viewData)r.keys.push_back(reinterpret_cast<intptr_t>(key));return r;
}
}
extern "C" bool notex_compare_document_sequence_reference(){size_t cases=0;
	for(int mode=0;mode<4;++mode)for(int flags=0;flags<4;++flags)for(Sci::Position position=-3;position<=40;++position)for(Sci::Position length=-3;length<=40;++length)for(int failure=-1;failure<4;++failure){if(!(Word<Original::Document>(mode,flags,position,length,failure)==Word<Port::Document>(mode,flags,position,length,failure)))return false;++cases;}
	for(int initial=0;initial<7;++initial)for(int action=0;action<4;++action)for(int failure=-1;failure<8;++failure){if(!(Truncate<Original::Document>(initial,action,failure)==Truncate<Port::Document>(initial,action,failure)))return false;++cases;}
	std::printf("Document sequencing original differential passed: %zu cases\n",cases);return true;
}
