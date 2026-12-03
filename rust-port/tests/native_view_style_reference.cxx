#include <algorithm>
#include <array>
#include <cassert>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <exception>
#include <limits>
#include <map>
#include <memory>
#include <new>
#include <numeric>
#include <optional>
#include <set>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Debugging.h"
#include "Geometry.h"
#include "Platform.h"
#include "Position.h"
#include "Style.h"
#ifdef NOTEX_VIEW_STYLE_STANDALONE
#include "../../scintilla/src/Style.cxx"
namespace Scintilla::Internal::Platform { int DefaultFontSize() { return 10; } }
#endif

namespace PortView {
#include "view_style_fixture.inc"
#include "../engine/scintilla_view_style_native.inc"
#include "../engine/scintilla_view_style_methods.inc"
#include "notex_view_style_ownership_fixture.inc"
}
namespace OriginalView {
#include "view_style_fixture.inc"
#include "notex_reference_view_style_policy.inc"
#include "notex_reference_view_style_ownership.inc"
}

#ifdef NOTEX_VIEW_STYLE_ALLOCATION_TEST
static int failAllocation=-1;
void *operator new(size_t length) {
	if (failAllocation == 0) { failAllocation=-1; throw std::bad_alloc(); }
	if (failAllocation > 0) --failAllocation;
	if (void *value=std::malloc(length ? length : 1)) return value;
	throw std::bad_alloc();
}
void operator delete(void *value) noexcept { std::free(value); }
void operator delete(void *value, size_t) noexcept { std::free(value); }
#endif

