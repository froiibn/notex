#define NOMINMAX
#include <windows.h>
#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <functional>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
namespace Sci {using Position=ptrdiff_t;using Line=ptrdiff_t;}
namespace {
struct PRectangle {double width;double Width()const noexcept{return width;}};
struct HorizontalScrollRange {int pageWidth,documentWidth;};
using Event=std::tuple<int,int,int64_t,int64_t,int64_t,int64_t>;
struct Base {std::array<SCROLLINFO,2> bars{};bool visible=true,verticalScrollBarVisible=true,get=true;Sci::Line topLine=17;int xOffset=23,scrollWidth=100,page=31;double width=100;std::function<void(int,int,int64_t,int64_t,int64_t,int64_t)> event;
	bool IsVisible()const noexcept{return visible;}
	bool GetScrollInfo(int bar,SCROLLINFO *info)noexcept{event(0,bar,info->fMask,0,0,0);if(!get)return false;const auto &source=bars[bar];if(info->fMask&SIF_RANGE){info->nMin=source.nMin;info->nMax=source.nMax;}if(info->fMask&SIF_PAGE)info->nPage=source.nPage;if(info->fMask&SIF_POS)info->nPos=source.nPos;if(info->fMask&SIF_TRACKPOS)info->nTrackPos=source.nTrackPos;return true;}
	int SetScrollInfo(int bar,SCROLLINFO *info,BOOL redraw)noexcept{event(1,bar,info->fMask,info->nMin,info->nMax,info->nPage);event(2,bar,info->nPos,redraw,0,0);auto &target=bars[bar];if(info->fMask&SIF_RANGE){target.nMin=info->nMin;target.nMax=info->nMax;}if(info->fMask&SIF_PAGE)target.nPage=info->nPage;if(info->fMask&SIF_POS)target.nPos=info->nPos;return target.nPos;}
	void DwellEnd(bool value){event(3,0,value,0,0,0);}HorizontalScrollRange GetHorizontalScrollRange()const{event(4,0,0,0,0,0);return {page,scrollWidth};}void HorizontalScrollTo(int p){event(5,0,p,0,0,0);xOffset=p;}Sci::Line LinesToScroll(){event(6,0,0,0,0,0);return 11;}Sci::Line MaxScrollPos(){event(7,0,0,0,0,0);return 111;}void ScrollTo(Sci::Line p){event(8,0,p,0,0,0);topLine=p;}PRectangle GetTextRectangle()const{event(9,0,0,0,0,0);return {width};}void HorizontalScrollToClamped(int p){event(10,0,p,0,0,0);xOffset=p;}
};
#define DECLARE_WINDOW struct ScintillaWin:Base {void ChangeScrollPos(int,Sci::Position);bool ChangeScrollRange(int,int,int,UINT)noexcept;bool ModifyScrollBars(Sci::Line,Sci::Line);void ScrollMessage(WPARAM);void HorizontalScrollMessage(WPARAM);};
namespace Original {DECLARE_WINDOW
#include "notex_reference_windows_scroll.inc"
}
namespace Port {DECLARE_WINDOW
#include "notex_windows_scroll_adapter.inc"
}
struct Result {std::vector<Event> events;std::string error;std::vector<int64_t> fields;bool result=false;bool operator==(const Result &b)const{return events==b.events&&error==b.error&&fields==b.fields&&result==b.result;}};
template<class D>Result Run(int operation,int flags,Sci::Position value,int action,int failure){D d;Result r;int count=0;d.visible=flags&1;d.verticalScrollBarVisible=flags&2;d.get=flags&4;d.scrollWidth=flags&8?17:100;d.page=flags&16?31:0;d.width=flags&32?110.5:-10.5;for(int bar=0;bar<2;++bar)d.bars[bar]={sizeof(SCROLLINFO),0,-2,99,20,17,71};
	d.event=[&](int op,int bar,int64_t a,int64_t b,int64_t c,int64_t e){r.events.emplace_back(op,bar,a,b,c,e);const bool canThrow=op>=3;if(count++==failure&&canThrow)throw std::runtime_error("operation");if(action==1&&op==0){d.topLine=29;d.xOffset=91;}if(action==2&&op==3){d.bars[bar].nPos=77;}if(action==3&&op==1){d.scrollWidth=1000;}if(action==4&&op==9){d.xOffset=99;d.scrollWidth=999;}if(action==5&&op==1&&bar==0)d.scrollWidth=0;};
	try{switch(operation){case 0:d.ChangeScrollPos(flags&1,value);break;case 1:r.result=d.ChangeScrollRange(flags&1,-2,static_cast<int>(value),static_cast<UINT>(value));break;case 2:r.result=d.ModifyScrollBars(value,value+2);break;case 3:d.ScrollMessage(static_cast<WPARAM>(value));break;case 4:d.HorizontalScrollMessage(static_cast<WPARAM>(value));break;}}
	catch(const std::exception &e){r.error=e.what();}r.fields={d.topLine,d.xOffset,d.scrollWidth};for(const auto &bar:d.bars){r.fields.push_back(bar.nMin);r.fields.push_back(bar.nMax);r.fields.push_back(bar.nPage);r.fields.push_back(bar.nPos);r.fields.push_back(bar.nTrackPos);}return r;
}
}
extern "C" bool notex_compare_windows_scroll_reference(){size_t cases=0;for(int operation=0;operation<5;++operation)for(int flags=0;flags<64;++flags)for(Sci::Position value:{Sci::Position(-5),Sci::Position(0),Sci::Position(1),Sci::Position(2),Sci::Position(3),Sci::Position(4),Sci::Position(5),Sci::Position(6),Sci::Position(7),Sci::Position(8),Sci::Position(17),Sci::Position(0xabcd0004),Sci::Position(1)<<35})for(int action=0;action<6;++action)for(int failure=-1;failure<11;++failure){if(!(Run<Original::ScintillaWin>(operation,flags,value,action,failure)==Run<Port::ScintillaWin>(operation,flags,value,action,failure))){std::fprintf(stderr,"Windows scroll mismatch %d %d %lld %d %d\n",operation,flags,(long long)value,action,failure);return false;}++cases;}std::printf("Windows scroll original differential passed: %zu cases\n",cases);return true;}
