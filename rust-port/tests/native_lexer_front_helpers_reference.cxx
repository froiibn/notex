#include <algorithm>
#include <cstddef>
#include "notex_lexer_tail_controllers_ffi.h"
#include <cstdio>
#include <cstring>
#include <exception>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
#include "../../scintilla/include/Scintilla.h"
#include "../../scintilla/include/Sci_Position.h"
#include "../../lexilla/include/SciLexer.h"
#include "notex_lexer_front_helpers_ffi.h"
namespace NotexLexerFrontHelpersReference{
using Event=std::tuple<int,ptrdiff_t,ptrdiff_t>;
static unsigned seed=0;static int fail=-1;static std::vector<Event>events;
struct Fault{};static void Log(int op,ptrdiff_t a=0,ptrdiff_t b=0){events.emplace_back(op,a,b);if(int(events.size())==fail)throw Fault{};}
struct Accessor{
 ptrdiff_t Length(){Log(0);return seed%31;}
 char operator[](ptrdiff_t p){Log(1,p);const char bytes[]={'-','#','\0',char(0x80),'x'};return bytes[(static_cast<size_t>(p)+seed)%5];}
 ptrdiff_t LineStart(ptrdiff_t line){Log(2,line);return line*3+(seed%3);}
 template<class Comment>int IndentAmount(ptrdiff_t line,int*flags,Comment comment){Log(3,line,*flags);*flags=17;const auto length=ptrdiff_t(seed%7)-2;const auto position=line*3;const bool result=comment(*this,position,length);Log(4,result,*flags);return 100+result;}
 int GetPropertyInt(const char*name,int fallback){Log(5,std::strcmp(name,"lexer.metapost.comment.process"),fallback);return int(seed%7)-3;}
};

struct WordList{int slot=0;bool InList(const char*token)const noexcept{events.emplace_back(6,slot,token?std::strlen(token):-1);return ((seed>>(slot%13))&1)!=0;}};
struct StyleContext{StyleContext(size_t start,size_t length,int style,Accessor&){Log(7,start,length);Log(8,style);}void Complete(){Log(9);}};
struct MetapostCursor{};static MetapostCursor Snapshot(StyleContext&){Log(10);return{};}
static bool Valid(size_t start,ptrdiff_t length,Accessor&accessor){auto size=static_cast<size_t>(accessor.Length());return start<=size&&length>=0&&static_cast<size_t>(length)<=size-start;}
static void notex_metapost_lex(StyleContext*,Accessor*,MetapostCursor*,WordList*const*,ptrdiff_t end,bool comment,int interfaceValue){Log(11,end,comment);Log(12,interfaceValue);}
#define notex_eiffel_indent OriginalIndent
#include "notex_reference_lexer_front_helper_eiffel_indent.inc"
#undef notex_eiffel_indent
#define notex_yaml_comment OriginalYaml
#include "notex_reference_lexer_front_helper_yaml_comment.inc"
#undef notex_yaml_comment
#define notex_metapost_word OriginalWord
#include "notex_reference_lexer_front_helper_metapost_word.inc"
#undef notex_metapost_word
int OwnedIndent(Accessor*accessor,ptrdiff_t line){
#include "notex_lexer_front_helper_eiffel_indent_body.inc"
}
int OwnedYaml(Accessor*styler,ptrdiff_t line){
#include "notex_lexer_front_helper_yaml_comment_body.inc"
}
bool OwnedWord(WordList*const*words,int index,const unsigned char*token){
#include "notex_lexer_front_helper_metapost_word_body.inc"
}
#define HelperEntry OriginalEntry
#include "notex_reference_lexer_front_helper_metapost_entry.inc"
#undef HelperEntry
#define HelperEntry OwnedEntry
#include "notex_lexer_front_helper_metapost_entry.inc"
#undef HelperEntry
struct Result{std::vector<Event>trace;int value;bool failed;bool operator==(const Result&o)const{return trace==o.trace&&value==o.value&&failed==o.failed;}};
template<class F>Result Capture(F fn){events.clear();int value=0;bool failed=false;try{value=fn();}catch(Fault){failed=true;}return{events,value,failed};}
static bool Run(){int cases=0;for(seed=0;seed<4096;seed++)for(fail=-1;fail<11;fail++){
 Accessor a,b;WordList lists[KEYWORDSET_MAX+1];WordList*words[KEYWORDSET_MAX+1];for(int i=0;i<=KEYWORDSET_MAX;i++){lists[i].slot=i;words[i]=&lists[i];}const auto line=ptrdiff_t(seed%17)-2;const auto index=int(seed%53)-10;const char*token=seed%2?"token":"";
 for(int kind=0;kind<4;kind++){
 auto original=Capture([&]()->int{switch(kind){case 0:return OriginalIndent(&a,line);case 1:return OriginalYaml(&a,line);case 2:return OriginalWord(words,index,reinterpret_cast<const unsigned char*>(token));default:OriginalEntry(seed%37,ptrdiff_t(seed%41)-1,0,words,a);return 0;}});
 auto owned=Capture([&]()->int{switch(kind){case 0:return OwnedIndent(&b,line);case 1:return OwnedYaml(&b,line);case 2:return OwnedWord(words,index,reinterpret_cast<const unsigned char*>(token));default:OwnedEntry(seed%37,ptrdiff_t(seed%41)-1,0,words,b);return 0;}});
 if(!(original==owned)){std::fprintf(stderr,"lexer final helper mismatch seed%u fail%d kind%d\n",seed,fail,kind);return false;}cases++;
 }}std::printf("Lexer final A-M helpers: %d original comment/keyword/property/order/SDKfault cases\n",cases);return true;}
}
extern "C" bool notex_compare_lexer_front_helpers_reference(){try{return NotexLexerFrontHelpersReference::Run();}catch(...){return false;}}
