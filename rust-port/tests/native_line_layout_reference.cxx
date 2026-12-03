#include <algorithm>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <exception>
#include <memory>
#include <stdexcept>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Position.h"
#include "Geometry.h"
#ifdef NOTEX_LINE_LAYOUT_ALLOCATION_TEST
static int failLayoutAllocation=-1;
void *operator new(size_t length){if(failLayoutAllocation==0){failLayoutAllocation=-1;throw std::bad_alloc();}if(failLayoutAllocation>0)--failLayoutAllocation;if(void *value=std::malloc(length?length:1))return value;throw std::bad_alloc();}
void operator delete(void *value)noexcept{std::free(value);}
void operator delete(void *value,size_t)noexcept{std::free(value);}
#endif
namespace OriginalLineLayout {
#include "line_layout_fixture.inc"
#include "notex_reference_line_layout.inc"
}
namespace PortLineLayout {
#include "line_layout_fixture.inc"
#include "notex_line_layout_adapter.inc"
}
template<class Layout,class Style,class Provider>
struct ReentrantTabProvider final:Provider {
	Layout &layout;Style &style;mutable int calls=0;bool mutate;
	ReentrantTabProvider(Layout &layout,Style &style,bool mutate):layout(layout),style(style),mutate(mutate){}
	double NextTabstopPos(Sci::Line line,double position,double width)const noexcept override {
		++calls;
		layout.events.push_back({2,line,position});layout.events.push_back({3,calls,width});
		if(mutate&&calls==1){layout.numCharsInLine=std::max(1,layout.numCharsInLine-1);layout.numCharsBeforeEOL=std::min(layout.numCharsBeforeEOL,layout.numCharsInLine);style.tabWidth=7.625;style.styles[1].italic=true;}
		if(mutate&&calls==3){style.tabDrawMode=Scintilla::TabDrawMode::ControlChar;style.lastSegItalicsOffset=-0.75;}
		return (std::floor(position/width)+1)*width;
	}
};
static bool SameDouble(double a,double b){return (std::isnan(a)&&std::isnan(b))||(a==b&&std::signbit(a)==std::signbit(b));}
extern "C" bool notex_compare_line_layout_reference() {
	using Original=OriginalLineLayout::LineLayout;using Port=PortLineLayout::LineLayout;
	static_assert(sizeof(Original)==sizeof(Port));
	uint32_t random=0x5AF413;
	for(int sample=0;sample<12000;++sample){
		random=random*1664525u+1013904223u;const int length=random%80;
		Original original(sample,length);Port port(sample,length);
		original.numCharsInLine=port.numCharsInLine=length;
		original.numCharsBeforeEOL=port.numCharsBeforeEOL=length?((random>>8)%length):0;
		OriginalLineLayout::ViewStyle before;PortLineLayout::ViewStyle after;
		before.tabDrawMode=after.tabDrawMode=static_cast<Scintilla::TabDrawMode>((random>>14)%3);
		for(int index=0;index<=length;++index){
			const char ch=(index%7==0)?'\t':(index%11==0)?' ':'a';original.chars[index]=port.chars[index]=ch;
			original.styles[index]=port.styles[index]=static_cast<unsigned char>(index%5);
			original.measured[index]=port.measured[index]=static_cast<float>((index*13+sample)%37)/3.125f;
		}
		before.styles[1].italic=after.styles[1].italic=(sample%3==0);
		ReentrantTabProvider<Original,decltype(before),OriginalLineLayout::TabStopProvider> first(original,before,sample%2);
		ReentrantTabProvider<Port,decltype(after),PortLineLayout::TabStopProvider> second(port,after,sample%2);
		original.CalculatePositions(sample,first,before);port.CalculatePositions(sample,second,after);
		if(original.mean!=port.mean||original.positions!=port.positions||original.events.size()!=port.events.size()||first.calls!=second.calls)return false;
		for(size_t index=0;index<original.events.size();++index){const auto &a=original.events[index];const auto &b=port.events[index];if(a.kind!=b.kind||a.index!=b.index||!SameDouble(a.value,b.value)){std::fprintf(stderr,"Layout event mismatch sample=%d event=%zu\n",sample,index);return false;}}
		original.EnsureBidiData();port.EnsureBidiData();original.EnsureBidiData();port.EnsureBidiData();
		if(original.bidiData->widthReprs.size()!=port.bidiData->widthReprs.size())return false;
		for(int row=0;row<15;++row){original.AddLineStart(row*3);port.AddLineStart(row*3);}
		for(int line=0;line<=original.lines;++line){
			if(original.LineStart(line)!=port.LineStart(line)||original.LineLength(line)!=port.LineLength(line))return false;
			for(int scope=0;scope<2;++scope)if(original.LineLastVisible(line,static_cast<Original::Scope>(scope))!=port.LineLastVisible(line,static_cast<Port::Scope>(scope)))return false;
			for(int offset=-1;offset<length+3;++offset)if(original.InLine(offset,line)!=port.InLine(offset,line))return false;
		}
		if(original.EndLineStyle()!=port.EndLineStyle())return false;
		original.ReSet(sample+1,length+3);port.ReSet(sample+1,length+3);
		if(original.lineNumber!=port.lineNumber||original.maxLineLength!=port.maxLineLength||original.lines!=port.lines||original.lenLineStarts!=port.lenLineStarts||original.validity!=static_cast<Original::ValidLevel>(port.validity)||!!original.bidiData!=!!port.bidiData)return false;
		for(int oldLevel=0;oldLevel<4;++oldLevel)for(int newLevel=0;newLevel<4;++newLevel){original.validity=static_cast<Original::ValidLevel>(oldLevel);port.validity=static_cast<Port::ValidLevel>(oldLevel);original.Invalidate(static_cast<Original::ValidLevel>(newLevel));port.Invalidate(static_cast<Port::ValidLevel>(newLevel));if(static_cast<int>(original.validity)!=static_cast<int>(port.validity))return false;}
		for(int cache=0;cache<6;++cache){OriginalLineLayout::SignificantLines a{sample%14,4,9,static_cast<Scintilla::LineCache>(cache)};PortLineLayout::SignificantLines b{sample%14,4,9,static_cast<Scintilla::LineCache>(cache)};for(int line=-10;line<30;++line)if(a.LineMayCache(line)!=b.LineMayCache(line))return false;}
	}
	Original original(1,20);Port port(1,20);original.EnsureBidiData();port.EnsureBidiData();
	const double values[]{-1.0,0.0,-0.0,1.0,INFINITY,-INFINITY,NAN,0.25};
	for(size_t index=0;index<8;++index)original.bidiData->widthReprs[index]=port.bidiData->widthReprs[index]=values[index];
	for(size_t start=0;start<8;++start)for(size_t length=0;length<=8-start;++length){OriginalLineLayout::ScreenLine a{&original,start,length,7.5,1.25};PortLineLayout::ScreenLine b{&port,start,length,7.5,1.25};if(a.RepresentationCount()!=b.RepresentationCount())return false;for(const double position:values)if(!SameDouble(a.TabPositionAfter(position),b.TabPositionAfter(position)))return false;}
#ifdef NOTEX_LINE_LAYOUT_ALLOCATION_TEST
	for(int operation=0;operation<3;++operation)for(int fail=0;fail<10;++fail){
		Original a(1,5);Port b(1,5);a.EnsureBidiData();b.EnsureBidiData();
		auto action=[&](auto &layout){if(operation==0)layout.Resize(100);else if(operation==1){layout.bidiData.reset();layout.EnsureBidiData();}else layout.AddLineStart(4);};
		bool firstThrown=false,secondThrown=false;failLayoutAllocation=fail;
		try{action(a);}catch(const std::bad_alloc&){firstThrown=true;}
		failLayoutAllocation=fail;try{action(b);}catch(const std::bad_alloc&){secondThrown=true;}failLayoutAllocation=-1;
		if(firstThrown!=secondThrown||a.maxLineLength!=b.maxLineLength||a.lines!=b.lines||a.lenLineStarts!=b.lenLineStarts||!!a.bidiData!=!!b.bidiData)return false;
	}
#endif
	std::puts("PASS original line layout lifecycle, 12000 tab/italic/reentrant position traces, wrapped lines, screen counts and special float values");return true;
}
