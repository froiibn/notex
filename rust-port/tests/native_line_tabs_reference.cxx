#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <exception>
#include <memory>
#include <new>
#include <optional>
#include <stdexcept>
#include <string_view>
#include <type_traits>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Debugging.h"
#include "Position.h"
#include "SplitVector.h"
#include "CellBuffer.h"
#ifdef NOTEX_LINE_TABS_ALLOCATION_TEST
static int failAllocation=-1;
void *operator new(size_t length){if(failAllocation==0){failAllocation=-1;throw std::bad_alloc();}if(failAllocation>0)--failAllocation;if(void *value=std::malloc(length?length:1))return value;throw std::bad_alloc();}
void operator delete(void *value)noexcept{std::free(value);}
void operator delete(void *value,size_t)noexcept{std::free(value);}
#endif
namespace OriginalTabs {
using Scintilla::Internal::SplitVector;
using Scintilla::Internal::PerLine;
#include "notex_line_tabs_class.inc"
#include "notex_reference_line_tabs.inc"
}
namespace PortTabs {
using Scintilla::Internal::SplitVector;
using Scintilla::Internal::PerLine;
#include "notex_line_tabs_class.inc"
#include "notex_line_tabs_adapter.inc"
}
extern "C" bool notex_compare_line_tabs_reference(){
	static_assert(sizeof(OriginalTabs::LineTabstops)==sizeof(PortTabs::LineTabstops));
	OriginalTabs::LineTabstops original;PortTabs::LineTabstops port;
	uint32_t random=0x94BFE17;
	for(int step=0;step<32000;++step){
		random=random*1664525u+1013904223u;
		const auto line=static_cast<Sci::Line>((random>>8)%25);
		const int value=static_cast<int>((random>>16)%301)-100;
		switch(random%8){
		case 0:if(original.AddTabstop(line,value)!=port.AddTabstop(line,value))return false;break;
		case 1:if(original.ClearTabstops(line)!=port.ClearTabstops(line))return false;break;
		case 2:original.InsertLine(line);port.InsertLine(line);break;
		case 3:original.InsertLines(line,random%4);port.InsertLines(line,random%4);break;
		case 4:original.RemoveLine(line);port.RemoveLine(line);break;
		case 5:if(step%17==0){original.Init();port.Init();}break;
		default:if(original.AddTabstop(line,value)!=port.AddTabstop(line,value))return false;break;
		}
		for(Sci::Line check=0;check<35;++check)for(int x=-110;x<220;x+=17){
			if(original.GetNextTabstop(check,x)!=port.GetNextTabstop(check,x)){
				std::fprintf(stderr,"Tabstop mismatch step=%d line=%td x=%d\n",step,check,x);return false;
			}
		}
	}
#ifdef NOTEX_LINE_TABS_ALLOCATION_TEST
	for(int allocation=0;allocation<12;++allocation){
		OriginalTabs::LineTabstops before;PortTabs::LineTabstops after;
		bool firstThrown=false,secondThrown=false;
		failAllocation=allocation;try{before.AddTabstop(33,12);}catch(const std::bad_alloc&){firstThrown=true;}
		failAllocation=allocation;try{after.AddTabstop(33,12);}catch(const std::bad_alloc&){secondThrown=true;}
		failAllocation=-1;
		if(firstThrown!=secondThrown)return false;
		for(Sci::Line line=0;line<40;++line)if(before.GetNextTabstop(line,-1)!=after.GetNextTabstop(line,-1))return false;
	}
#endif
	std::puts("PASS original line tabstops: 32000 mixed edits, ordered/duplicate inserts, clears and next-stop lookups");return true;
}
