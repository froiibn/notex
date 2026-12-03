#include <algorithm>
#include <array>
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cmath>
#include <exception>
#include <limits>
#include <map>
#include <memory>
#include <optional>
#include <set>
#include <stdexcept>
#include <string>
#include <string_view>
#include <type_traits>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Debugging.h"
#include "Geometry.h"
#include "Position.h"
namespace Scintilla::Internal {using ColourOptional=std::optional<ColourRGBA>;}
namespace PortMargin {
#define HIGHLIGHT_FIXTURE_FILE "notex_highlight_delimiter_adapter.inc"
#include "margin_view_fixture.inc"
#undef HIGHLIGHT_FIXTURE_FILE
#include "../engine/scintilla_margin_view_native.inc"
#include "../engine/scintilla_margin_view_methods.inc"
}
namespace OriginalMargin {
#define HIGHLIGHT_FIXTURE_FILE "notex_reference_highlight_delimiter.inc"
#include "margin_view_fixture.inc"
#undef HIGHLIGHT_FIXTURE_FILE
#include "notex_reference_margin_view_policy.inc"
}
extern "C" int notex_margin_folding_mark(int,int,bool,bool,bool,bool,int,int)noexcept;
extern "C" int notex_margin_highlight_part(unsigned int,bool,bool,bool)noexcept;
namespace {
bool Highlights() {
	PortMargin::HighlightDelimiter a;OriginalMargin::HighlightDelimiter b;
	static_assert(sizeof(a)==sizeof(b)&&alignof(decltype(a))==alignof(decltype(b)));
	static_assert(std::is_trivially_copyable_v<decltype(a)>);
	for(bool enabled:{false,true})for(int begin:{-1,0,1,5})for(int end:{-1,0,3,8})for(int before:{-1,2})for(int after:{-1,4}){
		a.SetEnabled(enabled);b.SetEnabled(enabled);a.Set(begin,end,before,after);b.Set(begin,end,before,after);
		for(int line=-2;line<11;++line){
			if(a.NeedsDrawing(line)!=b.NeedsDrawing(line)||a.IsFoldBlockHighlighted(line)!=b.IsFoldBlockHighlighted(line)||a.IsHeadOfFoldBlock(line)!=b.IsHeadOfFoldBlock(line)||a.IsBodyOfFoldBlock(line)!=b.IsBodyOfFoldBlock(line)||a.IsTailOfFoldBlock(line)!=b.IsTailOfFoldBlock(line))return false;
			unsigned flags=static_cast<unsigned>(b.IsFoldBlockHighlighted(line))|(static_cast<unsigned>(b.IsBodyOfFoldBlock(line))<<1)|(static_cast<unsigned>(b.IsHeadOfFoldBlock(line))<<2)|(static_cast<unsigned>(b.IsTailOfFoldBlock(line))<<3);
			for(bool first:{false,true})for(bool head:{false,true})for(bool expanded:{false,true})if(notex_margin_highlight_part(flags,first,head,expanded)!=static_cast<int>(OriginalMargin::PartForFoldHighlight(b,line,first,head,expanded)))return false;
		}
	}
	return true;
}
bool Folding() {
	for(int level:{0,0x3ff,0x400,0x401,0x405})for(int next:{0,0x3ff,0x400,0x401,0x405})for(int flags:{0,0x1000,0x2000,0x3000})for(int nextFlags:{0,0x1000,0x2000,0x3000})
	for(bool first:{false,true})for(bool last:{false,true})for(bool expanded:{false,true})for(bool white:{false,true})for(int open:{26,31})for(int end:{25,30}){
		const int actual=notex_margin_folding_mark(level|flags,next|nextFlags,first,last,expanded,white,open,end);
		const int expected=OriginalMargin::FoldingMark(static_cast<Scintilla::FoldLevel>(level|flags),static_cast<Scintilla::FoldLevel>(next|nextFlags),first,last,expanded,white,static_cast<Scintilla::MarkerOutline>(open),static_cast<Scintilla::MarkerOutline>(end));
		if(actual!=expected)return false;
	}
	return true;
}
template<typename A,typename B>bool Events(const A &a,const B &b){
	if(a.trace.events.size()!=b.trace.events.size()){std::fprintf(stderr,"event counts %zu/%zu\n",a.trace.events.size(),b.trace.events.size());return false;}
	for(size_t index=0;index<a.trace.events.size();++index){const auto &x=a.trace.events[index];const auto &y=b.trace.events[index];
		if(x.operation!=y.operation||x.id!=y.id||x.first!=y.first||x.second!=y.second||!(x.rectangle==y.rectangle)||x.real!=y.real||x.text!=y.text){std::fprintf(stderr,"event %zu op %d/%d args %td/%td text [%s]/[%s]\n",index,x.operation,y.operation,x.first,y.first,x.text.c_str(),y.text.c_str());return false;}}
	return true;
}
template<typename A,typename B>void Configure(A &a,B &b,int variant){
	a.model.top=b.model.top=variant%3;
	a.model.origin.y=b.model.origin.y=(variant%4)-0.5;
	a.model.foldFlags=b.model.foldFlags=static_cast<Scintilla::FoldFlag>((variant%4)*0x40);
	a.document.multipleStyles=b.document.multipleStyles=variant%2==0;
	a.document.absentText=b.document.absentText=variant%7==0;
	a.view.validMargin=b.view.validMargin=variant%5!=0;
	a.margin.highlightDelimiter.SetEnabled(variant%3!=0);b.margin.highlightDelimiter.SetEnabled(variant%3!=0);
	a.view.wrap.visualFlags=b.view.wrap.visualFlags=variant%2?Scintilla::WrapVisualFlag::Margin:Scintilla::WrapVisualFlag::None;
	a.margin.customDrawWrapMarker=variant%3==0?PortMargin::CustomWrap:nullptr;b.margin.customDrawWrapMarker=variant%3==0?OriginalMargin::CustomWrap:nullptr;
}
bool Draws(){
	for(int variant=0;variant<42;++variant){
		PortMargin::Scene a;OriginalMargin::Scene b;Configure(a,b,variant);
		a.margin.RefreshPixMaps(&a.surface,a.view);b.margin.RefreshPixMaps(&b.surface,b.view);
		PortMargin::PRectangle rectangle(0,0,200,48),margin(0,0,125,40);
		a.margin.PaintMargin(&a.surface,2,rectangle,margin,a.model,a.view);b.margin.PaintMargin(&b.surface,2,rectangle,margin,b.model,b.view);
		if(!Events(a,b)){std::fprintf(stderr,"paint variant %d\n",variant);return false;}
		a.margin.DropGraphics();b.margin.DropGraphics();if(!Events(a,b))return false;
	}
	for(int style=0;style<7;++style)for(int variant=0;variant<12;++variant){
		PortMargin::Scene a;OriginalMargin::Scene b;Configure(a,b,variant);
		a.view.ms[0].style=b.view.ms[0].style=static_cast<Scintilla::MarginType>(style);a.view.ms[0].mask=b.view.ms[0].mask=-1;
		a.margin.PaintOneMargin(&a.surface,PortMargin::PRectangle(0,0,200,48),PortMargin::PRectangle(0,0,45,40),a.view.ms[0],a.model,a.view);
		b.margin.PaintOneMargin(&b.surface,OriginalMargin::PRectangle(0,0,200,48),OriginalMargin::PRectangle(0,0,45,40),b.view.ms[0],b.model,b.view);
		if(!Events(a,b)){std::fprintf(stderr,"one margin style %d variant %d\n",style,variant);return false;}
	}
	return true;
}
bool Patterns(){
	for(int variant=0;variant<8;++variant){
		PortMargin::Scene a;OriginalMargin::Scene b;
		if(variant&1){a.view.selbarlight=b.view.selbarlight=PortMargin::ColourRGBA(0xFF123456);}
		if(variant&2){a.view.foldmarginColour=b.view.foldmarginColour=PortMargin::ColourRGBA(0xAB123456);}
		if(variant&4){a.view.foldmarginHighlightColour=b.view.foldmarginHighlightColour=PortMargin::ColourRGBA(0xCD987654);}
		a.margin.pixmapSelPattern=a.surface.AllocatePixMap(8,8);b.margin.pixmapSelPattern=b.surface.AllocatePixMap(8,8);
		a.margin.RefreshPixMaps(&a.surface,a.view);b.margin.RefreshPixMaps(&b.surface,b.view);
		a.margin.RefreshPixMaps(&a.surface,a.view);b.margin.RefreshPixMaps(&b.surface,b.view);
		if(!Events(a,b))return false;
	}
	return true;
}
bool Exceptions(){
	for(int fail=0;fail<20;++fail){
		PortMargin::Scene a;OriginalMargin::Scene b;
		a.trace.failDraw=b.trace.failDraw=fail;
		bool first=false,second=false;
		try{a.margin.RefreshPixMaps(&a.surface,a.view);}catch(const std::runtime_error &){first=true;}
		try{b.margin.RefreshPixMaps(&b.surface,b.view);}catch(const std::runtime_error &){second=true;}
		if(first!=second||static_cast<bool>(a.margin.pixmapSelPattern)!=static_cast<bool>(b.margin.pixmapSelPattern)||static_cast<bool>(a.margin.pixmapSelPatternOffset1)!=static_cast<bool>(b.margin.pixmapSelPatternOffset1)||!Events(a,b))return false;
	}
	for(int fail=0;fail<20;++fail){
		PortMargin::Scene a;OriginalMargin::Scene b;
		a.margin.RefreshPixMaps(&a.surface,a.view);b.margin.RefreshPixMaps(&b.surface,b.view);
		a.trace.failDraw=a.trace.drawSteps+fail;b.trace.failDraw=b.trace.drawSteps+fail;
		bool first=false,second=false;
		try{a.margin.PaintMargin(&a.surface,0,PortMargin::PRectangle(0,0,200,48),PortMargin::PRectangle(0,0,125,40),a.model,a.view);}catch(const std::runtime_error &){first=true;}
		try{b.margin.PaintMargin(&b.surface,0,OriginalMargin::PRectangle(0,0,200,48),OriginalMargin::PRectangle(0,0,125,40),b.model,b.view);}catch(const std::runtime_error &){second=true;}
		if(first!=second||!Events(a,b))return false;
	}
	return true;
}
}
extern "C" bool notex_compare_margin_view_reference(){
	if(!Highlights()||!Folding()){std::fputs("margin fold/highlight comparison failed\n",stderr);return false;}
	if(!Patterns()||!Draws()||!Exceptions()){std::fputs("margin rendering/exception comparison failed\n",stderr);return false;}
	std::puts("PASS original MarginView checkerboards, folding, wrapped/text/number margins, marker ordering, callbacks and exceptions");return true;
}
