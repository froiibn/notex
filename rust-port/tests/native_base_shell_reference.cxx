#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <memory>
#include <stdexcept>
#include <string>
#include <type_traits>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "ScintillaMessages.h"
#include "ScintillaStructures.h"
#include "Position.h"
#include "Geometry.h"
struct ShellInput {
	bool readonly=false,undo=false,redo=false,empty=false,paste=false,margin=false,mutate=false,lexer=false,container=false,grew=false;
	int mode=0,item=-1,ranges=3,failure=-1;
};
struct ShellEvent {int op;ptrdiff_t first,second;std::string text;bool operator==(const ShellEvent &other)const{return op==other.op&&first==other.first&&second==other.second&&text==other.text;}};
namespace OriginalBaseShell {
#include "base_shell_fixture.inc"
#include "notex_reference_base_shell.inc"
}
namespace PortBaseShell {
#include "base_shell_fixture.inc"
#include "notex_base_shell_adapter.inc"
}
extern "C" bool notex_compare_base_shell_reference(){
	for(int flags=0;flags<512;++flags)for(int operation=0;operation<13;++operation)for(int failure=-1;failure<14;++failure){
		ShellInput input;input.readonly=flags&1;input.undo=flags&2;input.redo=flags&4;input.empty=flags&8;input.paste=flags&16;input.margin=flags&32;input.mutate=flags&64;input.lexer=flags&128;input.container=flags&256;input.mode=flags%4;input.item=(flags%3)-1;input.ranges=flags%5;input.failure=failure;
		OriginalBaseShell::ScintillaBase original(input);PortBaseShell::ScintillaBase port(input);
		auto run=[&](auto &model){
			switch(operation){
			case 0:model.Command(flags%20);break;
			case 1:{using Event=std::conditional_t<std::is_same_v<std::decay_t<decltype(model)>,OriginalBaseShell::ScintillaBase>,OriginalBaseShell::ListBoxEvent,PortBaseShell::ListBoxEvent>;Event event{static_cast<typename Event::EventType>(flags%3)};model.ListNotify(&event);break;}
			case 2:model.state.failure=-1;model.MoveImeCarets(flags-100);break;
			case 3:model.DrawImeIndicator(flags%50,flags%9);break;
			case 4:return static_cast<int>(model.ShouldDisplayPopup(Scintilla::Internal::Point(2,4)));
			case 5:model.ContextMenu(Scintilla::Internal::Point(2,4));break;
			case 6:model.CancelModes();break;
			case 7:model.ButtonDownWithModifiers(Scintilla::Internal::Point(2,4),700,Scintilla::KeyMod::Ctrl);break;
			case 8:model.RightButtonDownWithModifiers(Scintilla::Internal::Point(2,4),700,Scintilla::KeyMod::Alt);break;
			case 9:model.Finalise();break;
			case 10:model.AutoCompleteSelection();break;
			case 11:model.NotifyStyleToNeeded(62);break;
			case 12:return static_cast<int>(model.DocumentLexState()!=nullptr);
			}return 0;
		};
		int before=0,after=0;bool firstThrown=false,secondThrown=false;
		try{before=run(original);}catch(const std::runtime_error&){firstThrown=true;}
		try{after=run(port);}catch(const std::runtime_error&){secondThrown=true;}
		if(before!=after||firstThrown!=secondThrown||original.events!=port.events||original.sel.ranges.size()!=port.sel.ranges.size()||!!original.document.lexer!=!!port.document.lexer){std::fprintf(stderr,"Base shell mismatch flags=%d kind=%d failure=%d\n",flags,operation,failure);return false;}
		for(size_t index=0;index<original.sel.ranges.size();++index)if(original.sel.ranges[index].value!=port.sel.ranges[index].value)return false;
	}
	std::puts("PASS original base shell 99840 command/menu/IME/selection/lexing traces, live selection mutation and exception ordering");return true;
}
