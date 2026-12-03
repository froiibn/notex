#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <memory>
#include <vector>
namespace Sci{using Line=ptrdiff_t;}
namespace NotexPerLineAnnotationFixture{
static std::vector<int>trace;static int event=0,failAt=0;
struct Fault{~Fault(){trace.push_back(99);}};
void Touch(int op){trace.push_back(op);if(++event==failAt)throw Fault();}
struct AnnotationHeader{short style,lines;int length;};constexpr int IndividualStyles=0x100;
struct Records{std::vector<std::unique_ptr<char[]>>v;ptrdiff_t Length()const noexcept{return static_cast<ptrdiff_t>(v.size());}auto&operator[](ptrdiff_t i){return v.at(i);}const auto&operator[](ptrdiff_t i)const{return v.at(i);}void EnsureLength(ptrdiff_t n){Touch(1);if(n>Length())v.resize(n);}void Insert(ptrdiff_t p,std::unique_ptr<char[]>value){Touch(2);if(p>=0&&p<=Length())v.insert(v.begin()+p,std::move(value));}void InsertEmpty(ptrdiff_t p,ptrdiff_t n){Touch(3);if(n>0&&p>=0&&p<=Length()){for(ptrdiff_t i=0;i<n;++i)v.insert(v.begin()+p,nullptr);}}void Delete(ptrdiff_t p){Touch(4);if(p>=0&&p<Length())v.erase(v.begin()+p);}};
#define NOTEX_ANNOTATION_CLASS \
struct LineAnnotation{Records annotations;bool Empty()const noexcept;void InsertLine(ptrdiff_t);void InsertLines(ptrdiff_t,ptrdiff_t);void RemoveLine(ptrdiff_t);bool MultipleStyles(ptrdiff_t)const noexcept;int Style(ptrdiff_t)const noexcept;const char*Text(ptrdiff_t)const noexcept;const unsigned char*Styles(ptrdiff_t)const noexcept;int Length(ptrdiff_t)const noexcept;int Lines(ptrdiff_t)const noexcept;};
namespace Original{NOTEX_ANNOTATION_CLASS
#include "notex_reference_per_line_annotation_control.inc"
}
namespace Port{NOTEX_ANNOTATION_CLASS
#include "notex_per_line_annotation_control_adapter.inc"
}
#undef NOTEX_ANNOTATION_CLASS
template<class A>void Configure(A&a,int count,int seed){a.annotations.v.resize(count);for(int i=0;i<count;++i){if((i+seed)%3==0)continue;auto memory=std::make_unique<char[]>(64);for(int j=0;j<64;++j)memory[j]=static_cast<char>(i*19+j+seed);const short styles[]={-32768,-1,0,255,256,32767};const short rows[]={-32768,-1,0,1,7,32767};const int lengths[]={-3,0,1,7,15};AnnotationHeader header{styles[(i+seed)%6],rows[(i*3+seed)%6],lengths[(i+seed)%5]};std::memcpy(memory.get(),&header,sizeof(header));a.annotations.v[i]=std::move(memory);}}
template<class A>ptrdiff_t TextOffset(const A&a,ptrdiff_t line,bool styles){const auto*p=styles?reinterpret_cast<const char*>(a.Styles(line)):a.Text(line);return p?p-a.annotations[line].get():-1000;}
template<class A,class B>bool SameQueries(const A&a,const B&b){if(a.Empty()!=b.Empty()||a.annotations.Length()!=b.annotations.Length())return false;for(ptrdiff_t line=-3;line<a.annotations.Length()+4;++line){if(a.MultipleStyles(line)!=b.MultipleStyles(line)||a.Style(line)!=b.Style(line)||a.Length(line)!=b.Length(line)||a.Lines(line)!=b.Lines(line)||TextOffset(a,line,false)!=TextOffset(b,line,false)||TextOffset(a,line,true)!=TextOffset(b,line,true))return false;}return true;}
struct Outcome{bool failed=false;std::vector<int>trace;std::vector<std::vector<char>>records;};
template<class A>Outcome Mutate(int count,int seed,int method,ptrdiff_t line,ptrdiff_t lines,int fault){A a;Configure(a,count,seed);trace.clear();event=0;failAt=fault;Outcome out{};try{if(method==0)a.InsertLine(line);else if(method==1)a.InsertLines(line,lines);else a.RemoveLine(line);}catch(const Fault&){out.failed=true;}failAt=0;for(const auto&record:a.annotations.v){if(record)out.records.emplace_back(record.get(),record.get()+64);else out.records.emplace_back();}out.trace=trace;return out;}
extern "C" bool notex_compare_per_line_annotation_control_reference(){size_t cases=0;
 for(int sample=0;sample<256;++sample){Original::LineAnnotation a;Port::LineAnnotation b;Configure(a,sample%21,sample);Configure(b,sample%21,sample);if(!SameQueries(a,b))return false;++cases;}
 for(int count=0;count<17;++count)for(int method=0;method<3;++method)for(ptrdiff_t line=-2;line<count+5;++line)for(ptrdiff_t lines:{-2,0,1,3})for(int fault=0;fault<4;++fault){const auto a=Mutate<Original::LineAnnotation>(count,count,method,line,lines,fault);const auto b=Mutate<Port::LineAnnotation>(count,count,method,line,lines,fault);if(a.failed!=b.failed||a.trace!=b.trace||a.records!=b.records){std::fprintf(stderr,"PerLine annotation mutation mismatch count=%d method=%d line=%lld fault=%d\n",count,method,static_cast<long long>(line),fault);return false;}++cases;}
 std::printf("PerLine annotation genuine record/pointer/fault differential passed: %zu cases\n",cases);return true;}
}
