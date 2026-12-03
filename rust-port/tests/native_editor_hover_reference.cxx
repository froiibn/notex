#include <algorithm>
#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <functional>
#include <limits>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
namespace NotexEditorHoverFixture{
namespace Sci{using Position=ptrdiff_t;constexpr Position invalidPosition=-1;}
using XYPOSITION=double;
struct Point{double x,y;};struct PRectangle{double left,top,right,bottom;void Move(double x,double y){left+=x;top+=y;right+=x;bottom+=y;}bool ContainsWholePixel(Point p)const{return p.x>=left&&p.x+1<=right&&p.y>=top&&p.y+1<=bottom;}};
struct Window{enum class Cursor{invalid,text,arrow,up,wait,horizontal,vertical,reverseArrow,hand};};
struct ForwardRange{ptrdiff_t start=0,end=0;ForwardRange()=default;ForwardRange(ptrdiff_t a,ptrdiff_t b):start(a),end(b){}bool Empty()const{return start==end;}bool operator==(ForwardRange r)const{return start==r.start&&end==r.end;}ptrdiff_t First()const{return start;}ptrdiff_t Last()const{return end;}};
using Event=std::tuple<int,ptrdiff_t,ptrdiff_t>;
std::function<void(int,ptrdiff_t,ptrdiff_t)> event;int flags=0;
struct IDecoration{mutable int id=0;int Indicator()const noexcept{const int value=id;event(3,value,0);if(flags&128)id=(id+1)%4;return value;}};
struct DecorationList{std::vector<const IDecoration *> items;const std::vector<const IDecoration *> &View()const noexcept{event(2,0,0);return items;}int ValueAt(int indicator,ptrdiff_t position)const noexcept{event(7,indicator,position);return flags&16?int(position&1):0;}};
struct Indicator{int id=0;bool dynamic=false;bool IsDynamic()const noexcept{event(4,id,0);return dynamic;}};
struct MarginStyle{int width=0,cursor=7;};
struct Doc{DecorationList *decorations;ptrdiff_t ExtendStyleRange(ptrdiff_t position,int direction,bool line)const noexcept{event(10,direction,line);return position+direction;}};
struct Base{struct View{int fixedColumnWidth=20,textStart=30,leftMarginWidth=5;std::vector<MarginStyle> ms{{10,2},{0,1},{20,8}};bool indicatorsDynamic=false;std::array<Indicator,4> indicators;}vs;DecorationList list;Doc document{&list};Doc *pdoc=&document;std::array<IDecoration,3> decoration;ptrdiff_t hoverIndicatorPos=-1;ForwardRange hotspot;bool hotspotSingleLine=false;Base(){for(size_t i=0;i<decoration.size();++i){decoration[i].id=static_cast<int>(i);list.items.push_back(&decoration[i]);}for(size_t i=0;i<vs.indicators.size();++i)vs.indicators[i].id=static_cast<int>(i);}PRectangle GetClientRectangle()const{event(0,0,0);return {0,0,100,50};}Point GetVisibleOriginInMain()const{event(1,0,0);return {0,flags&2?-10.5:10.0};}ptrdiff_t PositionFromLocation(Point p,bool close,bool invalid){event(6,close,invalid);return p.x<0?-1:static_cast<ptrdiff_t>(p.x);}bool PositionIsHotspot(ptrdiff_t position)const noexcept{event(5,position,0);return (position&1)!=0;}void Redraw(){event(8,0,0);}void InvalidateRange(ForwardRange r){event(9,r.start,r.end);}};
#define DECLARE_HOVER struct Editor:Base{bool PointInSelMargin(Point)const;Window::Cursor GetMarginCursor(Point)const noexcept;bool PointIsHotspot(Point);void SetHoverIndicatorPosition(ptrdiff_t);void SetHoverIndicatorPoint(Point);void ClearHotSpotRange();void SetHotSpotRange(Point);};
namespace Original{DECLARE_HOVER
#include "notex_reference_editor_hover.inc"
}
namespace Port{DECLARE_HOVER
#include "notex_editor_hover_adapter.inc"
}
struct Result{std::vector<Event> events;std::vector<ptrdiff_t> fields;std::string error;int result=0;bool operator==(const Result &b)const{return events==b.events&&fields==b.fields&&error==b.error&&result==b.result;}};
template<class D>Result Run(int kind,int mask,Point point,ptrdiff_t previous,ForwardRange range,int fault){D d;Result r;flags=mask;d.vs.fixedColumnWidth=mask&1?0:20;d.vs.indicatorsDynamic=mask&2;for(int i=0;i<4;++i)d.vs.indicators[i].dynamic=(mask&(4<<i))!=0;d.hoverIndicatorPos=previous;d.hotspot=range;d.hotspotSingleLine=mask&1;
 event=[&](int op,ptrdiff_t a,ptrdiff_t b){r.events.emplace_back(op,a,b);if(op==fault)throw std::runtime_error("hover operation");if(op==0&&mask&32)d.vs.fixedColumnWidth=30;if(op==1&&mask&64)d.vs.textStart=60;if(op==6&&mask&32)d.vs.indicatorsDynamic=false;if(op==7&&mask&64)d.hoverIndicatorPos=99;if(op==9&&mask&64)d.hotspot={99,101};};
 try{switch(kind){case 0:r.result=d.PointInSelMargin(point);break;case 1:r.result=static_cast<int>(d.GetMarginCursor(point));break;case 2:r.result=d.PointIsHotspot(point);break;case 3:d.SetHoverIndicatorPosition(static_cast<ptrdiff_t>(point.x));break;case 4:d.SetHoverIndicatorPoint(point);break;case 5:d.ClearHotSpotRange();break;case 6:d.SetHotSpotRange(point);break;}}catch(const std::exception &e){r.error=e.what();}r.fields={d.hoverIndicatorPos,d.hotspot.start,d.hotspot.end,d.vs.indicatorsDynamic,d.vs.fixedColumnWidth,d.vs.textStart};for(const auto &deco:d.decoration)r.fields.push_back(deco.id);return r;}
extern "C" bool notex_compare_editor_hover_reference(){size_t cases=0;for(int kind=0;kind<7;++kind)for(int mask=0;mask<256;mask+=3)for(double x:{-1.0,0.0,9.0,9.5,10.0,19.0,25.0,29.0,30.0,100.0,std::numeric_limits<double>::quiet_NaN(),std::numeric_limits<double>::infinity()})for(double y:{0.0,9.0,10.0,39.0,49.0,50.0})for(ptrdiff_t previous:{ptrdiff_t(-1),ptrdiff_t(0),ptrdiff_t(17)})for(ForwardRange range:{ForwardRange(0,0),ForwardRange(8,12)})for(int fault:{-1,0,1,6,8,9}){if(kind>=2&&!std::isfinite(x))continue;if(!(Run<Original::Editor>(kind,mask,{x,y},previous,range,fault)==Run<Port::Editor>(kind,mask,{x,y},previous,range,fault))){std::fprintf(stderr,"editor hover mismatch kind=%d mask=%d x=%g y=%g previous=%lld range=%lld,%lld fault=%d\n",kind,mask,x,y,(long long)previous,(long long)range.start,(long long)range.end,fault);return false;}++cases;}std::printf("Editor hover/margin/hotspot original differential passed: %zu cases\n",cases);return true;}
}
