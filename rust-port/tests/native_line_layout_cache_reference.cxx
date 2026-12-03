#include <algorithm>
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
#define PLATFORM_ASSERT(expression) do { if (!(expression)) std::abort(); } while (false)
namespace {
int nextLayout=0, failLayout=-1;
std::vector<int> destroyed;
struct LineLayout {
	enum class ValidLevel { invalid, checkTextAndStyle, positions, lines };
	ptrdiff_t number;
	int capacity, identity;
	ValidLevel validity=ValidLevel::lines;
	LineLayout(ptrdiff_t line, int chars):number(line),capacity(chars),identity(nextLayout++) {
		if (failLayout==0) throw std::runtime_error("line layout constructor failure");
		if (failLayout>0) --failLayout;
	}
	~LineLayout() { destroyed.push_back(identity); }
	ptrdiff_t LineNumber() const noexcept { return number; }
	bool CanHold(ptrdiff_t line, int chars) const noexcept { return line==number&&chars<=capacity; }
	void Invalidate(ValidLevel level) noexcept { validity=std::min(validity,level); }
};
}
namespace OriginalLayoutCache {
using Scintilla::LineCache;
#define private public
#include "notex_line_layout_cache_class.inc"
#undef private
LineLayoutCache::LineLayoutCache():level(LineCache::None),maxValidity(LineLayout::ValidLevel::invalid),styleClock(-1) {}
LineLayoutCache::~LineLayoutCache()=default;
#include "notex_line_layout_cache_helpers.inc"
#include "notex_reference_line_layout_cache.inc"
}
namespace PortLayoutCache {
using Scintilla::LineCache;
#define private public
#include "notex_line_layout_cache_class.inc"
#undef private
LineLayoutCache::LineLayoutCache():level(LineCache::None),maxValidity(LineLayout::ValidLevel::invalid),styleClock(-1) {}
LineLayoutCache::~LineLayoutCache()=default;
#include "notex_line_layout_cache_adapter.inc"
}
static bool SameLayout(const std::shared_ptr<LineLayout> &a,const std::shared_ptr<LineLayout> &b) {
	return !!a==!!b&&(!a||(a->number==b->number&&a->capacity==b->capacity&&a->identity==b->identity&&a->validity==b->validity&&a.use_count()==b.use_count()));
}
extern "C" bool notex_compare_line_layout_cache_reference() {
	OriginalLayoutCache::LineLayoutCache original;
	PortLayoutCache::LineLayoutCache port;
	std::vector<std::shared_ptr<LineLayout>> originalHeld,portHeld;
	uint32_t random=0x9ad4ff1;
	for(int step=0;step<64000;++step) {
		random=random*1664525u+1013904223u;
		const auto operation=random%32;
		const ptrdiff_t screen=1+((random>>8)%75), document=1+((random>>16)%600);
		const ptrdiff_t line=(random>>12)%document,caret=(random>>4)%document;
		const int chars=(random>>20)%80, clock=(random>>27)%6;
		std::shared_ptr<LineLayout> first,second;
		auto action=[&](auto &cache,auto &result,auto &held) {
			if(operation<2) cache.SetLevel(static_cast<Scintilla::LineCache>((random>>11)%4));
			else if(operation==2) cache.Deallocate();
			else if(operation<5) cache.Invalidate(static_cast<LineLayout::ValidLevel>((random>>9)%4));
			else if(operation<8) cache.AllocateForLevel(screen,document);
			else {result=cache.Retrieve(line,caret,chars,clock,screen,document); if(step%7==0) held.push_back(result);}
			if(held.size()>23) held.erase(held.begin(),held.begin()+11);
		};
		const int layoutBefore=nextLayout;
		failLayout=step%11==0?0:-1; destroyed.clear();bool firstThrown=false,secondThrown=false;
		try {action(original,first,originalHeld);}catch(const std::runtime_error &){firstThrown=true;}
		const auto destroyedBefore=destroyed; const int layoutAfter=nextLayout;
		nextLayout=layoutBefore;failLayout=step%11==0?0:-1;destroyed.clear();
		try {action(port,second,portHeld);}catch(const std::runtime_error &){secondThrown=true;}
		failLayout=-1;
		if(firstThrown!=secondThrown||layoutAfter!=nextLayout||destroyedBefore!=destroyed||!SameLayout(first,second)||originalHeld.size()!=portHeld.size()||original.level!=port.level||original.maxValidity!=port.maxValidity||original.styleClock!=port.styleClock||original.cache.size()!=port.cache.size()) {
			std::fprintf(stderr,"Layout cache state mismatch step=%d operation=%u\n",step,operation);return false;
		}
		for(size_t index=0;index<original.cache.size();++index) if(!SameLayout(original.cache[index],port.cache[index])) {std::fprintf(stderr,"Layout cache entry mismatch step=%d entry=%zu\n",step,index);return false;}
		for(size_t index=0;index<originalHeld.size();++index) if(!SameLayout(originalHeld[index],portHeld[index]))return false;
		if(original.level==Scintilla::LineCache::Page&&original.cache.size()>1)for(ptrdiff_t probe=0;probe<1000;probe+=19)if(original.EntryForLine(probe)!=port.EntryForLine(probe))return false;
	}
	std::puts("PASS original layout cache 64000 mixed edits, page rehash, caret promotion, invalidation, shared ownership and constructor exceptions");return true;
}
