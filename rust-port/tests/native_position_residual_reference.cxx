#include <algorithm>
#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <limits>
#include <memory>
#include <vector>
#include "../../scintilla/include/ScintillaTypes.h"
#include "../../scintilla/src/Position.h"
#include "notex_position_residual_ffi.h"
namespace NotexPositionResidualFixture{
struct Fault{int operation;};
static std::vector<size_t>events;static int fail=-1;
static void Event(size_t n){events.push_back(n);if(static_cast<int>(events.size())==fail)throw Fault{fail};}
namespace Original{
#include "position_residual_fixture.inc"
#include "notex_reference_position_residual.inc"
}
namespace Port{
#define NOTEX_POSITION_RESIDUAL_PORT
#include "position_residual_fixture.inc"
#undef NOTEX_POSITION_RESIDUAL_PORT
#include "notex_position_residual.inc"
}
#define CHECK(x)do{if(!(x)){std::fprintf(stderr,"position residual line %d: %s\n",__LINE__,#x);return false;}}while(0)
static bool Number(double x,double y){return (std::isnan(x)&&std::isnan(y))||std::memcmp(&x,&y,sizeof x)==0;}
static bool Run(){int cases=0;uint64_t seed=71635;auto next=[&](){seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;return seed;};
 const std::array<double,9>special{0.,-0.,1.,-1.,1e20,-1e20,std::numeric_limits<double>::infinity(),-std::numeric_limits<double>::infinity(),std::numeric_limits<double>::quiet_NaN()};
 Original::XPositions x;Port::XPositions y;
 for(int n=0;n<100000;n++){
  double mean=n%3?double(next()%1000000)/719.:special[next()%special.size()];x.characterWidthMean=y.characterWidthMean=mean;
  int a=next()%256,b=next()%256;float va=n%5?float(double(next()%1000000)/101.):float(special[next()%special.size()]);float vb=float(double(next()%1000000)/719.);
  x.positions[a]=y.positions[a]=va;x.positions[b]=y.positions[b]=vb;
  CHECK(Number(x.GetPosition(a),y.GetPosition(a)));CHECK(Number(x.GetWidth(a,b),y.GetWidth(a,b)));
  auto sx=x.Span(a,b);auto sy=y.Span(a,b);CHECK(Number(sx.left,sy.left)&&Number(sx.right,sy.right));sx=x.SpanByte(a);sy=y.SpanByte(a);CHECK(Number(sx.left,sy.left)&&Number(sx.right,sy.right));cases++;
 }
 for(size_t n:{size_t(0),size_t(1),size_t(7),size_t(128),size_t(4096)})for(int f:{-1,1,2}){
  Original::BidiData a;Port::BidiData b;a.stylesFonts.data.resize(3);a.widthReprs.data.resize(5);b.stylesFonts.data.resize(3);b.widthReprs.data.resize(5);
  events.clear();fail=f;int ex=-1;try{a.Resize(n);}catch(Fault e){ex=e.operation;}auto trace=events;
  events.clear();fail=f;int ey=-1;try{b.Resize(n);}catch(Fault e){ey=e.operation;}
  CHECK(ex==ey&&events==trace&&a.stylesFonts.data.size()==b.stylesFonts.data.size()&&a.widthReprs.data==b.widthReprs.data);cases++;
 }
 fail=-1;
 for(int n=0;n<256;n++){
  Original::LineLayout a;Port::LineLayout b;a.maxLineLength=b.maxLineLength=n;
  std::fill(a.positions.begin(),a.positions.end(),1.5f);std::fill(b.positions.begin(),b.positions.end(),1.5f);a.ClearPositions();b.ClearPositions();CHECK(a.positions==b.positions);
  a.bidiData->Resize(256);b.bidiData->Resize(256);
  for(size_t i=0;i<257;i++){a.bidiData->widthReprs[i]=b.bidiData->widthReprs[i]=i*7.125;a.bidiData->stylesFonts[i]=std::make_shared<Original::Font>(Original::Font{int(i)});b.bidiData->stylesFonts[i]=std::make_shared<Port::Font>(Port::Font{int(i)});}
  Original::ScreenLine sa{&a,size_t(n)};Port::ScreenLine sb{&b,size_t(n)};
  for(size_t i=0;i<257-size_t(n);i++){CHECK(sa.FontOfPosition(i)->id==sb.FontOfPosition(i)->id);CHECK(Number(sa.RepresentationWidth(i),sb.RepresentationWidth(i)));}
  Original::LineLayoutCache ca;Port::LineLayoutCache cb;CHECK(ca.level==cb.level&&int(ca.maxValidity)==int(cb.maxValidity)&&ca.styleClock==cb.styleClock);cases++;
 }
 for(ptrdiff_t n:{ptrdiff_t(0),ptrdiff_t(1),ptrdiff_t(17),ptrdiff_t(1LL<<34),std::numeric_limits<ptrdiff_t>::max()-1})for(int f:{-1,1}){
  Original::Partition a;Port::Partition b;events.clear();fail=f;int ex=-1;try{a.ReAllocate(n);}catch(Fault e){ex=e.operation;}auto trace=events;
  events.clear();fail=f;int ey=-1;try{b.ReAllocate(n);}catch(Fault e){ey=e.operation;}CHECK(ex==ey&&events==trace&&a.body.last==b.body.last);cases++;
 }
 fail=-1;for(ptrdiff_t index:{ptrdiff_t(-17),ptrdiff_t(0),ptrdiff_t(1LL<<34),std::numeric_limits<ptrdiff_t>::max()})for(double mean:special)CHECK(Number(float(7.125)+(mean*double(index)),notex_position_residual_restore(mean,index,7.125f)));
 std::printf("Position residual: %d original arithmetic/state/fault cases\n",cases);return true;
}
}
extern "C" bool notex_compare_position_residual_reference(){try{return NotexPositionResidualFixture::Run();}catch(...){return false;}}

