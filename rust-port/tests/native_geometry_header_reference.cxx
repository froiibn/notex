#include <cstdint>
#include <cstddef>
#include <cmath>
#include <cstdio>
#include <cstring>
#include <limits>
#include <vector>
#define Scintilla NotexGeometryHeaderOriginal
#include "../../scintilla/src/Geometry.h"
#undef Scintilla
#undef GEOMETRY_H
#define Scintilla NotexGeometryHeaderPort
#include "Geometry.h"
#undef Scintilla
namespace {
namespace O=NotexGeometryHeaderOriginal::Internal;
namespace P=NotexGeometryHeaderPort::Internal;
static_assert(O::Point(2,3)+O::Point(4,5)==O::Point(6,8));
static_assert(P::Point(2,3)+P::Point(4,5)==P::Point(6,8));
static_assert(P::PRectangle(1,2,8,9).Inset(1)==P::PRectangle(2,3,7,8));
static_assert(P::ColourRGBA(12,34,56,78).GetGreen()==34);
static_assert(P::ColourRGBA::FromIpRGB(-1).IsOpaque());
bool Same(double a,double b){return (std::isnan(a)&&std::isnan(b))||std::memcmp(&a,&b,sizeof a)==0;}
template<class Point,class Interval,class Rect>std::vector<double> Geometry(const double*v){
 Point a(v[0],v[1]),b(v[2],v[3]);Interval i{v[0],v[1]},j{v[2],v[3]};Rect r(v[0],v[1],v[2],v[3]),s(v[4],v[5],v[6],v[7]);
 std::vector<double>out;const auto pt=[&](Point p){out.push_back(p.x);out.push_back(p.y);};const auto in=[&](Interval p){out.push_back(p.left);out.push_back(p.right);};const auto rc=[&](Rect p){out.push_back(p.left);out.push_back(p.top);out.push_back(p.right);out.push_back(p.bottom);};
 out={double(a==b),double(a!=b),double(i==j),i.Width(),double(i.Empty()),double(i.Intersects(j)),double(r==s),double(r.Contains(a)),double(r.ContainsWholePixel(b)),double(r.Contains(s)),double(r.Intersects(s)),double(r.Intersects(j)),r.Width(),r.Height(),double(r.Empty())};
 pt(a+b);pt(a-b);pt(a*v[4]);in(i.Offset(v[4]));in(Interval::FromLeftAndWidth(v[4],v[5]));rc(r*v[4]);rc(r/v[4]);rc(r.WithHorizontalBounds(j));rc(r.Inset(v[4]));rc(r.Inset(b));pt(r.Centre());r.Move(v[4],v[5]);rc(r);return out;
}
template<class Colour>std::vector<uint32_t> Colours(uint32_t a,uint32_t b,uint32_t c,uint32_t d){
 const Colour colour(a,b,c,d),other(static_cast<int>(b));const Colour adjusted(colour,c);
 const auto f=[](float x){uint32_t bits;std::memcpy(&bits,&x,4);return bits;};
 return {uint32_t(colour.AsInteger()),uint32_t(adjusted.AsInteger()),uint32_t(Colour::FromRGB(a).AsInteger()),uint32_t(Colour::FromIpRGB(static_cast<intptr_t>(int32_t(a))*1234567).AsInteger()),uint32_t(Colour::Grey(a,b).AsInteger()),uint32_t(colour.WithoutAlpha().AsInteger()),uint32_t(colour.Opaque().AsInteger()),uint32_t(colour.OpaqueRGB()),colour.GetRed(),colour.GetGreen(),colour.GetBlue(),colour.GetAlpha(),f(colour.GetRedComponent()),f(colour.GetGreenComponent()),f(colour.GetBlueComponent()),f(colour.GetAlphaComponent()),uint32_t(colour.IsOpaque()),uint32_t(colour==other),uint32_t(colour!=other)};
}
}
extern "C" bool notex_compare_geometry_header_reference(){
 uint64_t state=0x7ab409b67213ULL;const auto next=[&](){state^=state<<13;state^=state>>7;state^=state<<17;return state;};
 const double edge[]={0.,-0.,1.,-1.,0.5,-0.5,1e100,-1e100,std::numeric_limits<double>::infinity(),-std::numeric_limits<double>::infinity(),std::numeric_limits<double>::quiet_NaN()};
 for(int n=0;n<131072;++n){double v[8];for(auto&x:v)x=n<32768?edge[next()%11]:(int64_t(next()%100000)-50000)/13.;const auto a=Geometry<O::Point,O::Interval,O::PRectangle>(v),b=Geometry<P::Point,P::Interval,P::PRectangle>(v);if(a.size()!=b.size())return false;for(size_t i=0;i<a.size();++i)if(!Same(a[i],b[i])){std::fprintf(stderr,"Geometry header case %d output %zu %.17g/%.17g\n",n,i,a[i],b[i]);return false;}}
 for(int n=0;n<262144;++n){const uint32_t a=uint32_t(next()),b=uint32_t(next()),c=uint32_t(next()),d=uint32_t(next());if(Colours<O::ColourRGBA>(a,b,c,d)!=Colours<P::ColourRGBA>(a,b,c,d)){std::fprintf(stderr,"Geometry colour case %d\n",n);return false;}}
 std::puts("PASS geometry constexpr/runtime header: 131072 shapes and 262144 colour policies");return true;
}
