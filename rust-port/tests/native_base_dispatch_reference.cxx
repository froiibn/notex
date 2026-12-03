#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <memory>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>
#include "Scintilla.h"
#include "ScintillaTypes.h"
#include "ScintillaMessages.h"
#include "Position.h"
#include "Geometry.h"
struct DispatchInput{bool container,active,mutate;int failure;};
struct DispatchEvent{int op;ptrdiff_t first,second;std::string text;bool operator==(const DispatchEvent &other)const{return op==other.op&&first==other.first&&second==other.second&&text==other.text;}};
namespace OriginalDispatch {
#include "base_dispatch_fixture.inc"
#include "notex_reference_base_dispatch.inc"
}
namespace PortDispatch {
#include "base_dispatch_fixture.inc"
#include "notex_base_dispatch_adapter.inc"
}
extern "C" bool notex_compare_base_dispatch_reference(){
	using Scintilla::Message;
	const Message messages[]{
#include "base_dispatch_messages.inc"
	,static_cast<Message>(4011),static_cast<Message>(9999)};
	const uintptr_t values[]{0,1,75,125,0xFFFFFFFFULL,0x8000000000000000ULL,0xFFFFFFFFFFFFFFFFULL};
	size_t cases=0;char buffer[512]="parameter";
	for(int flags=0;flags<8;++flags)for(Message message:messages)for(uintptr_t value:values)for(int failure=-1;failure<9;++failure){
		DispatchInput input{!!(flags&1),!!(flags&2),!!(flags&4),failure};OriginalDispatch::ScintillaBase original(input);PortDispatch::ScintillaBase port(input);
		uintptr_t w=value;ptrdiff_t l=reinterpret_cast<ptrdiff_t>(buffer);
		switch(message){case Message::SetProperty:case Message::GetProperty:case Message::GetPropertyExpanded:case Message::GetPropertyInt:case Message::PropertyType:case Message::DescribeProperty:w=reinterpret_cast<uintptr_t>("key");break;default:break;}
		if(message==Message::Colourise)l=(value&1)?-1:17;
		if(message==Message::GetPropertyInt)l=-14;
		ptrdiff_t first=0,second=0;std::string firstError,secondError;
		std::strcpy(buffer,"parameter");try{first=original.WndProc(message,w,l);}catch(const std::exception &error){firstError=error.what();}
		std::strcpy(buffer,"parameter");try{second=port.WndProc(message,w,l);}catch(const std::exception &error){secondError=error.what();}
		if(first!=second||firstError!=secondError||original.events!=port.events||original.State()!=port.State()){std::fprintf(stderr,"Base dispatch mismatch message=%d value=%llu flags=%d failure=%d result=%td/%td events=%zu/%zu\n",static_cast<int>(message),static_cast<unsigned long long>(value),flags,failure,first,second,original.events.size(),port.events.size());return false;}
		++cases;
	}
	std::printf("PASS original base dispatch %zu message/value/default/colourise/reentrant/failure traces\n",cases);return true;
}
