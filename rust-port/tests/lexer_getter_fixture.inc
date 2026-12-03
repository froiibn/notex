using Sci_Position=ptrdiff_t;using Sci_PositionU=size_t;
struct Accessor{
 std::array<ptrdiff_t,2>lengths{};mutable int queries=0,reads=0;int failQuery=-1;bool failRead=false;std::array<char,256>text{};ptrdiff_t indentLength=0;
 ptrdiff_t Length()const{int index=queries++;events.push_back({1,index});if(index==failQuery)throw Fault{1};return lengths[index%2];}
 char operator[](ptrdiff_t position){events.push_back({2,position});reads++;if(failRead)throw Fault{2};return text[position];}
 template<class F>int IndentAmount(ptrdiff_t line,int*flags,F predicate){events.push_back({3,line});const bool comment=predicate(*this,line,indentLength);*flags=17;return comment?101:303;}
};
struct SubStyles{int BaseStyle(int style){events.push_back({4,style});return (style^0x6b)&0x7f;}};
struct Verilog{
 static constexpr int activeFlag=64;SubStyles subStyles;
#ifdef NOTEX_GETTER_PORT
#include "notex_lexer_getter_verilog_mask.inc"
#include "notex_lexer_getter_verilog_substyle.inc"
#else
#include "notex_reference_lexer_getter_verilog_mask.inc"
#include "notex_reference_lexer_getter_verilog_substyle.inc"
#endif
};
struct Edifact{
 bool fold=false,highlightAllUN=false;std::string propertyValue;static constexpr std::string_view highlight="lexer.edifact.highlight.un.all";
#ifdef NOTEX_GETTER_PORT
#include "notex_lexer_getter_edifact_describe.inc"
#include "notex_lexer_getter_edifact_get.inc"
#else
#include "notex_reference_lexer_getter_edifact_describe.inc"
#include "notex_reference_lexer_getter_edifact_get.inc"
#endif
};
struct X12{
#ifdef NOTEX_GETTER_PORT
#include "notex_lexer_getter_x12_describe.inc"
#else
#include "notex_reference_lexer_getter_x12_describe.inc"
#endif
};
struct LexicalClass{int value;const char*name;const char*tags;const char*description;};
static LexicalClass lexicalClasses[]={{0,"zero","z","0"},{-1,"negative","n","-1"},{8,"eight","e","8"},{8,"duplicate","d","8"},{19,"nineteen","x","19"},{-7,"negative2","n2","-7"},{1,"one","o","1"},{24,"max","m","24"}};
struct VisualProlog{
#ifdef NOTEX_GETTER_PORT
#include "notex_lexer_getter_visualprolog_named.inc"
#else
#include "notex_reference_lexer_getter_visualprolog_named.inc"
#endif
};
#ifdef NOTEX_GETTER_PORT
#include "notex_lexer_getter_visualprolog_class.inc"
#include "notex_lexer_getter_pb_range.inc"
#include "notex_lexer_getter_po_range.inc"
#include "notex_lexer_getter_python_range.inc"
#include "notex_lexer_getter_python_comment.inc"
#include "notex_lexer_getter_vb_comment.inc"
#else
#include "notex_reference_lexer_getter_visualprolog_class.inc"
#include "notex_reference_lexer_getter_pb_range.inc"
#include "notex_reference_lexer_getter_po_range.inc"
#include "notex_reference_lexer_getter_python_range.inc"
#include "notex_reference_lexer_getter_python_comment.inc"
#include "notex_reference_lexer_getter_vb_comment.inc"
#endif