namespace {
using namespace Scintilla;
bool Number(double a, double b) { return (std::isnan(a) && std::isnan(b)) || std::memcmp(&a,&b,sizeof(a)) == 0; }
template<typename A,typename B> bool Metrics(const A &a,const B &b) {
	return Number(a.ascent,b.ascent) && Number(a.descent,b.descent) && Number(a.capitalHeight,b.capitalHeight) &&
		Number(a.aveCharWidth,b.aveCharWidth) && Number(a.monospaceCharacterWidth,b.monospaceCharacterWidth) &&
		Number(a.spaceWidth,b.spaceWidth) && a.monospaceASCII == b.monospaceASCII && a.sizeZoomed == b.sizeZoomed;
}
bool Same(const PortView::ViewStyle &a,const OriginalView::ViewStyle &b) {
	if (a.fixedColumnWidth!=b.fixedColumnWidth || a.maskInLine!=b.maskInLine || a.maskDrawInText!=b.maskDrawInText || a.maskDrawWrapped!=b.maskDrawWrapped ||
		a.largestMarkerHeight!=b.largestMarkerHeight || a.styles.size()!=b.styles.size() || a.nextExtendedStyle!=b.nextExtendedStyle ||
		a.indicatorsDynamic!=b.indicatorsDynamic || a.indicatorsSetFore!=b.indicatorsSetFore || a.lineHeight!=b.lineHeight || a.lineOverlap!=b.lineOverlap ||
		a.someStylesProtected!=b.someStylesProtected || a.someStylesForceCase!=b.someStylesForceCase || a.textStart!=b.textStart ||
		!Number(a.maxAscent,b.maxAscent) || !Number(a.maxDescent,b.maxDescent) || !Number(a.aveCharWidth,b.aveCharWidth) || !Number(a.spaceWidth,b.spaceWidth) ||
		!Number(a.tabWidth,b.tabWidth) || !Number(a.controlCharWidth,b.controlCharWidth) || a.elementColours!=b.elementColours || a.elementBaseColours!=b.elementBaseColours ||
		a.theMultiEdge.size()!=b.theMultiEdge.size()) return false;
	for(size_t index=0;index<a.styles.size();++index) {
		const auto &x=a.styles[index]; const auto &y=b.styles[index];
		if(!Metrics(x,y) || x.size!=y.size || x.weight!=y.weight || x.italic!=y.italic || x.extraFontFlag!=y.extraFontFlag || x.fore!=y.fore || x.back!=y.back ||
			static_cast<int>(x.caseForce)!=static_cast<int>(y.caseForce) || x.changeable!=y.changeable || x.visible!=y.visible) return false;
		if((!x.fontName)!=(!y.fontName) || (x.fontName && std::strcmp(x.fontName,y.fontName))) return false;
	}
	for(size_t index=0;index<a.theMultiEdge.size();++index) if(a.theMultiEdge[index].column!=b.theMultiEdge[index].column || a.theMultiEdge[index].colour!=b.theMultiEdge[index].colour) return false;
	return true;
}
bool MarginsAndColours() {
	PortView::ViewStyle a; OriginalView::ViewStyle b;
	if(!Same(a,b)) return false;
	unsigned seed=0xBA161218;
	for(int iteration=0;iteration<1000;++iteration) {
		seed=seed*1664525U+1013904223U;
		a.marginInside=b.marginInside=(seed&1)!=0;
		a.leftMarginWidth=b.leftMarginWidth=static_cast<int>((seed>>1)%30)-5;
		a.lineHeight=b.lineHeight=static_cast<int>((seed>>8)%80)+3;
		for(size_t index=0;index<a.ms.size();++index) {
			seed=seed*1664525U+1013904223U;
			a.ms[index].width=b.ms[index].width=static_cast<int>(seed%30)-3;
			a.ms[index].mask=b.ms[index].mask=static_cast<int>(seed);
			if(a.ms[index].ShowsFolding()!=b.ms[index].ShowsFolding()) return false;
		}
		for(size_t index=0;index<a.markers.size();++index) {
			seed=seed*1664525U+1013904223U;
			constexpr MarkerSymbol kinds[]={MarkerSymbol::Circle,MarkerSymbol::Empty,MarkerSymbol::Background,MarkerSymbol::Underline,MarkerSymbol::Bar,MarkerSymbol::Pixmap,MarkerSymbol::RgbaImage};
			a.markers[index].markType=b.markers[index].markType=kinds[seed%std::size(kinds)];
			a.markers[index].layer=b.markers[index].layer=static_cast<Layer>((seed>>7)%3);
			a.markers[index].back=b.markers[index].back=PortView::ColourRGBA(static_cast<int>(seed));
			const int height=static_cast<int>((seed>>12)%200);
			a.markers[index].pxpm=std::make_unique<PortView::XPM>(height); b.markers[index].pxpm=std::make_unique<OriginalView::XPM>(height);
			a.markers[index].image=std::make_unique<PortView::RGBAImage>(height/2); b.markers[index].image=std::make_unique<OriginalView::RGBAImage>(height/2);
		}
		a.CalculateMarginWidthAndMask(); b.CalculateMarginWidthAndMask();
		a.CalcLargestMarkerHeight(); b.CalcLargestMarkerHeight();
		for(double x=-100;x<200;x+=3.5) if(a.MarginFromLocation(PortView::Point(x,0))!=b.MarginFromLocation(OriginalView::Point(x,0))) return false;
		a.caretLine.frame=b.caretLine.frame=static_cast<int>(seed%40)-2;
		a.caretLine.alwaysShow=b.caretLine.alwaysShow=(seed&4)!=0;
		a.caretLine.layer=b.caretLine.layer=static_cast<Layer>((seed>>3)%3);
		const Element element=static_cast<Element>(static_cast<int>((seed>>9)%90)-3);
		const PortView::ColourRGBA colour(static_cast<int>(seed));
		if(a.SetElementColour(element,colour)!=b.SetElementColour(element,colour) || a.SetElementColour(element,colour)!=b.SetElementColour(element,colour)) return false;
		a.elementColours[Element::CaretLineBack]=(seed&8)?std::make_optional(colour):std::nullopt;
		b.elementColours[Element::CaretLineBack]=(seed&8)?std::make_optional(colour):std::nullopt;
		if(a.SetElementBase(Element::CaretLineBack,colour)!=b.SetElementBase(Element::CaretLineBack,colour)) return false;
		for(bool active:{false,true}) for(bool contains:{false,true}) if(a.Background(static_cast<int>(seed),active,contains)!=b.Background(static_cast<int>(seed),active,contains) || a.IsLineFrameOpaque(active,contains)!=b.IsLineFrameOpaque(active,contains)) return false;
		a.selection.layer=b.selection.layer=static_cast<Layer>(seed%3);
		a.viewWhitespace=b.viewWhitespace=static_cast<WhiteSpace>(seed%5);
		if(a.GetFrameWidth()!=b.GetFrameWidth() || a.SelectionBackgroundDrawn()!=b.SelectionBackgroundDrawn() || a.SelectionTextDrawn()!=b.SelectionTextDrawn() ||
			a.WhitespaceBackgroundDrawn()!=b.WhitespaceBackgroundDrawn() || a.WhiteSpaceVisible(false)!=b.WhiteSpaceVisible(false) || a.WhiteSpaceVisible(true)!=b.WhiteSpaceVisible(true) || a.WrapColour()!=b.WrapColour()) return false;
		const int alpha=static_cast<int>((seed>>11)%600)-100;
		a.SetElementAlpha(element,alpha); b.SetElementAlpha(element,alpha);
		a.SetElementRGB(element,static_cast<int>(seed^0x87654321U)); b.SetElementRGB(element,static_cast<int>(seed^0x87654321U));
		if(a.ElementColour(element)!=b.ElementColour(element) || a.ElementColourForced(element)!=b.ElementColourForced(element) || a.ElementIsSet(element)!=b.ElementIsSet(element) || a.ElementAllowsTranslucent(element)!=b.ElementAllowsTranslucent(element)) return false;
		if(a.ResetElement(element)!=b.ResetElement(element)) return false;
		const int column=static_cast<int>((seed>>17)%40)-20;
		a.AddMultiEdge(column,colour); b.AddMultiEdge(column,colour);
		if(!Same(a,b)) return false;
	}
    return !a.ValidStyle(std::numeric_limits<size_t>::max()) && !b.ValidStyle(std::numeric_limits<size_t>::max());
}
bool Fonts() {
	PortView::FontSpecification specification("font",1100);
	for(int mode=0;mode<7;++mode) for(bool mono:{false,true}) for(int zoom:{-100,-5,0,2,30}) {
		PortView::Surface a; OriginalView::Surface b;
		PortView::FontRealised x; OriginalView::FontRealised y;
		specification.checkMonospaced=mono;
		if(mode==1) { a.widths[2]=b.widths[2]=7.0000001; }
		if(mode==2) { a.widths[2]=b.widths[2]=7.01; }
		if(mode==3) { a.widths.fill(-1); b.widths.fill(-1); }
		if(mode==4) { a.widths[0]=b.widths[0]=std::numeric_limits<double>::quiet_NaN(); }
		if(mode==5) { a.widths[50]=b.widths[50]=std::numeric_limits<double>::quiet_NaN(); }
		if(mode==6) { a.deviceOverride=b.deviceOverride=1073741823; }
		PortView::Font::trace=&a.trace; OriginalView::Font::trace=&b.trace;
		x.Realise(a,zoom,Technology::DirectWrite,specification,"ko-KR"); y.Realise(b,zoom,Technology::DirectWrite,specification,"ko-KR");
		if(!Metrics(x.measurements,y.measurements) || !Number(x.font->parameters.size,y.font->parameters.size) || a.trace.count!=b.trace.count || !std::equal(a.trace.events.begin(),a.trace.events.begin()+a.trace.count,b.trace.events.begin())) return false;
	}
	for(int fail=0;fail<8;++fail) {
		PortView::Surface a; OriginalView::Surface b;
		PortView::FontRealised x; OriginalView::FontRealised y;
		a.trace.fail=b.trace.fail=fail;
		PortView::Font::trace=&a.trace; OriginalView::Font::trace=&b.trace;
		specification.checkMonospaced=true;
		bool first=false,second=false;
		try{x.Realise(a,3,Technology::Default,specification,"en");}catch(const std::runtime_error &){first=true;}
		try{y.Realise(b,3,Technology::Default,specification,"en");}catch(const std::runtime_error &){second=true;}
		if(first!=second || !Metrics(x.measurements,y.measurements)) return false;
	}
	PortView::Font::trace=nullptr; OriginalView::Font::trace=nullptr;
	return true;
}
template<typename A,typename B> void SetupRefresh(A &a,B &b) {
	for(size_t index=0;index<a.styles.size();++index) {
		a.styles[index].fontName=a.styles[32].fontName; b.styles[index].fontName=b.styles[32].fontName;
		a.styles[index].size=b.styles[index].size=1000+static_cast<int>(index%4)*100;
		a.styles[index].checkMonospaced=b.styles[index].checkMonospaced=index%3==0;
	}
	a.styles[3].visible=b.styles[3].visible=false;
	using ACase=typename std::remove_reference_t<decltype(a.styles[5])>::CaseForce;
	using BCase=typename std::remove_reference_t<decltype(b.styles[5])>::CaseForce;
	 a.styles[5].caseForce=ACase::upper; b.styles[5].caseForce=BCase::upper;
	 a.zoomLevel=b.zoomLevel=2; a.extraAscent=b.extraAscent=-3; a.extraDescent=b.extraDescent=4;
	 a.autocStyle=b.autocStyle=4; a.controlCharSymbol=b.controlCharSymbol=0x100;
	 a.indicators[3].sacHover.style=b.indicators[3].sacHover.style=IndicatorStyle::TextFore;
}
bool RefreshAndCopies() {
	PortView::ViewStyle a(64); OriginalView::ViewStyle b(64);
	SetupRefresh(a,b);
	PortView::Surface first; OriginalView::Surface second;
	PortView::Font::trace=&first.trace; OriginalView::Font::trace=&second.trace;
	a.Refresh(first,4); b.Refresh(second,4);
	if(!Same(a,b) || first.trace.count!=second.trace.count || !std::equal(first.trace.events.begin(),first.trace.events.begin()+first.trace.count,second.trace.events.begin())) return false;
	PortView::ViewStyle copy(a); OriginalView::ViewStyle oldCopy(b);
	if(!Same(copy,oldCopy)) return false;
	a.ClearStyles(); b.ClearStyles();
	if(!Same(a,b)) return false;
	for(int amount:{0,1,17,100}) if(a.AllocateExtendedStyles(amount)!=b.AllocateExtendedStyles(amount) || !Same(a,b)) return false;
	a.ReleaseAllExtendedStyles(); b.ReleaseAllExtendedStyles();
	a.EnsureStyle(999); b.EnsureStyle(999);
	for(int value:{-1,0,1,2,3,15,255}) {
		if(a.SetWrapState(static_cast<Wrap>(value))!=b.SetWrapState(static_cast<Wrap>(value)) ||
			a.SetWrapVisualFlags(static_cast<WrapVisualFlag>(value))!=b.SetWrapVisualFlags(static_cast<WrapVisualFlag>(value)) ||
			a.SetWrapVisualFlagsLocation(static_cast<WrapVisualLocation>(value))!=b.SetWrapVisualFlagsLocation(static_cast<WrapVisualLocation>(value)) ||
			a.SetWrapVisualStartIndent(value)!=b.SetWrapVisualStartIndent(value) ||
			a.SetWrapIndentMode(static_cast<WrapIndentMode>(value))!=b.SetWrapIndentMode(static_cast<WrapIndentMode>(value))) return false;
	}
	a.elementColours[Element::WhiteSpace]=std::nullopt; b.elementColours[Element::WhiteSpace]=std::nullopt;
	if(a.SetElementColour(Element::WhiteSpace,PortView::black)!=b.SetElementColour(Element::WhiteSpace,OriginalView::black)) return false;
	if(a.SetElementColourOptional(Element::WhiteSpace,1,0x123456)!=b.SetElementColourOptional(Element::WhiteSpace,1,0x123456)) return false;
	if(a.SetElementColourOptional(Element::WhiteSpace,0,0)!=b.SetElementColourOptional(Element::WhiteSpace,0,0)) return false;
	PortView::Font::trace=nullptr; OriginalView::Font::trace=nullptr;
	if(!Same(a,b)) return false;
	bool failureA=false,failureB=false;
	try{a.EnsureStyle(std::numeric_limits<size_t>::max()-1);}catch(const std::length_error &){failureA=true;}
	try{b.EnsureStyle(std::numeric_limits<size_t>::max()-1);}catch(const std::length_error &){failureB=true;}
	if(!failureA || !failureB || !Same(a,b)) return false;
	a.EnsureStyle(std::numeric_limits<size_t>::max()); b.EnsureStyle(std::numeric_limits<size_t>::max());
	return a.styles.empty() && b.styles.empty() && Same(a,b);
}
bool NonfiniteRefresh() {
	for(int mode=0;mode<3;++mode) {
		PortView::ViewStyle a(64); OriginalView::ViewStyle b(64);
		SetupRefresh(a,b);
		PortView::Surface first; OriginalView::Surface second;
		if(mode==0) first.ascent=second.ascent=std::numeric_limits<double>::quiet_NaN();
		if(mode==1) first.descent=second.descent=std::numeric_limits<double>::quiet_NaN();
		if(mode==2) {first.ascent=second.ascent=-1000.; first.descent=second.descent=-2000.;}
		PortView::Font::trace=&first.trace; OriginalView::Font::trace=&second.trace;
		a.Refresh(first,-3); b.Refresh(second,-3);
		if(!Same(a,b)) return false;
	}
	PortView::Font::trace=nullptr; OriginalView::Font::trace=nullptr;
	return true;
}
template<typename View> void ExtendDuringMetrics(void *context) {
	auto &view=*static_cast<View *>(context);
	view.EnsureStyle(79);
	view.styles.back().visible=false;
	using Case=typename std::remove_reference_t<decltype(view.styles.back())>::CaseForce;
	view.styles.back().caseForce=Case::upper;
}
bool ReentrantRefresh() {
	PortView::ViewStyle a(64); OriginalView::ViewStyle b(64); SetupRefresh(a,b);
	for(auto &style:a.styles) {style.visible=true;style.caseForce=PortView::Style::CaseForce::mixed;}
	for(auto &style:b.styles) {style.visible=true;style.caseForce=OriginalView::Style::CaseForce::mixed;}
	PortView::Surface first; OriginalView::Surface second;
	first.mutateStyles=ExtendDuringMetrics<PortView::ViewStyle>; first.mutationContext=&a;
	second.mutateStyles=ExtendDuringMetrics<OriginalView::ViewStyle>; second.mutationContext=&b;
	PortView::Font::trace=&first.trace; OriginalView::Font::trace=&second.trace;
	a.Refresh(first,4); b.Refresh(second,4);
	PortView::Font::trace=nullptr; OriginalView::Font::trace=nullptr;
	return Same(a,b) && a.styles.size()==80 && a.styles.back().font && a.someStylesProtected && a.someStylesForceCase;
}
bool AllocationFailure() {
#ifdef NOTEX_VIEW_STYLE_ALLOCATION_TEST
	for(int fail=0;fail<18;++fail) {
		PortView::ViewStyle a(64); OriginalView::ViewStyle b(64); SetupRefresh(a,b);
		PortView::Surface first; OriginalView::Surface second;
		PortView::Font::trace=&first.trace; OriginalView::Font::trace=&second.trace;
		bool x=false,y=false;
		failAllocation=fail;
		try{a.Refresh(first,8);}catch(const std::bad_alloc &){x=true;}
		failAllocation=fail;
		try{b.Refresh(second,8);}catch(const std::bad_alloc &){y=true;}
		failAllocation=-1;
		if(x!=y || !Same(a,b)) return false;
	}
#endif
	PortView::Font::trace=nullptr; OriginalView::Font::trace=nullptr;
	return true;
}
}
extern "C" bool notex_compare_view_style_reference() {
	if(!MarginsAndColours()) {std::fputs("ViewStyle margin/colour comparison failed\n",stderr);return false;}
	if(!Fonts()) {std::fputs("FontRealised metric/exception comparison failed\n",stderr);return false;}
	if(!RefreshAndCopies() || !NonfiniteRefresh() || !ReentrantRefresh() || !AllocationFailure()) {std::fputs("ViewStyle refresh/copy/allocation comparison failed\n",stderr);return false;}
	std::puts("PASS original ViewStyle font metrics, refresh passes, margins, marker precedence, colours, copies and exceptions");
	return true;
}
