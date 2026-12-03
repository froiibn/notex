#include <array>
#include <cstdio>
#include <string>
#include <vector>
#include <tuple>
#include "../../lexilla/include/SciLexer.h"
#include "notex_lexer_front_controllers_ffi.h"
namespace NotexLexerFrontDefaultsReference{
static std::vector<std::tuple<std::string,int,bool,size_t,size_t>>events;static bool fail=false;
struct Fault{};struct LexicalClass{int value;};static constexpr LexicalClass lexicalClassesAsm[]={{1},{2},{3},{4},{5}},lexicalClassesAs[]={{11},{12},{13}};
struct DefaultLexer{std::string name;int language;const LexicalClass*classes;size_t count;DefaultLexer(const char*n,int id,const LexicalClass*table=nullptr,size_t size=0):name(n),language(id),classes(table),count(size){events.emplace_back(name,language,fail,reinterpret_cast<size_t>(table),size);if(fail)throw Fault{};}};
namespace Original{struct LexerHaskell:DefaultLexer{bool literate;ptrdiff_t firstImportLine;int firstImportIndent;
#include "notex_reference_lexer_front_haskell_ctor.inc"
};}
namespace Original{struct LexerAsm:DefaultLexer{char commentChar;
#include "notex_reference_lexer_front_asm_ctor.inc"
};}
namespace Port{struct LexerAsm:DefaultLexer{char commentChar;
#include "notex_lexer_front_asm_ctor.inc"
};}
namespace Port{struct LexerHaskell:DefaultLexer{bool literate;ptrdiff_t firstImportLine;int firstImportIndent;
#include "notex_lexer_front_haskell_ctor.inc"
};}
static bool Run(){int count=0;for(bool literate:{false,true})for(fail=false;;fail=true){events.clear();std::tuple<std::string,int,bool,ptrdiff_t,int>old;bool a=false;try{Original::LexerHaskell value(literate);old={value.name,value.language,value.literate,value.firstImportLine,value.firstImportIndent};}catch(Fault){a=true;}auto expected=events;events.clear();bool b=false;decltype(old)next;try{Port::LexerHaskell value(literate);next={value.name,value.language,value.literate,value.firstImportLine,value.firstImportIndent};}catch(Fault){b=true;}if(a!=b||expected!=events||(!a&&old!=next))return false;count++;if(fail)break;}
for(const char*name:{"asm","as","other"})for(int id:{-1,SCLEX_ASM,SCLEX_AS,SCLEX_CPP,0x7fffffff})for(char comment:{char(0),'!',char(0x80)})for(fail=false;;fail=true){events.clear();std::tuple<std::string,int,const LexicalClass*,size_t,char>old;bool a=false;try{Original::LexerAsm value(name,id,comment);old={value.name,value.language,value.classes,value.count,value.commentChar};}catch(Fault){a=true;}auto expected=events;events.clear();bool b=false;decltype(old)next;try{Port::LexerAsm value(name,id,comment);next={value.name,value.language,value.classes,value.count,value.commentChar};}catch(Fault){b=true;}if(a!=b||expected!=events||(!a&&old!=next))return false;count++;if(fail)break;}
std::printf("Lexer Haskell+Asm constructors: %d original metadata/field/default-construction-failure cases\n",count);return true;}
}
extern "C" bool notex_compare_lexer_front_defaults_reference(){return NotexLexerFrontDefaultsReference::Run();}
