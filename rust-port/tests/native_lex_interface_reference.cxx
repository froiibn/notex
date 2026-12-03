#include <cstddef>
#include <cstdio>
#include <exception>
#include <functional>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
namespace Sci {using Position=ptrdiff_t;}
#define PLATFORM_ASSERT(value) ((void)0)
namespace {
enum class LineEndType {Default=0,Unicode=1};
struct Document {
	Sci::Position length=12;
	std::vector<Sci::Position> reads;
	Sci::Position Length() const noexcept{return length;}
	unsigned char StyleAt(Sci::Position position){reads.push_back(position);return static_cast<unsigned char>(position*17);}
};
struct Lexer {
	using Event=std::tuple<int,Sci::Position,Sci::Position,int,Document *>;
	std::vector<Event> events;
	std::function<void()> reenter;
	int fail=-1;
	void EventCall(int operation,Sci::Position start,Sci::Position length,int style,Document *document) {
		events.emplace_back(operation,start,length,style,document);
		if(reenter)reenter();
		if(operation==fail)throw std::runtime_error("native lexer failure");
	}
	void Lex(Sci::Position start,Sci::Position length,int style,Document *document){EventCall(0,start,length,style,document);}
	void Fold(Sci::Position start,Sci::Position length,int style,Document *document){EventCall(1,start,length,style,document);}
	int LineEndTypesSupported(){if(fail==2)throw std::runtime_error("native line-end failure");return 3;}
};
struct Base {Document *pdoc=nullptr;Lexer *instance=nullptr;bool performingStyle=false;};
namespace Original {
struct LexInterface:Base {void Colourise(Sci::Position,Sci::Position);LineEndType LineEndTypesSupported();bool UseContainerLexing()const noexcept;};
#include "notex_reference_lex_interface.inc"
}
namespace Port {
struct LexInterface:Base {void Colourise(Sci::Position,Sci::Position);LineEndType LineEndTypesSupported();bool UseContainerLexing()const noexcept;};
#include "notex_lex_interface_adapter.inc"
}
}
extern "C" bool notex_compare_lex_interface_reference()
{
	for(int flags=0;flags<8;++flags)for(Sci::Position start=0;start<=12;++start)for(Sci::Position end=-1;end<=12;++end)for(int failure=-1;failure<3;++failure)for(bool recursive:{false,true}) {
		Document document;
		Lexer first,second;first.fail=second.fail=failure;
		Original::LexInterface original;Port::LexInterface port;
		original.pdoc=port.pdoc=flags&1?&document:nullptr;original.instance=flags&2?&first:nullptr;port.instance=flags&2?&second:nullptr;
		original.performingStyle=port.performingStyle=flags&4;
		if(recursive){first.reenter=[&](){original.Colourise(0,-1);};second.reenter=[&](){port.Colourise(0,-1);};}
		std::string errorA,errorB;
		try{original.Colourise(start,end);}catch(const std::exception &error){errorA=error.what();}
		const auto reads=document.reads;document.reads.clear();
		try{port.Colourise(start,end);}catch(const std::exception &error){errorB=error.what();}
		if(errorA!=errorB || original.performingStyle!=port.performingStyle || first.events!=second.events || reads!=document.reads)return false;
		int endsA=0,endsB=0;std::string failureA,failureB;
		try{endsA=static_cast<int>(original.LineEndTypesSupported());}catch(const std::exception &error){failureA=error.what();}
		try{endsB=static_cast<int>(port.LineEndTypesSupported());}catch(const std::exception &error){failureB=error.what();}
		if(endsA!=endsB || failureA!=failureB)return false;
		if(original.UseContainerLexing()!=port.UseContainerLexing())return false;
	}
	std::puts("PASS original LexInterface ranges, recursion guard, Lex/Fold order and sticky native exceptions");return true;
}
