#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <exception>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>
#include "Scintilla.h"
#include "ScintillaTypes.h"
#include "Position.h"
struct LexInput {bool present,detach;int text,value,failure;};
struct LexEvent {int op;ptrdiff_t first,second;std::string text;bool operator==(const LexEvent &other)const{return op==other.op&&first==other.first&&second==other.second&&text==other.text;}};
namespace OriginalLexState {
#include "lex_state_fixture.inc"
#include "notex_reference_lex_state.inc"
}
namespace PortLexState {
#include "lex_state_fixture.inc"
#include "notex_lex_state_adapter.inc"
}
extern "C" bool notex_compare_lex_state_reference(){
	for(int present=0;present<2;++present)for(int detach=0;detach<2;++detach)for(int text=0;text<6;++text)for(int value=-2;value<5;++value)for(int failure=-1;failure<3;++failure)for(int method=0;method<25;++method){
		LexInput input{present!=0,detach!=0,text,value,failure};OriginalLexState::LexState original(input);PortLexState::LexState port(input);
		auto run=[&](auto &state)->std::string{switch(method){
#include "lex_state_cases.inc"
		}return {};};
		bool firstThrown=false,secondThrown=false;std::string first,second;
		try{first=run(original);}catch(const std::runtime_error &){firstThrown=true;}
		try{second=run(port);}catch(const std::runtime_error &){secondThrown=true;}
		if(firstThrown!=secondThrown||first!=second||original.events!=port.events||!!original.instance!=!!port.instance){std::fprintf(stderr,"LexState mismatch present=%d detach=%d text=%d value=%d failure=%d method=%d\n",present,detach,text,value,failure,method);return false;}
	}
	std::puts("PASS original LexState instance guards, 25 API results/defaults, changed-style notifications, property integer parsing, reentrancy and exceptions");return true;
}
