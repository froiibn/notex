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
#include "ScintillaTypes.h"
#include "ScintillaMessages.h"
#include "ScintillaStructures.h"
struct BaseInput {
	bool active=false, fill=false, stop=false, tip=false, cancelAtStart=false, selectFirst=false;
	bool deactivateOnInsert=false,activateOnInsert=false,completeDeactivates=false,activateOnNotify=false,toggleTipOnNotify=false;
	ptrdiff_t caret=0,start=0,entered=0,tipStart=0;
	int rows=0,failure=-1;
};
struct BaseEvent {
	int operation;ptrdiff_t first,second;
	bool operator==(const BaseEvent &other) const { return operation==other.operation && first==other.first && second==other.second; }
};
namespace OriginalBase {
#include "base_policy_fixture.inc"
#include "notex_reference_base_policy.inc"
}
namespace PortBase {
#include "base_policy_fixture.inc"
#include "notex_base_policy_adapter.inc"
}
extern "C" bool notex_compare_base_policy_reference() {
	constexpr int messages[]={2300,2302,2322,2320,2331,2314,2326,2344,2327,2329,2304,2305,2306,2307,2324,2180,9999};
	for(unsigned int flags=0;flags<1024;++flags) for(int operation=0;operation<6;++operation) for(int fault=-1;fault<8;++fault) {
		BaseInput input;
		input.active=flags&1;input.fill=flags&2;input.stop=flags&4;input.tip=flags&8;input.cancelAtStart=flags&16;input.selectFirst=flags&32;
		input.deactivateOnInsert=flags&64;input.activateOnInsert=flags&128;input.completeDeactivates=flags&256;input.activateOnNotify=flags&512;input.toggleTipOnNotify=flags&128;
		input.caret=static_cast<int>(flags%21)-3;input.start=static_cast<int>(flags%17)-2;input.entered=flags%9;input.tipStart=flags%13;input.rows=static_cast<int>(flags%31)-1;input.failure=fault;
		OriginalBase::ScintillaBase original(input);PortBase::ScintillaBase port(input);
		const int message=messages[(flags+fault+1)%std::size(messages)];
		const auto run=[&](auto &model) {
			switch(operation) {
			case 0:return model.KeyCommand(static_cast<Scintilla::Message>(message));
			case 1:model.InsertCharacter("x",Scintilla::CharacterSource::DirectInput);break;
			case 2:model.AutoCompleteCancel();break;
			case 3:model.AutoCompleteCharacterAdded(static_cast<char>(0xFF));break;
			case 4:model.AutoCompleteCharacterDeleted();break;
			case 5:model.AutoCompleteMoveToCurrentWord();break;
			}
			return 0;
		};
		bool thrownA=false,thrownB=false;int first=0,second=0;
		try{first=run(original);}catch(const std::runtime_error&){thrownA=true;}
		try{second=run(port);}catch(const std::runtime_error&){thrownB=true;}
		if(thrownA!=thrownB||first!=second||original.used!=port.used||original.state.active!=port.state.active||original.state.tip!=port.state.tip||original.state.caret!=port.state.caret||!std::equal(original.trace.begin(),original.trace.begin()+original.used,port.trace.begin())) {
			std::fprintf(stderr,"Base policy mismatch flags=%u operation=%d fault=%d message=%d\n",flags,operation,fault,message);return false;
		}
	}
	std::puts("PASS original completion/input control: 55296 flag/callback/failure scenarios and live state rechecks");
	return true;
}
