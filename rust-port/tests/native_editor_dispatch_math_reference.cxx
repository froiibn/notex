#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
namespace NotexEditorDispatchMathReference {
using XYPOSITION=double;
constexpr int strokeWidthScale=100;
ptrdiff_t PositionFromUPtr(uintptr_t value){return static_cast<ptrdiff_t>(value);}
struct Width{double spaceWidth;int leftMarginWidth;};
struct Indicator{double strokeWidth;};
struct Style{std::array<Indicator,1>indicators;};
#include "notex_editor_dispatch_math_reference.inc"
bool Equal(double a,double b){return std::memcmp(&a,&b,sizeof(a))==0;}
int Run(){size_t cases=0;
    for(ptrdiff_t a:{ptrdiff_t(-9000000000LL),ptrdiff_t(-2147483649LL),ptrdiff_t(-1),ptrdiff_t(0),ptrdiff_t(1),ptrdiff_t(2147483648LL),ptrdiff_t(9000000000LL)}){
        const uintptr_t w=static_cast<uintptr_t>(a);
        if(OriginalNegate(a)!=notex_editor_dispatch_negate(a))return 9;
        if(OriginalBefore(w)!=notex_editor_dispatch_offset(a,-1)||OriginalAfter(w)!=notex_editor_dispatch_offset(a,1))return 1;
        for(ptrdiff_t b:{ptrdiff_t(-7000000000LL),ptrdiff_t(-1),ptrdiff_t(0),ptrdiff_t(1),ptrdiff_t(7000000000LL)}){
            if(OriginalVertical(a,b)!=notex_editor_dispatch_offset(a,b))return 2;
            ++cases;
        }
        if(!Equal(OriginalMarker(a),notex_editor_dispatch_scale(a))||!Equal(OriginalStroke(a),notex_editor_dispatch_scale(a)))return 3;
    }
    for(int current=-10000;current<=10000;current+=113)for(int value=-1000;value<=1000;value+=37)for(double width:{0.0,0.25,1.0,7.3,12.75}){
        if(OriginalHorizontal(current,static_cast<uintptr_t>(value),{width,0})!=notex_editor_dispatch_scroll(current,static_cast<uintptr_t>(value),width))return 4;
        const int margin=value/3;
        if(current+OriginalCaret(value,{width,margin})!=notex_editor_dispatch_caret(current,value,margin))return 5;
        ++cases;
    }
    for(double value:{-1024.5,-1.0,-0.0,0.0,0.125,1.005,1.995,12.345,1e9}){
        if(!Equal(OriginalImage(value),notex_editor_dispatch_image_scale(value)))return 6;
        if(!Equal(OriginalStrokeUnits({{{value}}},0),notex_editor_dispatch_stroke_units(value)))return 7;
        if(std::lround(OriginalStrokeUnits({{{value}}},0))!=std::lround(notex_editor_dispatch_stroke_units(value)))return 8;
        ++cases;
    }
    std::printf("Editor dispatch arithmetic: %zu original comparisons\n",cases);return 0;
}
}
extern "C" int notex_compare_editor_dispatch_math_reference(){return NotexEditorDispatchMathReference::Run();}
#ifdef NOTEX_EDITOR_DISPATCH_MATH_STANDALONE
int main(){return notex_compare_editor_dispatch_math_reference();}
#endif
