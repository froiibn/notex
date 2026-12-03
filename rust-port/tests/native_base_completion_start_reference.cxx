#include <algorithm>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Position.h"
#include "Geometry.h"
struct StartInput {
	bool single,insensitive,margin,unicode,mutate;char separator,typeSeparator;int listType,maxWidth,style,lineHeight,failure,edge;ptrdiff_t caret;
	Scintilla::Internal::Point caretPoint,location;Scintilla::Internal::PRectangle client,monitor,desired;
};
struct StartEvent {int op;ptrdiff_t first,second;Scintilla::Internal::PRectangle rectangle;std::string text;bool operator==(const StartEvent &other)const{return op==other.op&&first==other.first&&second==other.second&&rectangle==other.rectangle&&text==other.text;}};
namespace OriginalStart {
#include "base_completion_start_fixture.inc"
#include "notex_reference_base_completion_start.inc"
}
namespace PortStart {
#include "base_completion_start_fixture.inc"
#include "notex_base_completion_start_adapter.inc"
}
extern "C" bool notex_compare_base_completion_start_reference(){
	using Scintilla::Internal::Point;using Scintilla::Internal::PRectangle;
	const char *lists[]{nullptr,"","one","one?2","one two","one\xfftwo"};
	const ptrdiff_t enteredValues[]{-1,0,1,4};size_t cases=0;
	for(int flags=0;flags<128;++flags)for(const char *list:lists)for(ptrdiff_t entered:enteredValues)for(int failure=-1;failure<21;++failure){
		StartInput input{!!(flags&1),!!(flags&2),!!(flags&4),!!(flags&8),!!(flags&16),static_cast<char>((flags&32)?' ':0),static_cast<char>((flags&64)?'?':0),flags%3?0:3,flags%2?0:4,flags%2?32:5,flags%3?13:12,failure,2,8,Point(50,70),Point(flags%2?95.5:10.25,flags%3?190.5:10.75),PRectangle(0,0,100,200),PRectangle(0,0,300,flags%5?200:0),PRectangle(0,0,83.75,49.25)};
		OriginalStart::ScintillaBase original(input,list?list:"");PortStart::ScintillaBase port(input,list?list:"");
		std::string firstError,secondError;
		try{original.AutoCompleteStart(entered,list?original.listStorage.c_str():nullptr);}catch(const std::exception &error){firstError=error.what();}
		try{port.AutoCompleteStart(entered,list?port.listStorage.c_str():nullptr);}catch(const std::exception &error){secondError=error.what();}
		if(firstError!=secondError||original.events!=port.events){std::fprintf(stderr,"Completion start mismatch flags=%d list=%s entered=%td failure=%d events=%zu/%zu error=%s/%s\n",flags,list?list:"<null>",entered,failure,original.events.size(),port.events.size(),firstError.c_str(),secondError.c_str());return false;}
		++cases;
	}
	std::printf("PASS original completion popup %zu single-choice/style/geometry/reentrant/error traces\n",cases);return true;
}
