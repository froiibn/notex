#include <algorithm>
#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <functional>
#include <iterator>
#include <map>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <type_traits>
#include <utility>
#include <vector>
#include "Geometry.h"
#include "notex_images_controller_ffi.h"
#include "notex_reference_images_controller_declarations.inc"
namespace NotexImagesControllerReference{
using Scintilla::Internal::ColourRGBA;using Scintilla::Internal::PRectangle;using Scintilla::Internal::black;
struct Surface{std::vector<std::tuple<double,double,double,double,int>>events;int fail=-1;std::function<void()>callback;void FillRectangle(PRectangle r,ColourRGBA c){events.emplace_back(r.left,r.top,r.right,r.bottom,c.AsInteger());if(callback)callback();if(static_cast<int>(events.size())==fail)throw std::runtime_error("image Surface failure");}};
}
namespace NotexImagesControllerOriginal{
#include "images_controller_class_fixture.inc"
#include "notex_reference_images_controller_complete.inc"
}
namespace NotexImagesControllerOwned{
#include "images_controller_class_fixture.inc"
#include "notex_images_controller_complete.inc"
}
namespace NotexImagesControllerReference{
namespace O=NotexImagesControllerOriginal;namespace R=NotexImagesControllerOwned;
bool SameFloat(float a,float b){return a==b||(std::isnan(a)&&std::isnan(b));}
template<class A,class B>bool Same(const A&a,const B&b){if(a.GetHeight()!=b.GetHeight()||a.GetWidth()!=b.GetWidth()||a.pixels!=b.pixels||a.nColours!=b.nColours||a.codeTransparent!=b.codeTransparent)return false;for(size_t i=0;i<256;++i)if(a.colourCodeTable[i].AsInteger()!=b.colourCodeTable[i].AsInteger())return false;for(int y=-2;y<a.GetHeight()+2;++y)for(int x=-2;x<a.GetWidth()+2;++x)if(a.PixelAt(x,y).AsInteger()!=b.PixelAt(x,y).AsInteger())return false;return true;}
template<class A,class B>bool SameRGBA(const A&a,const B&b){return a.GetHeight()==b.GetHeight()&&a.GetWidth()==b.GetWidth()&&SameFloat(a.GetScale(),b.GetScale())&&SameFloat(a.GetScaledHeight(),b.GetScaledHeight())&&SameFloat(a.GetScaledWidth(),b.GetScaledWidth())&&a.CountBytes()==b.CountBytes()&&a.pixelBytes==b.pixelBytes;}
struct ParserState{std::vector<const char*>lines;int calls=0,fail=-1;bool cleared=false;};
bool ParserCases(){const std::vector<std::string>texts={"", "no quotes", "\"2 1 1 1\",\". c #112233\",\"..\",end", "\"2 1 1 1\",\". c #112233\",\"..\"", "\"2 -1 1 1\",end", "\"2 1 -1 1\",end", "\"2 1 2 1\",\"missing\"", "\"2 21474836470 1 1\",end", "\"2 1 -21474836470 1\",end"};for(const auto&text:texts){ParserState original;const bool valid=notex_xpm_text_lines(text.c_str(),text.size(),&original,[](void*o,const char*line){static_cast<ParserState*>(o)->lines.push_back(line);});if(!valid)original.lines.clear();for(int fail=-1;fail<8;++fail){ParserState state;state.fail=fail;const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t,ptrdiff_t,NotexImageFrame*f,ptrdiff_t*)noexcept{auto&s=*static_cast<ParserState*>(opaque);if(op==31){s.cleared=true;s.lines.clear();return true;}if(op!=32)return false;++s.calls;if(s.calls==s.fail)return false;try{s.lines.push_back(f->line);return true;}catch(...){return false;}};notex_images_controller(&state,3,text.c_str(),nullptr,0,0,0,0,callback);if(fail>0&&state.calls==fail){if(state.lines.size()!=static_cast<size_t>(fail-1)||state.cleared)return false;}else if(state.lines!=original.lines||state.cleared==valid)return false;}}return true;}
bool Compare(){size_t cases=0;for(int seed=0;seed<320;++seed){const int width=seed%19,height=seed%13;std::vector<std::string>lines{std::to_string(width)+" "+std::to_string(height)+" 3 "+std::to_string(seed%11==0?2:1),"  c None",". c #aBcDeF","x c #123456"};for(int y=0;y<height;++y){std::string row;for(int x=0;x<width;++x)row+=" .x"[(seed+x*7+y*11)%3];lines.push_back(row);}std::vector<const char*>pointers;std::string text="/* XPM */\nstatic const char*image[]={\n";for(const auto&line:lines){pointers.push_back(line.c_str());text+='"'+line+"\",\n";}text+="};\n";
for(int form=0;form<4;++form){O::XPM a(pointers.data());R::XPM b(pointers.data());if(form==1){a.Init(text.c_str());b.Init(text.c_str());}if(form==2){const char*raw=reinterpret_cast<const char*>(pointers.data());a.Init(raw);b.Init(raw);}if(form==3){a.Init(static_cast<const char*const*>(nullptr));b.Init(static_cast<const char*const*>(nullptr));}if(!Same(a,b)){std::fprintf(stderr,"image init mismatch seed=%d form=%d\n",seed,form);do{std::fprintf(stderr,"images controller failure at line %d seed=%d\n",__LINE__,seed);return false;}while(false);}O::RGBAImage rgba(a);R::RGBAImage rgbb(b);if(!SameRGBA(rgba,rgbb))do{std::fprintf(stderr,"images controller failure at line %d seed=%d\n",__LINE__,seed);return false;}while(false);++cases;
for(int fail=-1;fail<9;++fail){Surface sa,sb;sa.fail=sb.fail=fail;bool replacedA=false,replacedB=false;std::vector<std::string>changed={"5 4 2 1","  c None",". c #102030",".....",". . .",".....",". . ."};std::vector<const char*>changeLines;for(const auto&line:changed)changeLines.push_back(line.c_str());sa.callback=[&]{if(seed%31==1&&!replacedA){replacedA=true;a.Init(changeLines.data());}if(seed%7==0)a.colourCodeTable['.']=ColourRGBA(static_cast<unsigned int>(sa.events.size()*0x111111)|0xff000000u);};sb.callback=[&]{if(seed%31==1&&!replacedB){replacedB=true;b.Init(changeLines.data());}if(seed%7==0)b.colourCodeTable['.']=ColourRGBA(static_cast<unsigned int>(sb.events.size()*0x111111)|0xff000000u);};const PRectangle rect(-17.75,31.25,seed%100,seed%80);bool fa=false,fb=false;try{a.Draw(&sa,rect);}catch(...){fa=true;}try{b.Draw(&sb,rect);}catch(...){fb=true;}if(fa!=fb||sa.events!=sb.events||!Same(a,b)){std::fprintf(stderr,"image draw mismatch seed=%d form=%d fail=%d events=%zu/%zu\n",seed,form,fail,sa.events.size(),sb.events.size());do{std::fprintf(stderr,"images controller failure at line %d seed=%d\n",__LINE__,seed);return false;}while(false);}++cases;}}
std::vector<unsigned char>pixels(static_cast<size_t>(width)*height*4+64);for(size_t i=0;i<pixels.size();++i)pixels[i]=static_cast<unsigned char>(seed+i*17);for(float scale:{-2.f,0.f,1.f,1.25f})for(bool supplied:{false,true}){O::RGBAImage a(width,height,scale,supplied?pixels.data():nullptr);R::RGBAImage b(width,height,scale,supplied?pixels.data():nullptr);if(!SameRGBA(a,b))do{std::fprintf(stderr,"images controller failure at line %d seed=%d\n",__LINE__,seed);return false;}while(false);for(int y=-2;y<=height+2;++y)for(int x=-2;x<=width+2;++x){a.SetPixel(x,y,ColourRGBA(seed*31337));b.SetPixel(x,y,ColourRGBA(seed*31337));if(!SameRGBA(a,b))do{std::fprintf(stderr,"images controller failure at line %d seed=%d\n",__LINE__,seed);return false;}while(false);++cases;}}
O::RGBAImageSet sa;R::RGBAImageSet sb;for(int i=0;i<12;++i){if(i==6){sa.Clear();sb.Clear();}else{sa.AddImage(i%5-2,std::make_unique<O::RGBAImage>((seed+i)%13,(seed+i)%9,1.f,nullptr));sb.AddImage(i%5-2,std::make_unique<R::RGBAImage>((seed+i)%13,(seed+i)%9,1.f,nullptr));}for(int j=-3;j<6;++j){const auto a=sa.Get(j);const auto b=sb.Get(j);if(bool(a)!=bool(b)||(a&&!SameRGBA(*a,*b)))do{std::fprintf(stderr,"images controller failure at line %d seed=%d\n",__LINE__,seed);return false;}while(false);}if(sa.GetHeight()!=sb.GetHeight()||sa.GetWidth()!=sb.GetWidth()||sa.height!=sb.height||sa.width!=sb.width)do{std::fprintf(stderr,"images controller failure at line %d seed=%d\n",__LINE__,seed);return false;}while(false);++cases;}}
std::printf("PASS images controller: %zu whole old-adapter XPM/placement/fill-throw/metadata/RGBA-bounds/scale/set-cache cases\n",cases);return true;}
}
extern "C" bool notex_compare_images_controller_reference(){return NotexImagesControllerReference::Compare()&&NotexImagesControllerReference::ParserCases();}
