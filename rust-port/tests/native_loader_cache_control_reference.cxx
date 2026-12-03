#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <functional>
#include <memory>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>
#include "scintilla_ffi_exceptions.h"
#include "scintilla_position_cache_ffi.h"
namespace Sci{using Position=ptrdiff_t;}
namespace NotexUtf8LoaderTypes{
enum class DocumentOption{Default=0,StylesNone=1,TextLarge=0x100};enum class Status{Failure=1};enum class EndOfLine{CrLf,Lf,Cr};
}
extern "C" size_t notex_position_native_hash(size_t,size_t,bool)noexcept;
extern "C" bool notex_position_surface_measure(void*,bool,bool(*)(void*,unsigned)noexcept)noexcept;
namespace NotexLoaderCacheFixture{
struct Trace{std::array<int,128>v{};size_t size=0;bool operator==(const Trace&o)const{if(size!=o.size)return false;for(size_t i=0;i<size;++i)if(v[i]!=o.v[i])return false;return true;}};
static Trace trace;static int failAt=0,event=0;
void Note(int op)noexcept{trace.v[trace.size++]=op;}
struct Fault{~Fault(){Note(99);}};
void Touch(int op){Note(op);if(++event==failAt)throw Fault();}
struct DocState{int option=0,refs=0;bool undo=false;intptr_t capacity=0;int eol=0,history=0,saves=0,converted=0;std::string text;bool operator==(const DocState&o)const{return option==o.option&&refs==o.refs&&undo==o.undo&&capacity==o.capacity&&eol==o.eol&&history==o.history&&saves==o.saves&&converted==o.converted&&text==o.text;}};
static DocState destroyed;
struct Left{virtual ~Left()noexcept=default;intptr_t padding=19;};
struct ILoader{virtual ~ILoader()noexcept=default;virtual int AddData(const char*,ptrdiff_t)=0;virtual void*ConvertToDocument()=0;virtual int Release()=0;};
struct IDocumentEditable{virtual ~IDocumentEditable()noexcept=default;virtual int Release()=0;};
struct Document:Left,ILoader,IDocumentEditable{
 DocState state;NotexUtf8LoaderTypes::EndOfLine eolMode{};
 explicit Document(NotexUtf8LoaderTypes::DocumentOption option){Touch(1);state.option=static_cast<int>(option);}
 ~Document()noexcept override{state.eol=static_cast<int>(eolMode);destroyed=state;Note(90);}
 DocState Snapshot()const{auto s=state;s.eol=static_cast<int>(eolMode);return s;}
 void Allocate(ptrdiff_t capacity){Touch(2);state.capacity=capacity;}
 void SetUndoCollection(bool value){Touch(value?13:3);state.undo=value;}
 void AddRef(){Touch(4);++state.refs;}
 void DeleteUndoHistory(){Touch(5);++state.history;}
 void SetSavePoint(){Touch(6);++state.saves;}
 int AddData(const char*data,ptrdiff_t length)override{Touch(8);state.text.append(data,static_cast<size_t>(length));return 42;}
 void*ConvertToDocument()override{Touch(7);++state.converted;return static_cast<IDocumentEditable*>(this);}
 int Release()override{Touch(9);--state.refs;return state.refs;}
};
#define Scintilla NotexUtf8LoaderTypes
#define notex_utf8_loader_create notex_fixture_before_loader_create
#define notex_utf8_loader_append notex_fixture_before_loader_append
#define notex_utf8_loader_finish notex_fixture_before_loader_finish
#define notex_utf8_loader_discard notex_fixture_before_loader_discard
#define notex_utf8_loaded_document_release notex_fixture_before_loaded_release
namespace Before{
#include "notex_reference_utf8_loader_control.inc"
}
#undef notex_utf8_loader_create
#undef notex_utf8_loader_append
#undef notex_utf8_loader_finish
#undef notex_utf8_loader_discard
#undef notex_utf8_loaded_document_release
#define notex_utf8_loader_create notex_fixture_port_loader_create
#define notex_utf8_loader_append notex_fixture_port_loader_append
#define notex_utf8_loader_finish notex_fixture_port_loader_finish
#define notex_utf8_loader_discard notex_fixture_port_loader_discard
#define notex_utf8_loaded_document_release notex_fixture_port_loaded_release
namespace Port{
#include "notex_utf8_loader_control_methods.inc"
}
#undef notex_utf8_loader_create
#undef notex_utf8_loader_append
#undef notex_utf8_loader_finish
#undef notex_utf8_loader_discard
#undef notex_utf8_loaded_document_release
#undef Scintilla
struct Outcome{Trace trace;DocState live,dead;bool pointer=false,adjusted=false;int status=0;};
Outcome LoaderCase(bool port,int method,int fault,bool unstyled,unsigned char eol){
 Outcome out{};failAt=0;event=0;trace={};destroyed={};
 if(method==0){failAt=fault;ILoader*loader=port?Port::notex_fixture_port_loader_create(173,unstyled):Before::notex_fixture_before_loader_create(173,unstyled);out.pointer=loader!=nullptr;if(loader){auto*d=dynamic_cast<Document*>(loader);if(!d)throw std::runtime_error("incorrect loader base pointer");out.adjusted=static_cast<void*>(loader)!=static_cast<void*>(d);out.live=d->Snapshot();failAt=0;delete d;}}
 else{
  auto d=std::make_unique<Document>(NotexUtf8LoaderTypes::DocumentOption::Default);ILoader*loader=d.get();IDocumentEditable*loaded=d.get();trace={};event=0;failAt=fault;
  switch(method){case 1:out.status=port?Port::notex_fixture_port_loader_append(loader,"abc",3):Before::notex_fixture_before_loader_append(loader,"abc",3);break;case 2:{auto*r=port?Port::notex_fixture_port_loader_finish(loader,eol):Before::notex_fixture_before_loader_finish(loader,eol);out.pointer=r!=nullptr;out.adjusted=r==static_cast<void*>(loaded);break;}case 3:if(port)Port::notex_fixture_port_loader_discard(loader);else Before::notex_fixture_before_loader_discard(loader);break;default:if(port)Port::notex_fixture_port_loaded_release(loaded);else Before::notex_fixture_before_loaded_release(loaded);break;}
  failAt=0;out.live=d->Snapshot();
 }
 out.dead=destroyed;out.trace=trace;failAt=0;return out;
}
struct Surface{bool fail=false;std::vector<unsigned>calls;void Measure(unsigned method,std::string_view text,double*positions){calls.push_back(method);if(fail)throw Fault();for(size_t i=0;i<text.size();++i)positions[i]=i+method+1;}void MeasureWidths(const void*,std::string_view s,double*p){Measure(0,s,p);}void MeasureWidthsUTF8(const void*,std::string_view s,double*p){Measure(1,s,p);}};
struct Context{Surface*surface;const void*font;std::exception_ptr failure;};
bool BeforeMeasure(void*state,const PositionCacheRequest*input)noexcept{
#include "notex_reference_position_surface_measure.inc"
}
bool PortMeasure(void*state,const PositionCacheRequest*input)noexcept{
#include "notex_position_surface_measure.inc"
}
extern "C" bool notex_compare_loader_cache_control_reference(){size_t cases=0;
 for(int method=0;method<5;++method)for(int fault=0;fault<10;++fault)for(bool unstyled:{false,true})for(unsigned char eol:{0,1,2,255}){
  const auto a=LoaderCase(false,method,fault,unstyled,eol);const auto b=LoaderCase(true,method,fault,unstyled,eol);if(!(a.trace==b.trace)||!(a.live==b.live)||!(a.dead==b.dead)||a.pointer!=b.pointer||a.adjusted!=b.adjusted||a.status!=b.status){std::fprintf(stderr,"Loader ownership/fault mismatch method=%d fault=%d unstyled=%d eol=%u\n",method,fault,unstyled,eol);for(size_t j=0;j<a.trace.size;++j)std::fprintf(stderr,"a%d,",a.trace.v[j]);for(size_t j=0;j<b.trace.size;++j)std::fprintf(stderr,"b%d,",b.trace.v[j]);std::fprintf(stderr,"\n");return false;}++cases;
 }
 uint64_t random=3993;for(int i=0;i<100000;++i){random=random*6364136223846793005ULL+1442695040888963407ULL;std::string text(reinterpret_cast<const char*>(&random),sizeof(random));const unsigned id=static_cast<unsigned>(random>>32);for(bool unicode:{false,true}){const size_t hash=std::hash<std::string_view>{}(text),style=std::hash<unsigned>{}(id);if(notex_position_native_hash(hash,style,unicode)!=(hash^(style<<1)^static_cast<size_t>(unicode))){std::fprintf(stderr,"hash mismatch %d unicode=%d\n",i,unicode);return false;}}++cases;}
 for(bool unicode:{false,true})for(bool fail:{false,true})for(size_t len=0;len<16;++len){Surface a,b;a.fail=b.fail=fail;Context ac{&a,nullptr,{}},bc{&b,nullptr,{}};std::array<double,16>x{},y{};PositionCacheRequest ar{"abcdefghijklmnop",len,x.data(),0,unicode,false,0},br=ar;br.positions=y.data();trace={};const auto av=BeforeMeasure(&ac,&ar);const auto bv=PortMeasure(&bc,&br);if(av!=bv||a.calls!=b.calls||x!=y||static_cast<bool>(ac.failure)!=static_cast<bool>(bc.failure)){std::fprintf(stderr,"measure mismatch unicode=%d fail=%d len=%zu ret=%d/%d calls=%zu/%zu\n",unicode,fail,len,av,bv,a.calls.size(),b.calls.size());return false;}++cases;}
 std::printf("Loader and cache native-adapter fault/lifetime/hash differential passed: %zu cases\n",cases);return true;}
}
