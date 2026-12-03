#include <cstddef>
#include <cstdio>
#include <exception>
#include <functional>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
namespace Sci {using Position=ptrdiff_t;}
using Sci_Position=ptrdiff_t;
#define SCI_METHOD
namespace {
enum class ModificationFlags {ChangeStyle=4,User=16};
constexpr ModificationFlags operator|(ModificationFlags a,ModificationFlags b){return static_cast<ModificationFlags>(static_cast<int>(a)|static_cast<int>(b));}
struct DocModification {ModificationFlags flags;Sci::Position position,length;DocModification(ModificationFlags f,Sci::Position p,Sci::Position n):flags(f),position(p),length(n){}};
struct ChangedRange {Sci::Position start=-1,end=-1;bool Empty()const noexcept{return start<0;}};
using Event=std::tuple<int,Sci::Position,Sci::Position,int,Sci::Position>;
struct Buffer {std::function<ChangedRange(bool,Sci::Position,Sci::Position)> apply;ChangedRange SetStyleFor(Sci::Position p,Sci::Position n,char){return apply(false,p,n);}ChangedRange SetStyles(Sci::Position p,const char *,Sci::Position n){return apply(true,p,n);}};
struct Lexer {bool container=false;std::function<void(Sci::Position,Sci::Position)> colourise;bool UseContainerLexing()const noexcept{return container;}void Colourise(Sci::Position a,Sci::Position b){colourise(a,b);}};
struct Watcher {std::function<void(Sci::Position)> notify;template<class D>void NotifyStyleNeeded(D *,void *,Sci::Position p){notify(p);}};
struct WatcherWithUserData {Watcher *watcher;void *userData=nullptr;};
struct Base {
	Buffer cb;int enteredStyling=0,styleClock=0;Sci::Position endStyled=0;Lexer *pli=nullptr;std::vector<WatcherWithUserData> watchers;std::function<void(DocModification)> notify;
	Sci::Position GetEndStyled()const noexcept{return endStyled;}
	Sci::Position LineStartPosition(Sci::Position p)const noexcept{return p/7*7;}
	void NotifyModified(DocModification m){notify(m);}
};
#define DECLARE_DOCUMENT struct Document:Base {void StartStyling(Sci_Position);bool SetStyleFor(Sci_Position,char);bool SetStyles(Sci_Position,const char *);void EnsureStyledTo(Sci::Position);void IncrementStyleClock()noexcept;};
namespace Original {DECLARE_DOCUMENT
#include "notex_reference_document_styling.inc"
}
namespace Port {DECLARE_DOCUMENT
#include "notex_document_styling_adapter.inc"
}
struct Result {std::vector<Event> events;std::string error;Sci::Position end;int entered,clock;bool accepted;bool operator==(const Result &b)const{return events==b.events&&error==b.error&&end==b.end&&entered==b.entered&&clock==b.clock&&accepted==b.accepted;}};
template<class D>Result RunStyle(bool copy,int entered,Sci::Position start,Sci::Position length,int changed,int action,int failure) {
	D document;document.enteredStyling=entered;document.endStyled=start;Result result{};
	document.cb.apply=[&](bool copying,Sci::Position p,Sci::Position n){result.events.emplace_back(copying?1:0,p,n,document.enteredStyling,document.endStyled);if(failure==0)throw std::runtime_error("buffer");return changed?ChangedRange{start+1,start+length-1}:ChangedRange{};};
	document.notify=[&](DocModification m){result.events.emplace_back(2,m.position,m.length,document.enteredStyling,document.endStyled);if(action==1)document.StartStyling(53);if(action==2){bool accepted=document.SetStyleFor(7,2);result.events.emplace_back(3,accepted,0,document.enteredStyling,document.endStyled);}if(action==3)document.EnsureStyledTo(90);if(failure==1)throw std::runtime_error("watcher");};
	try{result.accepted=copy?document.SetStyles(length,"abcdef"):document.SetStyleFor(length,3);}catch(const std::exception &e){result.error=e.what();}
	result.end=document.endStyled;result.entered=document.enteredStyling;result.clock=document.styleClock;return result;
}
template<class D>Result RunEnsure(int flags,Sci::Position start,Sci::Position pos,int clock,int action,int failure) {
	D document;document.endStyled=start;document.enteredStyling=flags&1;document.styleClock=clock;Result result{};Lexer lexer;lexer.container=flags&4;document.pli=flags&2?&lexer:nullptr;
	Watcher watchers[4];document.watchers.reserve(8);for(int i=0;i<3;++i)document.watchers.push_back({watchers+i});
	lexer.colourise=[&](Sci::Position a,Sci::Position b){result.events.emplace_back(7,a,b,document.enteredStyling,document.endStyled);if(failure==3)throw std::runtime_error("lexer");document.StartStyling(b);};
	for(int i=0;i<4;++i)watchers[i].notify=[&,i](Sci::Position p){result.events.emplace_back(8+i,p,document.styleClock,document.enteredStyling,document.endStyled);if(i==failure)throw std::runtime_error("watcher");if(action==i)document.StartStyling(p);if(action==4&&i==0)document.watchers.push_back({watchers+3});if(action==4&&i==3)document.StartStyling(p);if(action==5&&i==0)document.StartStyling(p-1);};
	try{document.EnsureStyledTo(pos);}catch(const std::exception &e){result.error=e.what();}
	result.end=document.endStyled;result.entered=document.enteredStyling;result.clock=document.styleClock;return result;
}
}
extern "C" bool notex_compare_document_styling_reference() {
	size_t count=0;
	for(bool copy:{false,true})for(int entered:{-1,0,1,2})for(Sci::Position start:{Sci::Position(-2),Sci::Position(0),Sci::Position(13)})for(Sci::Position length=-2;length<=6;++length)for(int changed=0;changed<2;++changed)for(int action=0;action<4;++action)for(int failure=-1;failure<2;++failure) {
		if(!(RunStyle<Original::Document>(copy,entered,start,length,changed,action,failure)==RunStyle<Port::Document>(copy,entered,start,length,changed,action,failure))){std::fprintf(stderr,"document styling mismatch %d %d %lld %lld %d %d %d\n",copy,entered,(long long)start,(long long)length,changed,action,failure);return false;}++count;
	}
	for(int flags=0;flags<8;++flags)for(Sci::Position start:{Sci::Position(-3),Sci::Position(0),Sci::Position(9),Sci::Position(17)})for(Sci::Position pos=-2;pos<24;++pos)for(int clock:{-2,0,0xffffe,0xfffff})for(int action=0;action<6;++action)for(int failure=-1;failure<4;++failure) {
		if(!(RunEnsure<Original::Document>(flags,start,pos,clock,action,failure)==RunEnsure<Port::Document>(flags,start,pos,clock,action,failure))){std::fprintf(stderr,"document ensure mismatch %d %lld %lld %d %d %d\n",flags,(long long)start,(long long)pos,clock,action,failure);return false;}++count;
	}
	std::printf("document styling original differential passed: %zu cases\n",count);return true;
}
