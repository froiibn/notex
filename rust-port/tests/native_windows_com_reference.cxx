#define NOMINMAX
#include <windows.h>
#include <ole2.h>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <functional>
#include <new>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
namespace NotexWindowsComFixture{
enum class Status{Ok,Bad=1,Failure=1,BadAlloc=2};
std::function<void(int,int)> event;
#define DECLARE_COM struct FormatEnumerator{ULONG pos=0,ref=0;std::vector<CLIPFORMAT> formats;FormatEnumerator(ULONG p,const CLIPFORMAT *f,size_t n):pos(p),formats(f,f+n){event(0,static_cast<int>(n));}ULONG AddRef(){++ref;event(1,ref);return ref;}HRESULT QueryInterface(REFIID,PVOID *);HRESULT Clone(IEnumFORMATETC **);};struct ScintillaWin{int dt=1,ds=2,dob=3;Status errorStatus=Status::Ok;HRESULT QueryInterface(REFIID,PVOID *);};struct DataObject{ScintillaWin *sci;HRESULT EnumFormatEtc(DWORD,IEnumFORMATETC **);};
namespace Original{DECLARE_COM
#include "notex_reference_windows_com.inc"
}
namespace Port{DECLARE_COM
#include "notex_windows_com_adapter.inc"
}
struct Result{HRESULT status=S_OK;int pointer=0,ref=0,error=0;std::vector<CLIPFORMAT> formats;std::vector<std::pair<int,int>> events;std::string exception;bool operator==(const Result &b)const{return status==b.status&&pointer==b.pointer&&ref==b.ref&&error==b.error&&formats==b.formats&&events==b.events&&exception==b.exception;}};
template<class W,class F,class O>Result Run(int kind,GUID guid,DWORD direction,int failure){Result r;event=[&](int op,int value){r.events.emplace_back(op,value);if(op==0&&failure==1)throw std::bad_alloc();if(op==0&&failure==2)throw std::runtime_error("enumerator constructor");};W w;
 try{switch(kind){case 0:{void *pointer=reinterpret_cast<void *>(19);r.status=w.QueryInterface(guid,&pointer);r.pointer=pointer==nullptr?0:pointer==&w.dt?1:pointer==&w.ds?2:pointer==&w.dob?3:-1;break;}case 1:{const CLIPFORMAT formats[]={3,5,13};F f(17,formats,3);void *pointer=reinterpret_cast<void *>(19);r.status=f.QueryInterface(guid,&pointer);r.pointer=pointer==&f?1:pointer?2:0;r.ref=f.ref;break;}case 2:{const CLIPFORMAT formats[]={3,5,13};event=[](int,int){};F f(17,formats,3);event=[&](int op,int value){r.events.emplace_back(op,value);if(op==0&&failure==1)throw std::bad_alloc();if(op==0&&failure==2)throw std::runtime_error("enumerator constructor");};IEnumFORMATETC *pointer=reinterpret_cast<IEnumFORMATETC *>(19);r.status=f.Clone(&pointer);r.pointer=pointer==reinterpret_cast<IEnumFORMATETC *>(19)?-1:pointer?1:0;if(r.pointer==1){auto *p=reinterpret_cast<F *>(pointer);r.ref=p->ref;r.formats=p->formats;r.error=p->pos;delete p;}break;}case 3:{O object{&w};IEnumFORMATETC *pointer=reinterpret_cast<IEnumFORMATETC *>(19);r.status=object.EnumFormatEtc(direction,&pointer);r.pointer=pointer==reinterpret_cast<IEnumFORMATETC *>(19)?-1:pointer?1:0;if(r.pointer==1){auto *p=reinterpret_cast<F *>(pointer);r.ref=p->ref;r.formats=p->formats;delete p;}r.error=static_cast<int>(w.errorStatus);break;}}}catch(const std::exception &e){r.exception=e.what();}return r;}
extern "C" bool notex_compare_windows_com_reference(){size_t cases=0;std::vector<GUID> guids={IID_IUnknown,IID_IDropSource,IID_IDropTarget,IID_IDataObject,IID_IEnumFORMATETC};const auto originals=guids;for(auto g:originals)for(size_t byte=0;byte<sizeof(GUID);++byte){reinterpret_cast<unsigned char *>(&g)[byte]^=0x37;guids.push_back(g);}uint32_t random=17;for(int i=0;i<3000;++i){GUID g{};for(size_t index=0;index<sizeof(g);++index){random=random*1664525+1013904223;reinterpret_cast<unsigned char *>(&g)[index]=static_cast<unsigned char>(random>>24);}guids.push_back(g);}
 for(int kind=0;kind<4;++kind)for(auto g:guids)for(DWORD direction:{DWORD(0),DWORD(1),DWORD(2),DWORD(0xffffffff)})for(int failure=0;failure<3;++failure){if(!(Run<Original::ScintillaWin,Original::FormatEnumerator,Original::DataObject>(kind,g,direction,failure)==Run<Port::ScintillaWin,Port::FormatEnumerator,Port::DataObject>(kind,g,direction,failure))){std::fprintf(stderr,"COM policy mismatch kind=%d direction=%lu failure=%d GUID=%lx\n",kind,direction,failure,g.Data1);
 return false;
 }++cases;
 }std::printf("Windows COM interface/enum status original differential passed: %zu cases\n",cases);
 return true;
 }
}

