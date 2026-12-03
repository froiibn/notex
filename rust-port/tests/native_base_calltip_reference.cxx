#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <memory>
#include <optional>
#include <stdexcept>
#include <vector>
#include "ScintillaTypes.h"
#include "Position.h"
#include "Geometry.h"
struct TipInput {bool styled,margin,flip;int lineHeight,failure;Scintilla::Internal::PRectangle popup,client;};
struct TipEvent {int op;double first,second;Scintilla::Internal::PRectangle rectangle;bool operator==(const TipEvent &other)const{return op==other.op&&first==other.first&&second==other.second&&rectangle==other.rectangle;}};
namespace OriginalTip {
#include "base_calltip_fixture.inc"
#include "notex_reference_base_calltip.inc"
}
namespace PortTip {
#include "base_calltip_fixture.inc"
#include "notex_base_calltip_adapter.inc"
}
namespace OriginalDefaults {
using Scintilla::PopUp;using Scintilla::MultiAutoComplete;
struct ScintillaBase{PopUp displayPopupMenu;int listType,maxListWidth;MultiAutoComplete multiAutoCMode;ScintillaBase();};
#include "notex_reference_base_defaults.inc"
}
namespace PortDefaults {
using Scintilla::PopUp;using Scintilla::MultiAutoComplete;
struct ScintillaBase{PopUp displayPopupMenu;int listType,maxListWidth;MultiAutoComplete multiAutoCMode;ScintillaBase();};
#include "notex_base_defaults_adapter.inc"
}
extern "C" bool notex_compare_base_calltip_reference(){
	OriginalDefaults::ScintillaBase before;PortDefaults::ScintillaBase after;
	if(before.displayPopupMenu!=after.displayPopupMenu||before.listType!=after.listType||before.maxListWidth!=after.maxListWidth||before.multiAutoCMode!=after.multiAutoCMode)return false;
	const double coordinates[]{-200.75,-10.25,0.0,3.5,59.75,128.25,1000.0};
	size_t cases=0;
	for(int flags=0;flags<8;++flags)for(double top:coordinates)for(double height:coordinates)for(int failure=-1;failure<12;++failure){
		TipInput input{!!(flags&1),!!(flags&2),!!(flags&4),13,failure,Scintilla::Internal::PRectangle(2.25,top,100.5,top+height),Scintilla::Internal::PRectangle(0,0,200,100)};
		OriginalTip::ScintillaBase original(input);PortTip::ScintillaBase port(input);
		bool firstThrown=false,secondThrown=false;
		try{original.CallTipShow(Scintilla::Internal::Point(5.75,7.125),"signature");}catch(const std::runtime_error&){firstThrown=true;}
		try{port.CallTipShow(Scintilla::Internal::Point(5.75,7.125),"signature");}catch(const std::runtime_error&){secondThrown=true;}
		if(firstThrown!=secondThrown||original.events!=port.events){std::fprintf(stderr,"Calltip mismatch flags=%d top=%g height=%g failure=%d\n",flags,top,height,failure);return false;}
		++cases;
	}
	std::printf("PASS original calltip %zu style/placement/overflow/reentrant state and unwind lifetime traces\n",cases);return true;
}
