#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <stdexcept>
#include <vector>
#include "ScintillaTypes.h"
namespace Sci{using Line=ptrdiff_t;}
namespace NotexPerLineIntFixture{
using Scintilla::FoldLevel;
static std::vector<int>trace;static int event=0,failAt=0;
struct Fault{~Fault(){trace.push_back(99);}};
void Touch(int op){trace.push_back(op);if(++event==failAt)throw Fault();}
struct Values{std::vector<int>v;ptrdiff_t Length()const noexcept{return static_cast<ptrdiff_t>(v.size());}int&operator[](ptrdiff_t i){return v.at(i);}const int&operator[](ptrdiff_t i)const{return v.at(i);}void EnsureLength(ptrdiff_t n){Touch(1);if(n>Length())v.resize(n);}void Insert(ptrdiff_t p,int value){Touch(2);if(p>=0&&p<=Length())v.insert(v.begin()+p,value);}void InsertValue(ptrdiff_t p,ptrdiff_t n,int value){Touch(3);if(n>0&&p>=0&&p<=Length())v.insert(v.begin()+p,n,value);}void Delete(ptrdiff_t p){Touch(4);if(p>=0&&p<Length())v.erase(v.begin()+p);}};
#define NOTEX_PER_LINE_INT_CLASSES \
struct LineLevels{Values levels;void InsertLine(ptrdiff_t);void InsertLines(ptrdiff_t,ptrdiff_t);void ExpandLevels(ptrdiff_t);int SetLevel(ptrdiff_t,int,ptrdiff_t);int GetLevel(ptrdiff_t)const noexcept;Scintilla::FoldLevel GetFoldLevel(ptrdiff_t)const noexcept;}; \
struct LineState{Values lineStates;void InsertLine(ptrdiff_t);void InsertLines(ptrdiff_t,ptrdiff_t);void RemoveLine(ptrdiff_t);int SetLineState(ptrdiff_t,int,ptrdiff_t);int GetLineState(ptrdiff_t);};
namespace Original{NOTEX_PER_LINE_INT_CLASSES
#include "notex_reference_per_line_int_control.inc"
}
namespace Port{NOTEX_PER_LINE_INT_CLASSES
#include "notex_per_line_int_control_adapter.inc"
}
#undef NOTEX_PER_LINE_INT_CLASSES
struct Result{std::vector<int>trace,values;int result=0;bool failed=false;};
template<class Levels,class State>Result Run(int method,int count,ptrdiff_t line,int fault,uint64_t seed){
 Levels levels;State state;for(int i=0;i<count;++i){const int value=0x400+static_cast<int>((seed>>(i%32))&0x3fff);levels.levels.v.push_back(value);state.lineStates.v.push_back(value);}trace.clear();event=0;failAt=fault;Result out{};const ptrdiff_t lines=count?count-1:10;const int value=static_cast<int>(seed);const ptrdiff_t insert=1+(seed>>32)%4;
 try{switch(method){case 0:levels.InsertLine(line);break;case 1:levels.InsertLines(line,insert);break;case 2:levels.ExpandLevels(static_cast<ptrdiff_t>((seed>>24)%24)-1);break;case 3:out.result=levels.SetLevel(line,value,lines);break;case 4:out.result=levels.GetLevel(line);break;case 5:out.result=static_cast<int>(levels.GetFoldLevel(line));break;case 6:state.InsertLine(line);break;case 7:state.InsertLines(line,insert);break;case 8:state.RemoveLine(line);break;case 9:out.result=state.SetLineState(line,value,lines);break;default:out.result=state.GetLineState(line);break;}}catch(const Fault&){out.failed=true;}
 failAt=0;out.values=method<=5?levels.levels.v:state.lineStates.v;out.trace=trace;return out;
}
extern "C" bool notex_compare_per_line_int_control_reference(){size_t cases=0;uint64_t seed=5993;
 for(int method=0;method<11;++method)for(int count=0;count<24;++count)for(ptrdiff_t line=-2;line<count+4;++line)for(int fault=0;fault<5;++fault){
  if((method==0||method==1||method==6||method==7)&&count>0&&line<0)continue;
  seed=seed*6364136223846793005ULL+1442695040888963407ULL;const auto a=Run<Original::LineLevels,Original::LineState>(method,count,line,fault,seed);const auto b=Run<Port::LineLevels,Port::LineState>(method,count,line,fault,seed);if(a.failed!=b.failed||a.result!=b.result||a.values!=b.values||a.trace!=b.trace){std::fprintf(stderr,"PerLine int mismatch method=%d count=%d line=%lld fault=%d\n",method,count,static_cast<long long>(line),fault);return false;}++cases;
 }
 std::printf("PerLine fold/state genuine controller fault differential passed: %zu cases\n",cases);return true;}
}
