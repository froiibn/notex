#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <functional>
#include <iterator>
#include <memory>
#include <stdexcept>
#include <string>
#include <vector>
#include "ScintillaTypes.h"
#include "marker_drawing_ffi.h"
namespace NotexMarkerDrawingReference {
using namespace Scintilla;using XYPOSITION=double;constexpr int UTF8MaxBytes=4;
struct Point{double x=0,y=0;Point()=default;Point(double x_,double y_):x(x_),y(y_){};};
struct PRectangle{double left=0,top=0,right=0,bottom=0;PRectangle()=default;PRectangle(double l,double t,double r,double b):left(l),top(t),right(r),bottom(b){}double Width()const{return right-left;}double Height()const{return bottom-top;}Point Centre()const{return Point((left+right)/2,(top+bottom)/2);}};
struct ColourRGBA{uint32_t co=0;explicit ColourRGBA(uint32_t value=0):co(value){}};
struct FillStroke{ColourRGBA fill,stroke;double width;FillStroke(ColourRGBA f,ColourRGBA s,double w):fill(f),stroke(s),width(w){}};
struct Stroke{ColourRGBA colour;double width;Stroke(ColourRGBA c,double w):colour(c),width(w){}};
struct Font{};
struct Surface{
 std::vector<std::vector<double>>trace;std::function<void()>mutate;int fail=-1;
 void Hit(std::vector<double>value){trace.push_back(std::move(value));if(int(trace.size())==fail)throw std::runtime_error("marker Surface fault");if(mutate)mutate();}
 void Shape(int op,PRectangle r,FillStroke s){Hit({double(op),r.left,r.top,r.right,r.bottom,double(s.fill.co),double(s.stroke.co),s.width});}
 void RoundedRectangle(PRectangle r,FillStroke s){Shape(1,r,s);}void Ellipse(PRectangle r,FillStroke s){Shape(2,r,s);}void RectangleDraw(PRectangle r,FillStroke s){Shape(3,r,s);}
 void Polygon(const Point*p,size_t count,FillStroke s){std::vector<double>v{4,double(count),double(s.fill.co),double(s.stroke.co),s.width};for(size_t i=0;i<count;++i){v.push_back(p[i].x);v.push_back(p[i].y);}Hit(std::move(v));}
 void PolyLine(const Point*p,size_t count,Stroke s){std::vector<double>v{5,double(count),double(s.colour.co),s.width};for(size_t i=0;i<count;++i){v.push_back(p[i].x);v.push_back(p[i].y);}Hit(std::move(v));}
 void FillRectangle(PRectangle r,ColourRGBA colour){Hit({6,r.left,r.top,r.right,r.bottom,double(colour.co)});}
 void DrawRGBAImage(PRectangle r,int width,int height,const unsigned char*pixels){Hit({7,r.left,r.top,r.right,r.bottom,double(width),double(height),double(pixels[0])});}
 void SetClip(PRectangle r){Hit({8,r.left,r.top,r.right,r.bottom});}void PopClip(){Hit({9});}
 double WidthTextUTF8(const Font*,const char*text){Hit({10,double(std::char_traits<char>::length(text))});return 11.75;}
 void DrawTextNoClipUTF8(PRectangle r,const Font*,double baseline,const char*text,ColourRGBA fore,ColourRGBA back){std::vector<double>v{11,r.left,r.top,r.right,r.bottom,baseline,double(fore.co),double(back.co)};for(const char*at=text;*at;++at)v.push_back(static_cast<unsigned char>(*at));Hit(std::move(v));}
};
struct XPM{void Draw(Surface*s,PRectangle r){s->Hit({12,r.left,r.top,r.right,r.bottom});}};
struct RGBAImage{int width=13,height=7;float scale=1.5f;unsigned char pixels[4]{7,8,9,10};float GetScaledHeight()const{return height/scale;}float GetScaledWidth()const{return width/scale;}int GetWidth()const{return width;}int GetHeight()const{return height;}const unsigned char*Pixels()const{return pixels;}};
void UTF8FromUTF32Character(int value,char*out){const auto cp=static_cast<unsigned>(value);if(cp<0x80){out[0]=char(cp);out[1]=0;}else if(cp<0x800){out[0]=char(0xc0|(cp>>6));out[1]=char(0x80|(cp&63));out[2]=0;}else if(cp<0x10000){out[0]=char(0xe0|(cp>>12));out[1]=char(0x80|((cp>>6)&63));out[2]=char(0x80|(cp&63));out[3]=0;}else{out[0]=char(0xf0|(cp>>18));out[1]=char(0x80|((cp>>12)&63));out[2]=char(0x80|((cp>>6)&63));out[3]=char(0x80|(cp&63));out[4]=0;}}
#define NOTEX_MARKER_CLASS class LineMarker{public:enum class FoldPart{undefined,head,body,tail,headWithTail};MarkerSymbol markType=MarkerSymbol::Circle;ColourRGBA fore{0xff102030},back{0xff405060};double strokeWidth=1;std::unique_ptr<XPM>pxpm;std::unique_ptr<RGBAImage>image;using Custom=void(*)(Surface*,const PRectangle&,const Font*,int,MarginType,const void*);Custom customDraw=nullptr;void Draw(Surface*,const PRectangle&,const Font*,FoldPart,MarginType)const;void AlignedPolygon(Surface*,const Point*,size_t)const;void DrawFoldingMark(Surface*s,const PRectangle&r,FoldPart part)const{s->Hit({13,r.left,r.top,r.right,r.bottom,double(static_cast<int>(part))});}};
namespace Original{NOTEX_MARKER_CLASS
#include "notex_reference_marker_drawing_1.inc"
#include "notex_reference_marker_drawing_0.inc"
}
namespace Port{NOTEX_MARKER_CLASS
#include "notex_marker_drawing_1.inc"
#include "notex_marker_drawing_0.inc"
}
template<class Marker>void Init(Marker&m,int symbol,int seed,bool mutate,Surface&surface){m.markType=static_cast<MarkerSymbol>(symbol);m.strokeWidth=(seed%7+1)*0.5;m.fore.co+=seed;m.back.co+=seed;if(seed%4==0)m.pxpm=std::make_unique<XPM>();if(seed%3==0)m.image=std::make_unique<RGBAImage>();if(seed%13==0)m.customDraw=[](Surface*s,const PRectangle&r,const Font*,int part,MarginType margin,const void*){s->Hit({14,r.left,r.top,r.right,r.bottom,double(part),double(static_cast<int>(margin))});};if(mutate)surface.mutate=[&m](){m.strokeWidth+=0.25;m.fore.co+=3;m.back.co+=7;};}
bool Compare(){size_t count=0;for(int seed=0;seed<32;++seed)for(int symbol:{-1,0,1,2,3,4,5,6,7,8,9,12,21,22,23,24,25,26,27,28,29,30,31,32,33,34,10065,10992,54032,138512})for(int part=0;part<6;++part)for(int margin:{0,1,2,4,5})for(bool mutate:{false,true})for(int fail:{-1,1,2,4}){
 Original::LineMarker a;Port::LineMarker b;Surface sa,sb;sa.fail=sb.fail=fail;Init(a,symbol,seed,mutate,sa);Init(b,symbol,seed,mutate,sb);PRectangle rect(-3.25,1.5,12.75+(seed%5),28.5+(seed%9));bool ae=false,be=false;try{a.Draw(&sa,rect,nullptr,static_cast<Original::LineMarker::FoldPart>(part),static_cast<MarginType>(margin));}catch(...){ae=true;}try{b.Draw(&sb,rect,nullptr,static_cast<Port::LineMarker::FoldPart>(part),static_cast<MarginType>(margin));}catch(...){be=true;}++count;if(ae!=be||sa.trace!=sb.trace||a.strokeWidth!=b.strokeWidth||a.fore.co!=b.fore.co||a.back.co!=b.back.co){std::fprintf(stderr,"Marker drawing seed=%d symbol=%d part=%d margin=%d mutation=%d fail=%d traces=%zu/%zu\n",seed,symbol,part,margin,mutate,fail,sa.trace.size(),sb.trace.size());return false;}}
 std::printf("PASS margin marker %zu original shape/text/image/folding/custom/failure/reentry traces\n",count);return true;}
}
extern "C" bool notex_compare_marker_drawing_reference(){return NotexMarkerDrawingReference::Compare();}
