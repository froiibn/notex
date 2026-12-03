#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <memory>
#include <stdexcept>
#include <vector>
extern "C" size_t notex_native_storage_width(bool)noexcept;
extern "C" ptrdiff_t notex_contraction_initial_lines()noexcept;
extern "C" bool notex_contraction_native_flag(int)noexcept;
extern "C" void notex_contraction_storage_sequence(void*,void(*)(void*,int,ptrdiff_t),ptrdiff_t,bool);
extern "C" bool notex_decoration_native_empty(const void*,ptrdiff_t(*)(const void*)noexcept,bool(*)(const void*)noexcept)noexcept;
extern "C" void notex_decoration_native_view(void*,size_t,void(*)(void*,size_t)noexcept)noexcept;
namespace NotexStorageAdapterFixture{
static std::vector<int64_t> trace;
static int event=0,failAt=0;
struct Field{
 int id;void Touch(int op,int64_t pos,int64_t value){trace.insert(trace.end(),{id,op,pos,value});if(++event==failAt)throw std::runtime_error("typed storage fault");}
 template<class T>void InsertSpace(T pos,int length){Touch(0,pos,length);}template<class T>void SetValueAt(T pos,int value){Touch(1,pos,value);}template<class T>void SetValueAt(T pos,std::nullptr_t){Touch(2,pos,0);}template<class T>void DeleteRange(T pos,int length){Touch(3,pos,length);}template<class T>void DeletePosition(T pos){Touch(4,pos,0);}
};
struct Operations{void(*insert)(void*,ptrdiff_t);void(*remove)(void*,ptrdiff_t);};
template<class Line>struct Original{Field visible{0},expanded{1},heights{2},foldTexts{3};static Original&Write(void*p){return *static_cast<Original*>(p);}static Operations Ops(){return{
#include "notex_reference_contraction_storage_sequence.inc"
};}};
template<class Line>struct Port{Field visible{0},expanded{1},heights{2},foldTexts{3};static Port&Write(void*p){return *static_cast<Port*>(p);}static Operations Ops(){return{
#include "notex_contraction_storage_sequence.inc"
};}};
struct MockRuns{ptrdiff_t count;bool same;mutable unsigned calls=0;ptrdiff_t Runs()const noexcept{++calls;return count;}bool AllSameAs(int value)const noexcept{calls+=10+value;return same;}};
template<class P,class V>using RunStyles=MockRuns;
namespace OriginalEmpty{template<class Position>struct Decoration{MockRuns runs;
#include "notex_reference_decoration_empty.inc"
};}
namespace PortEmpty{template<class Position>struct Decoration{MockRuns runs;
#include "notex_decoration_empty.inc"
};}
struct Left{virtual ~Left()=default;intptr_t data=7;};struct Base{virtual ~Base()=default;};struct NativeDecoration:Left,Base{};
struct DecorationEntry{void*decoration;int indicator;};using DecorationView=std::vector<const Base*>;
void OriginalView(DecorationView&view,const DecorationEntry*entries,size_t count){view.resize(count);
#include "notex_reference_decoration_view.inc"
}
void PortView(DecorationView&view,const DecorationEntry*entries,size_t count){view.resize(count);
#include "notex_decoration_view.inc"
}
template<class Line>bool Sequence(bool insert,ptrdiff_t line,int fault){Original<Line>a;Port<Line>b;failAt=fault;event=0;trace.clear();bool ae=false,be=false;try{auto ops=a.Ops();(insert?ops.insert:ops.remove)(&a,line);}catch(const std::runtime_error&){ae=true;}auto expected=trace;event=0;trace.clear();try{auto ops=b.Ops();(insert?ops.insert:ops.remove)(&b,line);}catch(const std::runtime_error&){be=true;}return ae==be&&trace==expected;}
extern "C" bool notex_compare_storage_adapter_control_reference(){size_t cases=0;
 for(auto line:{ptrdiff_t(-1),ptrdiff_t(0),ptrdiff_t(1),ptrdiff_t(INT64_C(1)<<35)})for(bool insert:{false,true})for(int fault=0;fault<14;++fault){if(!Sequence<int>(insert,line,fault)||!Sequence<ptrdiff_t>(insert,line,fault))return false;++cases;}
 for(ptrdiff_t runs=-100;runs<100;++runs)for(bool same:{false,true}){OriginalEmpty::Decoration<int>a{{runs,same}};PortEmpty::Decoration<int>b{{runs,same}};if(a.Empty()!=b.Empty()||a.runs.calls!=b.runs.calls)return false;++cases;}
 std::vector<NativeDecoration>objects(128);std::vector<DecorationEntry>entries;for(auto&object:objects)entries.push_back({&object,3});for(size_t count=0;count<=objects.size();++count){DecorationView a,b;OriginalView(a,entries.data(),count);PortView(b,entries.data(),count);if(a!=b)return false;for(size_t i=0;i<count;++i)if(b[i]!=static_cast<Base*>(&objects[i]))return false;++cases;}
 if(notex_native_storage_width(false)!=4||notex_native_storage_width(true)!=sizeof(ptrdiff_t)||notex_contraction_initial_lines()!=1)return false;
 for(int value=-128;value<256;++value)if(notex_contraction_native_flag(value)!=(value==1))return false;
 std::printf("Storage adapter original sequence/pointer/exception differential passed: %zu cases\n",cases);return true;
}
}
