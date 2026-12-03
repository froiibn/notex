#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <exception>
#include <new>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Position.h"
#include "Debugging.h"
#include "Selection.h"
struct ConstructEvent{int op;ptrdiff_t first,second;bool operator==(const ConstructEvent &other)const{return op==other.op&&first==other.first&&second==other.second;}};
namespace OriginalBreakConstruct {
#include "break_construct_fixture.inc"
#include "notex_reference_break_insertion.inc"
#include "notex_reference_break_construct.inc"
#include "notex_reference_layout_x_in_line.inc"
}
namespace PortBreakConstruct {
#include "break_construct_fixture.inc"
#include "notex_break_insertion_adapter.inc"
#include "notex_break_construct_adapter.inc"
}
extern "C" bool notex_compare_break_construct_reference(){
	size_t cases=0;
	for(int flags=0;flags<128;++flags)for(int caret=0;caret<4;++caret)for(int breakFor=0;breakFor<4;++breakFor)for(double start:{-1.0,0.0,5.5,11.5}){
		OriginalBreakConstruct::Frame first;PortBreakConstruct::Frame second;first.mutate=second.mutate=flags&1;first.events.reserve(256);second.events.reserve(256);
		OriginalBreakConstruct::LineLayout before{first,std::vector<unsigned char>(24),flags%15};PortBreakConstruct::LineLayout after{second,std::vector<unsigned char>(24),flags%15};
		for(size_t index=0;index<24;++index)before.styles[index]=after.styles[index]=static_cast<unsigned char>(flags%2?index/3:0);
		OriginalBreakConstruct::Decoration decoBefore(first,0,{3,7,12,20},before);PortBreakConstruct::Decoration decoAfter(second,0,{3,7,12,20},after);
		OriginalBreakConstruct::Decoration otherBefore(first,1,{4,6,17,23},before);PortBreakConstruct::Decoration otherAfter(second,1,{4,6,17,23},after);
		OriginalBreakConstruct::Decorations dsBefore{first,{&decoBefore,&otherBefore}};PortBreakConstruct::Decorations dsAfter{second,{&decoAfter,&otherAfter}};
		OriginalBreakConstruct::Document docBefore{first,&dsBefore};PortBreakConstruct::Document docAfter{second,&dsAfter};
		OriginalBreakConstruct::ViewStyle viewBefore{{static_cast<Scintilla::CaretStyle>(flags&2?0x20:1)},!!(flags&4),!!(flags&8),{{!!(flags&16)},{!!(flags&32)}}};PortBreakConstruct::ViewStyle viewAfter{{viewBefore.caret.style},viewBefore.indicatorsSetFore,viewBefore.inside,{{!!(flags&16)},{!!(flags&32)}}};
		Scintilla::Internal::Selection selection;selection.SetSelection(Scintilla::Internal::SelectionRange(caret*4+1,(3-caret)*4+1));if(flags&64){selection.AddSelectionWithoutTrim(Scintilla::Internal::SelectionRange(8,4));selection.AddSelectionWithoutTrim(Scintilla::Internal::SelectionRange(20,18));}
		OriginalBreakConstruct::SpecialRepresentations repsBefore;PortBreakConstruct::SpecialRepresentations repsAfter;
		OriginalBreakConstruct::BreakFinder original(&before,&selection,{0,15},2,start,static_cast<OriginalBreakConstruct::BreakFinder::BreakFor>(breakFor),&docBefore,&repsBefore,&viewBefore);
		PortBreakConstruct::BreakFinder port(&after,&selection,{0,15},2,start,static_cast<PortBreakConstruct::BreakFinder::BreakFor>(breakFor),&docAfter,&repsAfter,&viewAfter);
		if(original.nextBreak!=port.nextBreak||original.saeNext!=port.saeNext||original.saeCurrentPos!=port.saeCurrentPos||original.subBreak!=port.subBreak||original.selAndEdge!=port.selAndEdge||first.events!=second.events){std::fprintf(stderr,"Break construction mismatch flags=%d caret=%d mode=%d x=%g\n",flags,caret,breakFor,start);return false;}
		for(ptrdiff_t index=0;index<30;++index)if(before.XInLine(index)!=after.XInLine(index))return false;
		++cases;
	}
	std::printf("PASS original break construction %zu selection/curses/indicator/style/viewport/edge traces\n",cases);return true;
}
