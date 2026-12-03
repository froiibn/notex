#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <functional>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
#define SCI_METHOD
namespace Sci {using Position=ptrdiff_t;}
namespace {
enum class Status:int {Ok=0};
enum class ModificationFlags {InsertText=1,DeleteText=2};
bool FlagSet(ModificationFlags a,ModificationFlags b){return (static_cast<int>(a)&static_cast<int>(b))!=0;}
struct DocModification {ModificationFlags modificationType;Sci::Position position,length;};
using Event=std::tuple<int,int,intptr_t,Sci::Position,Sci::Position>;
struct Watcher {
	int id=0;std::function<void(int,int,void *,Sci::Position,Sci::Position)> notify;
	template<class D>void NotifyModifyAttempt(D *,void *user){notify(0,id,user,0,0);}
	template<class D>void NotifySavePoint(D *,void *user,bool save){notify(1,id,user,save,0);}
	template<class D>void NotifyGroupCompleted(D *,void *user)noexcept{notify(2,id,user,0,0);}
	template<class D>void NotifyModified(D *,DocModification m,void *user){notify(3,id,user,m.position,m.length);}
	template<class D>void NotifyErrorOccurred(D *,void *user,Status status){notify(4,id,user,static_cast<int>(status),0);}
	template<class D>void NotifyDeleted(D *,void *user)noexcept{notify(5,id,user,0,0);}
};
using DocWatcher=Watcher;
struct WatcherWithUserData {Watcher *watcher;void *userData;WatcherWithUserData(Watcher *w,void *u)noexcept:watcher(w),userData(u){}bool operator==(const WatcherWithUserData &b)const noexcept{return watcher==b.watcher&&userData==b.userData;}};
struct Decoration {std::function<void(int,Sci::Position,Sci::Position)> notify;void InsertSpace(Sci::Position p,Sci::Position n){notify(6,p,n);}void DeleteRange(Sci::Position p,Sci::Position n){notify(7,p,n);}};
struct Base {std::vector<WatcherWithUserData> watchers;Decoration *decorations=nullptr;};
#define DECLARE_DOCUMENT struct Document:Base {~Document();bool AddWatcher(DocWatcher *,void *);bool RemoveWatcher(DocWatcher *,void *)noexcept;void NotifyModifyAttempt();void NotifySavePoint(bool);void NotifyGroupCompleted()noexcept;void NotifyModified(DocModification);void SetErrorStatus(int);};
namespace Original {DECLARE_DOCUMENT
#include "notex_reference_document_watchers.inc"
}
namespace Port {DECLARE_DOCUMENT
#include "notex_document_watchers_adapter.inc"
}
struct Result {std::vector<Event> events;std::vector<bool> accepted;std::vector<std::pair<int,intptr_t>> identities;std::string error;bool operator==(const Result &b)const{return events==b.events&&accepted==b.accepted&&identities==b.identities&&error==b.error;}};
template<class D>Result Run(int initial,int kind,int flags,int action,int failure) {
	Result result;Watcher watchers[4];Decoration decorations;int recursion=0;
	{
	 D document;document.decorations=&decorations;document.watchers.reserve(16);
	 for(int i=0;i<4;++i){watchers[i].id=i;watchers[i].notify=[&,i](int operation,int id,void *user,Sci::Position p,Sci::Position n){result.events.emplace_back(operation,id,reinterpret_cast<intptr_t>(user),p,n);if(operation!=5&&operation!=2&&i==failure)throw std::runtime_error("watcher");if(operation!=5&&i==0&&action==1&&document.watchers.size()>1)document.watchers[1].userData=reinterpret_cast<void *>(77);if(operation!=5&&operation!=2&&action==2&&recursion==0){++recursion;document.NotifySavePoint(false);--recursion;}};}
	 decorations.notify=[&](int op,Sci::Position p,Sci::Position n){result.events.emplace_back(op,-1,0,p,n);if(failure==4)throw std::runtime_error("decoration");if(action==3)document.AddWatcher(watchers+3,reinterpret_cast<void *>(33));};
	 for(int i=0;i<initial;++i)document.watchers.emplace_back(watchers+(i%3),reinterpret_cast<void *>(static_cast<intptr_t>(i%2)));
	 for(int i=0;i<4;++i){result.accepted.push_back(document.AddWatcher(watchers+i,reinterpret_cast<void *>(1)));result.accepted.push_back(document.AddWatcher(watchers+i,reinterpret_cast<void *>(1)));}
	 if(action==4)for(int i=0;i<4;++i){result.accepted.push_back(document.RemoveWatcher(watchers+i,reinterpret_cast<void *>(1)));result.accepted.push_back(document.RemoveWatcher(watchers+i,reinterpret_cast<void *>(1)));}
	 try{switch(kind){case 0:document.NotifyModifyAttempt();break;case 1:document.NotifySavePoint(flags&1);break;case 2:document.NotifyGroupCompleted();break;case 3:document.NotifyModified({static_cast<ModificationFlags>(flags),9,17});break;case 4:document.SetErrorStatus(flags-2);break;}}
	 catch(const std::exception &e){result.error=e.what();}
	 for(const auto &w:document.watchers)result.identities.emplace_back(w.watcher->id,reinterpret_cast<intptr_t>(w.userData));
	}
	return result;
}
}
extern "C" bool notex_compare_document_watchers_reference(){
	size_t count=0;
	for(int initial=0;initial<8;++initial)for(int kind=0;kind<5;++kind)for(int flags=0;flags<8;++flags)for(int action=0;action<5;++action)for(int failure=-1;failure<5;++failure){
		if(kind==2&&failure>=0&&failure<4)continue;
		if(!(Run<Original::Document>(initial,kind,flags,action,failure)==Run<Port::Document>(initial,kind,flags,action,failure))){std::fprintf(stderr,"watcher mismatch %d %d %d %d %d\n",initial,kind,flags,action,failure);return false;}++count;
	}
	std::printf("document watchers original differential passed: %zu cases\n",count);return true;
}
