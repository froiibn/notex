#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <iterator>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <vector>
#include "notex_native_lexer_policy_ffi.h"
#define SCI_METHOD
namespace NotexCppAdapterPolicyReference{
using Sci_Position=ptrdiff_t;
enum class BackQuotedString{None,RawString,TemplateLiteral};
struct Options{bool identifiersAllowDollars=false,identifiersAllowHashes=false,stylingWithinPreprocessor=false,enablePreprocessor=false,verbatimStringsAllowEscapes=false,triplequotedStrings=false,hashquotedStrings=false,escapeSequence=false,continuationOnlyStrings=false,trackPreprocessor=false,updatePreprocessor=false;BackQuotedString backQuotedStrings=BackQuotedString::None;bool foldSyntaxBased=false,foldComment=false,foldCommentMultiline=false,foldCommentExplicit=false,foldExplicitAnywhere=false,foldCompact=false,foldAtElse=false,foldPreprocessor=false,foldPreprocessorAtElse=false;std::string foldExplicitStart,foldExplicitEnd;};
struct CppFoldOptions{unsigned flags;const char*explicitStart;const char*explicitEnd;};
struct Model;
struct WordList{Model*owner=nullptr;int slot=0;std::vector<std::string>definitions;bool Set(const char*);int Length()const{return static_cast<int>(definitions.size());}const char*WordAt(int i)const{return definitions.at(static_cast<size_t>(i)).c_str();}};
struct OptionSet{Model*owner;bool PropertySet(Options*,const char*,const char*);};
struct Model{int seed=0,fail=-1;bool caseSensitive=false,hasIdentifierOptions=false;Options options;WordList wordLists[6];OptionSet osCPP{this};void*lexer=this;std::vector<std::tuple<int,int,std::string>>events;std::vector<std::string>macros;bool expanded=false;
Model(){for(int i=0;i<6;++i)wordLists[i]={this,i,{}};}
void Hit(int op,int a=0,std::string text={}){events.emplace_back(op,a,std::move(text));if(static_cast<int>(events.size())==fail)throw std::runtime_error("C++ adapter callback failure");}
unsigned OriginalFlags(){
#include "notex_reference_cpp_adapter_lex_flags.inc"
return flags;}
unsigned OwnedFlags(){
#include "notex_cpp_adapter_lex_flags_body.inc"
return flags;}
CppFoldOptions OriginalFold(){
#include "notex_reference_cpp_adapter_fold_flags.inc"
return foldOptions;}
CppFoldOptions OwnedFold(){
#include "notex_cpp_adapter_fold_flags_body.inc"
return foldOptions;}
};
bool WordList::Set(const char*text){owner->Hit(0,slot,text);if(owner->seed%5==0)return false;definitions={"FIRST=1","SECOND(x)=2",owner->seed%7==0?"":"THIRD=3"};return true;}
bool OptionSet::PropertySet(Options*options,const char*key,const char*value){owner->Hit(5,0,std::string(key)+":"+value);options->identifiersAllowDollars=owner->seed%2;return owner->seed%5!=0;}
void notex_cpp_clear_macros(void*state){auto&e=*static_cast<Model*>(state);e.Hit(1);e.macros.clear();if(e.seed%7==0)e.wordLists[4].definitions.push_back("REENTRANT=4");}
void notex_cpp_add_macro(void*state,const char*text,size_t size){auto&e=*static_cast<Model*>(state);e.Hit(4,0,std::string(text,size));e.macros.emplace_back(text,size);if(e.seed%11==0&&!e.expanded){e.expanded=true;e.wordLists[4].definitions.push_back("LATE=5");}}
struct Original:Model{Sci_Position WordListSet(int,const char*);Sci_Position PropertySet(const char*,const char*);};
struct Owned:Model{Sci_Position WordListSet(int,const char*);Sci_Position PropertySet(const char*,const char*);};
#define LexerCPP Original
#include "notex_reference_cpp_adapter_words.inc"
#include "notex_reference_cpp_adapter_property.inc"
#undef LexerCPP
#define LexerCPP Owned
Sci_Position LexerCPP::WordListSet(int n,const char*words){
#include "notex_cpp_adapter_words_body.inc"
}
Sci_Position LexerCPP::PropertySet(const char*key,const char*val){
#include "notex_cpp_adapter_property_body.inc"
}
#undef LexerCPP
bool Equal(const Model&a,const Model&b){if(a.events!=b.events||a.macros!=b.macros||a.hasIdentifierOptions!=b.hasIdentifierOptions||a.options.identifiersAllowDollars!=b.options.identifiersAllowDollars)return false;for(int i=0;i<6;++i)if(a.wordLists[i].definitions!=b.wordLists[i].definitions)return false;return true;}
bool Compare(){size_t cases=0;const std::vector<std::string>keys={"lexer.cpp.allow.dollars","lexer.cpp.allow.hashes","lexer.cpp.allow.hashes.extra","lexer.cpp.allow.dollar","","fold","lexer.cpp.allow."};for(int seed=0;seed<120;++seed)for(int kind=0;kind<2;++kind)for(int index=-3;index<9;++index)for(int fail=-1;fail<12;++fail){Original a;Owned b;a.seed=b.seed=seed;a.fail=b.fail=fail;a.hasIdentifierOptions=b.hasIdentifierOptions=seed%13==0;const auto&key=keys[seed%keys.size()];bool fa=false,fb=false;Sci_Position ra=-9,rb=-9;try{ra=kind?a.PropertySet(key.c_str(),"1"):a.WordListSet(index,"FIRST=1 SECOND(x)=2 THIRD=3");}catch(...){fa=true;}try{rb=kind?b.PropertySet(key.c_str(),"1"):b.WordListSet(index,"FIRST=1 SECOND(x)=2 THIRD=3");}catch(...){fb=true;}if(fa!=fb||ra!=rb||!Equal(a,b)){std::fprintf(stderr,"C++ adapter policy mismatch seed=%d kind=%d index=%d fail=%d result=%lld/%lld\n",seed,kind,index,fail,static_cast<long long>(ra),static_cast<long long>(rb));return false;}++cases;}
for(unsigned sample=0;sample<32768;++sample){Model e;e.caseSensitive=sample&1;e.hasIdentifierOptions=sample&2;auto&o=e.options;o.identifiersAllowDollars=sample&4;o.identifiersAllowHashes=sample&8;o.stylingWithinPreprocessor=sample&16;o.enablePreprocessor=sample&32;o.verbatimStringsAllowEscapes=sample&64;o.triplequotedStrings=sample&128;o.hashquotedStrings=sample&256;o.backQuotedStrings=static_cast<BackQuotedString>(sample%5);o.escapeSequence=sample&512;o.continuationOnlyStrings=sample&1024;if(sample&2048)e.wordLists[5].definitions.push_back("suffix");o.trackPreprocessor=sample&4096;o.updatePreprocessor=sample&8192;if(e.OriginalFlags()!=e.OwnedFlags())return false;++cases;}
for(unsigned sample=0;sample<2048;++sample){Model e;auto&o=e.options;o.foldSyntaxBased=sample&1;o.foldComment=sample&2;o.foldCommentMultiline=sample&4;o.foldCommentExplicit=sample&8;o.foldExplicitAnywhere=sample&16;o.foldCompact=sample&32;o.foldAtElse=sample&64;o.foldPreprocessor=sample&128;o.foldPreprocessorAtElse=sample&256;if(sample&512)o.foldExplicitStart="// BEGIN";if(sample&1024)o.foldExplicitEnd="// END";const auto a=e.OriginalFold(),b=e.OwnedFold();if(a.flags!=b.flags||a.explicitStart!=b.explicitStart||a.explicitEnd!=b.explicitEnd)return false;++cases;}
std::printf("PASS C++ lexer adapter: %zu original macro-update/property-key/flags/custom-fold/reentry/partial-throw cases\n",cases);return true;}
}
extern "C" bool notex_compare_cpp_adapter_policy_reference(){return NotexCppAdapterPolicyReference::Compare();}
