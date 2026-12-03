#include <algorithm>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <limits>
#include <memory>
#include <string>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Position.h"
#include "UniConversion.h"
#include "notex_cell_position_residual_ffi.h"
namespace NotexCellPositionResidualReference {
using Scintilla::LineEndType;using Scintilla::FlagSet;using namespace Scintilla::Internal;using XYPOSITION=double;
static std::vector<std::pair<unsigned,Sci::Position>>events;
namespace Original {
#include "cell_position_residual_fixture.inc"
#include "notex_reference_cell_position_cell.inc"
#include "notex_reference_cell_position_point.inc"
}
namespace Port {
#include "cell_position_residual_fixture.inc"
#include "notex_cell_position_cell.inc"
#include "notex_cell_position_point.inc"
}
#define CHECK(x) do{if(!(x)){std::fprintf(stderr,"cell/position residual line %d: %s\n",__LINE__,#x);return false;}}while(0)
static bool Number(double a,double b){return (std::isnan(a)&&std::isnan(b))||std::memcmp(&a,&b,sizeof a)==0;}
static bool Run(){size_t cases=0;uint64_t seed=0x917283645;auto next=[&](){seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;return seed;};
 const std::string endings[]={"\r\n","\r","\n","\xc2\x85","\xe2\x80\xa8","\xe2\x80\xa9","\xc2","\xe2\x80","\xe2\x81\xa8","\x85","\n\r","\rX",""};
 for(int sample=0;sample<1024;sample++){
  const Sci::Position base=sample%7?0:(Sci::Position{1}<<34);std::string text;std::vector<Sci::Position>starts{base};
  for(int line=0;line<sample%31;line++){for(size_t i=0,n=next()%11;i<n;i++)text+=static_cast<char>(next());text+=endings[next()%std::size(endings)];starts.push_back(base+text.size());}
  for(int tail=0;tail<sample%17;tail++)text+=static_cast<char>(next());
  for(const auto mode:{LineEndType::Default,LineEndType::Unicode,static_cast<LineEndType>(3)}){
   Original::CellBuffer a{{text,base},starts,mode};Port::CellBuffer b{{text,base},starts,mode};
   for(int query=0;query<40;query++){const auto line=query<3?Sci::Line(query)-2:static_cast<Sci::Line>(next()%(starts.size()+4))-1;events.clear();const auto x=a.LineEnd(line);const auto trace=events;events.clear();const auto y=b.LineEnd(line);CHECK(x==y&&events==trace);cases++;}
   for(int query=-3;query<static_cast<int>(text.size())+3;query++){events.clear();const bool x=a.UTF8LineEndOverlaps(base+query);const auto trace=events;events.clear();const bool y=b.UTF8LineEndOverlaps(base+query);CHECK(x==y&&events==trace);cases++;}
  }
 }
 const double special[]={0.,-0.,1.,-1.,.25,1e20,std::numeric_limits<double>::infinity(),-std::numeric_limits<double>::infinity(),std::numeric_limits<double>::quiet_NaN()};
 for(int sample=0;sample<1024;sample++){
  const int lines=sample%43==0?2048:sample%23==0?0:sample%23==1?1:2+next()%31;std::vector<int>starts{0};for(int i=1;i<lines;i++)starts.push_back(starts.back()+next()%17);
  const int total=starts.back()+next()%12;const int before=std::max(0,total-static_cast<int>(next()%7));const double indent=sample%3?double(next()%64)/4:special[next()%std::size(special)];const double factor=sample%5?1.:special[next()%std::size(special)];
  Original::LineLayout a(starts,lines,before,total,indent,factor);Port::LineLayout b(starts,lines,before,total,indent,factor);
  for(int query=0;query<32;query++){const int position=query==0?-1:query==1?0:query==2?total+1:query==3?total:query<8?before+query-5:query<16?starts[next()%starts.size()]:next()%(total+1);const int height=sample%257-128;
   for(int flags=0;flags<8;flags++){events.clear();const auto x=a.PointFromPosition(position,height,static_cast<Original::PointEnd>(flags));const auto trace=events;events.clear();const auto y=b.PointFromPosition(position,height,static_cast<Port::PointEnd>(flags));if(!Number(x.x,y.x)||!Number(x.y,y.y)||events!=trace){std::fprintf(stderr,"point sample=%d pos=%d flags=%d expected=(%g,%g) actual=(%g,%g)\n",sample,position,flags,x.x,x.y,y.x,y.y);return false;}cases++;}
  }
 }
 std::printf("Cell/position residual: %zu pristine original value/read-order/64-bit/coordinate cases\n",cases);return true;
}
}
extern "C" bool notex_compare_cell_position_residual_reference(){return NotexCellPositionResidualReference::Run();}
