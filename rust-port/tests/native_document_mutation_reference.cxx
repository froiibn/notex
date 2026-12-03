#include <algorithm>
#include <cstddef>
#include <cstdio>
#include <exception>
#include <functional>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
namespace Sci {using Position=ptrdiff_t;using Line=ptrdiff_t;}
namespace {
enum class ModificationFlags {None=0,InsertText=1,DeleteText=2,User=16,StartAction=8192,BeforeInsert=1024,BeforeDelete=2048,InsertCheck=1048576};
constexpr ModificationFlags operator|(ModificationFlags a,ModificationFlags b){return static_cast<ModificationFlags>(static_cast<int>(a)|static_cast<int>(b));}
struct DocModification {ModificationFlags modificationType;Sci::Position position,length;Sci::Line linesAdded;const char *text;DocModification(ModificationFlags f,Sci::Position p,Sci::Position n,Sci::Line lines=0,const char *s=nullptr):modificationType(f),position(p),length(n),linesAdded(lines),text(s){}};
struct Buffer {
	std::string bytes="ab\ncd\nef",removed;bool readonly=false,collect=true,redo=true,saved=true,sequence=false;int depth=0;std::function<void(int,Sci::Position,Sci::Position)> event;
	bool IsReadOnly()const noexcept{return readonly;}bool IsCollectingUndo()const noexcept{return collect;}bool CanRedo()const noexcept{return redo;}bool IsSavePoint()const noexcept{return saved;}int UndoCurrent()const noexcept{return 9;}
	const char *InsertString(Sci::Position p,const char *s,Sci::Position n,bool &start){event(5,p,n);bytes.insert(static_cast<size_t>(p),s,static_cast<size_t>(n));start=sequence;saved=false;return s;}
	const char *DeleteChars(Sci::Position p,Sci::Position n,bool &start){event(6,p,n);removed=bytes.substr(static_cast<size_t>(p),static_cast<size_t>(n));bytes.erase(static_cast<size_t>(p),static_cast<size_t>(n));start=sequence;saved=false;return removed.c_str();}
	void SetSavePoint(){event(9,0,0);saved=true;}void EndUndoAction()noexcept{if(depth>0)--depth;}
};
using Event=std::tuple<int,int,Sci::Position,Sci::Position,Sci::Position,int,int,std::string>;
struct Base {
	Buffer cb;int enteredModification=0,enteredReadOnlyCount=0;Sci::Position endStyled=80;bool insertionSet=false;std::string insertion;std::function<void(DocModification)> modified;std::function<void(int,Sci::Position,Sci::Position)> event;
	Sci::Position LengthNoExcept()const noexcept{return cb.bytes.length();}Sci::Line LinesTotal()const noexcept{return 1+std::count(cb.bytes.begin(),cb.bytes.end(),'\n');}
	void CheckPosition(Sci::Position p){event(0,p,0);if(p<0||p>LengthNoExcept())throw std::runtime_error("position");}
	void TruncateUndoComments(int i){event(1,i,0);}Sci::Position NextPosition(Sci::Position p,int delta)const noexcept{return p+delta;}
	void NotifyModified(DocModification m){modified(m);}void NotifySavePoint(bool p){event(3,p,0);}void NotifyModifyAttempt(){event(4,0,0);}int UndoSequenceDepth()const noexcept{return cb.depth;}void NotifyGroupCompleted(){event(8,0,0);}
};
#define DECLARE_DOCUMENT struct Document:Base {bool DeleteChars(Sci::Position,Sci::Position);Sci::Position InsertString(Sci::Position,const char *,Sci::Position);void CheckReadOnly();void ModifiedAt(Sci::Position)noexcept;void SetSavePoint();void EndUndoAction()noexcept;};
namespace Original {DECLARE_DOCUMENT
#include "notex_reference_document_mutation.inc"
}
namespace Port {DECLARE_DOCUMENT
#include "notex_document_mutation_adapter.inc"
}
struct Result {std::vector<Event> events;std::string error,bytes,insertion;Sci::Position result,end;int entered,readonlyEntered;bool readonly,saved,insertionSet;bool operator==(const Result &b)const{return events==b.events&&error==b.error&&bytes==b.bytes&&insertion==b.insertion&&result==b.result&&end==b.end&&entered==b.entered&&readonlyEntered==b.readonlyEntered&&readonly==b.readonly&&saved==b.saved&&insertionSet==b.insertionSet;}};
template<class D>Result Run(bool insert,int flags,Sci::Position position,Sci::Position length,int action,int failure) {
	D d;Result r{};int eventCount=0;bool recursive=false;
	d.cb.readonly=flags&1;d.cb.collect=flags&2;d.cb.redo=flags&4;d.cb.saved=flags&8;d.cb.sequence=flags&16;d.enteredModification=flags&32;d.enteredReadOnlyCount=flags&64;d.insertion="previous replacement";d.insertionSet=true;
	d.event=[&](int op,Sci::Position a,Sci::Position b){r.events.emplace_back(op,0,a,b,d.endStyled,d.enteredModification,d.enteredReadOnlyCount,std::string());if(eventCount++==failure)throw std::runtime_error("failure");if(op==4&&action==1)d.cb.readonly=false;if(op==4&&action==2&&!recursive){recursive=true;d.CheckReadOnly();recursive=false;}};
	d.cb.event=d.event;
	d.modified=[&](DocModification m){const int flags=static_cast<int>(m.modificationType);r.events.emplace_back(2,flags,m.position,m.length,d.endStyled,d.enteredModification,d.enteredReadOnlyCount,m.text?std::string(m.text,static_cast<size_t>(m.length)):std::string());if(eventCount++==failure)throw std::runtime_error("failure");if(m.modificationType==ModificationFlags::InsertCheck){if(action==3){d.insertion="x\nyz";d.insertionSet=true;}if(action==4){d.insertion.clear();d.insertionSet=true;}}if(action==5&&!recursive){recursive=true;const bool removed=d.DeleteChars(0,1);const auto added=d.InsertString(0,"k",1);r.events.emplace_back(7,removed,added,0,d.endStyled,d.enteredModification,d.enteredReadOnlyCount,std::string());recursive=false;}if(action==6)d.cb.readonly=true;if(action==7)d.cb.collect=false;};
	try{r.result=insert?d.InsertString(position,"Q\nR",length):d.DeleteChars(position,length);}catch(const std::exception &e){r.error=e.what();}
	r.bytes=d.cb.bytes;r.insertion=d.insertion;r.end=d.endStyled;r.entered=d.enteredModification;r.readonlyEntered=d.enteredReadOnlyCount;r.readonly=d.cb.readonly;r.saved=d.cb.saved;r.insertionSet=d.insertionSet;return r;
}
template<class D>Result RunControl(int action,int failure){D d;Result r{};d.cb.depth=action%3;d.event=[&](int op,Sci::Position a,Sci::Position b){r.events.emplace_back(op,0,a,b,d.endStyled,0,0,std::string());if(op==failure)throw std::runtime_error("failure");};d.cb.event=d.event;try{if(action<3)d.EndUndoAction();else d.SetSavePoint();}catch(const std::exception &e){r.error=e.what();}r.result=d.cb.depth;r.saved=d.cb.saved;return r;}
}
extern "C" bool notex_compare_document_mutation_reference(){
	size_t count=0;
	for(bool insert:{false,true})for(int flags=0;flags<128;++flags)for(Sci::Position position:{Sci::Position(-1),Sci::Position(0),Sci::Position(4),Sci::Position(8),Sci::Position(9)})for(Sci::Position length=-1;length<4;++length)for(int action=0;action<8;++action)for(int failure=-1;failure<9;++failure){
		if(!(Run<Original::Document>(insert,flags,position,length,action,failure)==Run<Port::Document>(insert,flags,position,length,action,failure))){std::fprintf(stderr,"document mutation mismatch %d %d %lld %lld %d %d\n",insert,flags,(long long)position,(long long)length,action,failure);return false;}++count;
	}
	for(int action=0;action<6;++action)for(int failure:{-1,3,8,9}){if(!(RunControl<Original::Document>(action,failure)==RunControl<Port::Document>(action,failure)))return false;++count;}
	std::printf("document mutation original differential passed: %zu cases\n",count);return true;
}
