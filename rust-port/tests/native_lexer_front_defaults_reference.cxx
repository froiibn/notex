#include <array>
#include <cstdio>
#include <string>
#include <vector>
#include <tuple>
#include "lexilla/include/SciLexer.h"
#include "notex_lexer_front_controllers_ffi.h"
namespace NotexLexerFrontDefaultsReference{
static std::vector<std::tuple<std::string,int,bool,size_t,size_t>>events;static bool fail=false;
struct Fault{};struct LexicalClass{int value;};
struct DefaultLexer{std::string name;int language;const LexicalClass*classes;size_t count;DefaultLexer(const char*n,int id,const LexicalClass*table=nullptr,size_t size=0):name(n),language(id),classes(table),count(size){events.emplace_back(name,language,fail,reinterpret_cast<size_t>(table),size);if(fail)throw Fault{};}};
namespace Original{struct LexerHaskell:DefaultLexer{bool literate;ptrdiff_t firstImportLine;int firstImportIndent;
#include "notex_reference_lexer_front_haskell_ctor.inc"
};}
namespace Port{struct LexerHaskell:DefaultLexer{bool literate;ptrdiff_t firstImportLine;int firstImportIndent;
#include "notex_lexer_front_haskell_ctor.inc"
};}
static bool Run(){int count=0;for(bool literate:{false,true})for(fail=false;;fail=true){events.clear();std::tuple<std::string,int,bool,ptrdiff_t,int>old;bool a=false;try{Original::LexerHaskell value(literate);old={value.name,value.language,value.literate,value.firstImportLine,value.firstImportIndent};}catch(Fault){a=true;}auto expected=events;events.clear();bool b=false;decltype(old)next;try{Port::LexerHaskell value(literate);next={value.name,value.language,value.literate,value.firstImportLine,value.firstImportIndent};}catch(Fault){b=true;}if(a!=b||expected!=events||(!a&&old!=next))return false;count++;if(fail)break;}
// The Asm constructor moved into the Rust lexer runtime with its adapter.
std::printf("Lexer Haskell constructors: %d original metadata/field/default-construction-failure cases\n",count);return true;}
}
extern "C" bool notex_compare_lexer_front_defaults_reference(){return NotexLexerFrontDefaultsReference::Run();}
