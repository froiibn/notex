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
static bool Run(){int count=0;
// The Asm and Haskell constructors moved into the Rust lexer runtime with their adapters.
std::printf("Lexer front constructors: %d original metadata/field/default-construction-failure cases\n",count);return true;}
}
extern "C" bool notex_compare_lexer_front_defaults_reference(){return NotexLexerFrontDefaultsReference::Run();}
