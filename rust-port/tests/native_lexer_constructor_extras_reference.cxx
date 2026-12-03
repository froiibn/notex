#include <array>
#include <cstddef>
#include <cstdio>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
#include "../../lexilla/include/SciLexer.h"
extern "C" size_t notex_lexer_constructor_variant(bool,bool)noexcept;
namespace {
static_assert(SCLEX_XML==5 && SCLEX_HTML==4 && SCLEX_PHPSCRIPT==69);
struct LexicalClass{int x;};const LexicalClass lexicalClassesXML[13]{},lexicalClassesHTML[29]{};
struct Trace{inline static std::vector<int>events;inline static int fail=-1;static void hit(int op){events.push_back(op);if(static_cast<int>(events.size())==fail)throw std::runtime_error("fault");}};
struct DefaultLexer{std::string name;int id;const LexicalClass*classes;size_t count;DefaultLexer(const char*n,int i,const LexicalClass*c,size_t s):name(n),id(i),classes(c),count(s){Trace::hit(0);}~DefaultLexer(){Trace::events.push_back(2);}};
const char*tagsThatDoNotFold[]={"html","body","br"};
struct OptionSetHTML{bool php;explicit OptionSetHTML(bool p):php(p){Trace::hit(1);}~OptionSetHTML(){Trace::events.push_back(3);}};
#include "notex_lexer_constructor_profiles.inc"
}
extern "C" int notex_compare_lexer_constructor_extras_reference(){size_t cases=0;for(bool xml:{false,true})for(bool php:{false,true})for(int failure=-1;failure<4;++failure){
 std::tuple<std::string,int,const LexicalClass*,size_t,bool,bool,bool,std::vector<const char*>> a,b;bool threwA=false,threwB=false;
 auto run=[&](auto&owner){return std::make_tuple(owner.name,owner.id,owner.classes,owner.count,owner.isXml,owner.isPHPScript,owner.osHTML.php,owner.nonFoldingTags);};
 Trace::fail=failure;Trace::events.clear();try{OriginalHTML owner(xml,php);a=run(owner);}catch(...){threwA=true;}const auto events=Trace::events;
 Trace::events.clear();try{PortHTML owner(xml,php);b=run(owner);}catch(...){threwB=true;}
 if(a!=b||threwA!=threwB||events!=Trace::events)return 1;
 ++cases;
 }std::printf("HTML pristine full constructor initializer/fault/RAII traces passed: %zu\n",cases);return 0;}
#ifdef NOTEX_LEXER_CTOR_STANDALONE
int main(){return notex_compare_lexer_constructor_extras_reference();}
#endif


