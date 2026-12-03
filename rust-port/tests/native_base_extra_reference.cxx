#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>
#include "ScintillaTypes.h"
#include "ScintillaMessages.h"
#include "ScintillaStructures.h"
#include "Position.h"
struct ExtraInput {
	bool active=false,each=false,drop=false,protectedRange=false,growRanges=false;
	bool deactivateOnShow=false,deactivateOnNotify=false,changeTypeOnNotify=false,changeTypeOnCancel=false,changeStartOnNotify=false;
	int item=0,listType=0,nextType=0,ranges=0,failure=-1;
	ptrdiff_t start=0,entered=0,caret=0,inserted=0,wordExtra=0;
};
struct ExtraEvent {
	int operation;ptrdiff_t a,b,c;
	bool operator==(const ExtraEvent &other)const{return operation==other.operation&&a==other.a&&b==other.b&&c==other.c;}
};
namespace OriginalExtra {
#include "base_extra_fixture.inc"
#include "notex_reference_base_extra.inc"
}
namespace PortExtra {
#include "base_extra_fixture.inc"
#include "notex_base_extra_adapter.inc"
}
extern "C" bool notex_compare_base_extra_reference(){
	for(unsigned int flags=0;flags<2048;++flags)for(int operation=0;operation<4;++operation)for(int fault=-1;fault<12;++fault){
		ExtraInput input;
		input.active=flags&1;input.each=flags&2;input.drop=flags&4;input.protectedRange=flags&8;input.growRanges=flags&16;
		input.deactivateOnShow=flags&32;input.deactivateOnNotify=flags&64;input.changeTypeOnNotify=flags&128;input.changeTypeOnCancel=flags&256;input.changeStartOnNotify=flags&512;
		input.item=static_cast<int>(flags%4)-1;input.listType=static_cast<int>(flags%3)-1;input.nextType=static_cast<int>(flags%5)-2;input.ranges=flags%4;
		input.start=static_cast<int>(flags%17)-3;input.entered=flags%7;input.caret=static_cast<int>(flags%21)-2;input.inserted=static_cast<int>(flags%7)-1;input.wordExtra=flags%6;input.failure=fault;
		OriginalExtra::ScintillaBase original(input);PortExtra::ScintillaBase port(input);
		std::array<char,64> firstBuffer{},secondBuffer{};firstBuffer.fill(static_cast<char>(0xCC));secondBuffer=firstBuffer;
		const auto run=[&](auto &model,auto &buffer){switch(operation){
			case 0:model.AutoCompleteInsert(input.start,input.entered,"typed");return 0;
			case 1:model.AutoCompleteCompleted('x',Scintilla::CompletionMethods::Command);return 0;
			case 2:return model.AutoCompleteGetCurrentText(flags&1024?buffer.data():nullptr);
			default:return model.AutoCompleteGetCurrent();
		}};
		bool thrownA=false,thrownB=false;int first=0,second=0;
		try{first=run(original,firstBuffer);}catch(const std::runtime_error&){thrownA=true;}
		try{second=run(port,secondBuffer);}catch(const std::runtime_error&){thrownB=true;}
		bool rangesEqual=original.sel.ranges.size()==port.sel.ranges.size();
		for(size_t index=0;rangesEqual&&index<original.sel.ranges.size();++index){const auto&a=original.sel.ranges[index];const auto&b=port.sel.ranges[index];rangesEqual=a.byte==b.byte&&a.space==b.space&&a.protectedRange==b.protectedRange;}
		if(thrownA!=thrownB||first!=second||original.used!=port.used||original.state.active!=port.state.active||original.state.caret!=port.state.caret||original.listType!=port.listType||original.ac.posStart!=port.ac.posStart||original.ac.startLen!=port.ac.startLen||firstBuffer!=secondBuffer||!rangesEqual||!std::equal(original.events.begin(),original.events.begin()+original.used,port.events.begin())){
			std::fprintf(stderr,"Completion extra mismatch flags=%u operation=%d fault=%d\n",flags,operation,fault);return false;
		}
	}
	std::puts("PASS original multi-caret completion insertion/acceptance, current text, live callbacks and native failures");return true;
}
