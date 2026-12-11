using Sci_Position=ptrdiff_t;using Sci_PositionU=size_t;
struct Accessor{
 std::array<ptrdiff_t,2>lengths{};mutable int queries=0,reads=0;int failQuery=-1;bool failRead=false;std::array<char,256>text{};ptrdiff_t indentLength=0;
 ptrdiff_t Length()const{int index=queries++;events.push_back({1,index});if(index==failQuery)throw Fault{1};return lengths[index%2];}
 char operator[](ptrdiff_t position){events.push_back({2,position});reads++;if(failRead)throw Fault{2};return text[position];}
 template<class F>int IndentAmount(ptrdiff_t line,int*flags,F predicate){events.push_back({3,line});const bool comment=predicate(*this,line,indentLength);*flags=17;return comment?101:303;}
};
#ifdef NOTEX_GETTER_PORT
#include "notex_lexer_getter_po_range.inc"
#include "notex_lexer_getter_python_range.inc"
#include "notex_lexer_getter_python_comment.inc"
#else
#include "notex_reference_lexer_getter_po_range.inc"
#include "notex_reference_lexer_getter_python_range.inc"
#include "notex_reference_lexer_getter_python_comment.inc"
#endif
