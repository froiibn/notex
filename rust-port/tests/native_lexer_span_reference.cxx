#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
#include "Scintilla.h"
#include "SciLexer.h"
#include "notex_lexer_span_ffi.h"
using Sci_Position=ptrdiff_t;using Sci_PositionU=size_t;
namespace NotexLexerSpanReference{
enum class EncodingType{eightBit,unicode,dbcs};
struct StyleContext{size_t currentPos=0;int state=0;void ChangeState(int next)noexcept{state=next;}};
struct Model{int seed=0,fail=-1;ptrdiff_t length=0;size_t segment=0;EncodingType encoding=EncodingType::eightBit;StyleContext*observe=nullptr;unsigned char*output=nullptr;std::vector<std::tuple<int,ptrdiff_t,ptrdiff_t,std::string>>events;
void Hit(int op,ptrdiff_t a=0,ptrdiff_t b=0){events.emplace_back(op,a,b,output?std::string(reinterpret_cast<char*>(output),48):std::string{});if(static_cast<int>(events.size())==fail)throw std::runtime_error("span SDK failure");}
ptrdiff_t Length()const noexcept{return length;}size_t GetStartSegment()const noexcept{return segment;}EncodingType Encoding()const noexcept{return encoding;}Model*MultiByteAccess(){return this;}
void GetCharRange(char*bytes,ptrdiff_t start,ptrdiff_t count){Hit(1,start,count);const auto half=count/2;for(ptrdiff_t i=0;i<half;++i)bytes[i]=static_cast<char>(start+i+seed);if(seed%19==0)Hit(11,start,count);for(ptrdiff_t i=half;i<count;++i)bytes[i]=static_cast<char>(start+i+seed);}
int StyleIndexAt(ptrdiff_t p){Hit(2,p);if(seed%7==0&&output)output[3]^=0x80;return static_cast<unsigned char>(p*17+seed);}
void ColourTo(size_t end,int style){Hit(3,static_cast<ptrdiff_t>(end),style);segment=end+1;if(observe&&seed%3==0)observe->state=99;}
void Flush(){Hit(4);}
char StyleAt(ptrdiff_t p){Hit(5,p);return p%3==0?static_cast<char>(SCE_CAML_WHITE):static_cast<char>(seed+p);}
int GetCharacterAndWidth(ptrdiff_t p,ptrdiff_t*width){if(width)*width=1+(p&1);Hit(6,p,width!=nullptr);return 0x10000+static_cast<int>(p);}
char SafeGetCharAt(ptrdiff_t p,char def){Hit(7,p,def);return p>=0&&p<length?static_cast<char>(p+seed):def;}
void StartAt(size_t p){Hit(8,p);}void StartSegment(size_t p){Hit(9,p);segment=p;}
};
struct WordList{Model*owner=nullptr;int slot=0;bool InList(const char*text)const noexcept{owner->events.emplace_back(30,slot,0,text);return (owner->seed&(1u<<slot))!=0;}};
constexpr int NUM_RUST_KEYWORD_LISTS=7;
}
namespace Lexilla{using LexAccessor=NotexLexerSpanReference::Model;}
namespace NotexLexerSpanReference{
using LexAccessor=Model;using Accessor=Model;
#define notex_batch_colour_to original_batch_colour
#include "notex_reference_lexer_span_batch_colour.inc"
#undef notex_batch_colour_to
void owned_batch_colour(LexAccessor *styler, Sci_PositionU end, int style) {
#include "notex_lexer_span_batch_colour_body.inc"
}
#define notex_batch_read original_batch_read
#include "notex_reference_lexer_span_batch_read.inc"
#undef notex_batch_read
void owned_batch_read(LexAccessor *styler, Sci_PositionU start, Sci_PositionU count, unsigned char *text) {
#include "notex_lexer_span_batch_read_body.inc"
}
#define notex_batch_start original_batch_start
#include "notex_reference_lexer_span_batch_start.inc"
#undef notex_batch_start
void owned_batch_start(LexAccessor *styler, Sci_PositionU position) {
#include "notex_lexer_span_batch_start_body.inc"
}
#define notex_bullant_paint original_bullant_colour
#include "notex_reference_lexer_span_bullant_colour.inc"
#undef notex_bullant_paint
void owned_bullant_colour(Accessor *accessor, Sci_Position end, int style) {
#include "notex_lexer_span_bullant_colour_body.inc"
}
#define notex_cmake_colour_to original_cmake_colour
#include "notex_reference_lexer_span_cmake_colour.inc"
#undef notex_cmake_colour_to
void owned_cmake_colour(Accessor *styler, Sci_PositionU end, int style) {
#include "notex_lexer_span_cmake_colour_body.inc"
}
#define notex_cpp_character original_cpp_character
#include "notex_reference_lexer_span_cpp_character.inc"
#undef notex_cpp_character
int owned_cpp_character(LexAccessor *accessor, Sci_Position position, Sci_Position *width) {
#include "notex_lexer_span_cpp_character_body.inc"
}
#define notex_crontab_style original_crontab_colour
#include "notex_reference_lexer_span_crontab_colour.inc"
#undef notex_crontab_style
void owned_crontab_colour(Accessor *accessor, Sci_Position end, int style) {
#include "notex_lexer_span_crontab_colour_body.inc"
}
#define notex_diff_colour_to original_diff_colour
#include "notex_reference_lexer_span_diff_colour.inc"
#undef notex_diff_colour_to
void owned_diff_colour(Accessor *styler, Sci_PositionU end, int style) {
#include "notex_lexer_span_diff_colour_body.inc"
}
#define notex_diff_read original_diff_read
#include "notex_reference_lexer_span_diff_read.inc"
#undef notex_diff_read
void owned_diff_read(Accessor *styler, Sci_PositionU start, Sci_PositionU count, unsigned char *text) {
#include "notex_lexer_span_diff_read_body.inc"
}
#define notex_gui4cli_paint original_gui4cli_colour
#include "notex_reference_lexer_span_gui4cli_colour.inc"
#undef notex_gui4cli_paint
void owned_gui4cli_colour(StyleContext *context, Accessor *accessor, Sci_Position offset, int style) {
#include "notex_lexer_span_gui4cli_colour_body.inc"
}
#define notex_html_range original_html_range
#include "notex_reference_lexer_span_html_range.inc"
#undef notex_html_range
size_t owned_html_range(Accessor *styler, Sci_Position start, Sci_Position end, char *output, size_t capacity) {
#include "notex_lexer_span_html_range_body.inc"
}
#define notex_inno_colour original_inno_colour
#include "notex_reference_lexer_span_inno_colour.inc"
#undef notex_inno_colour
void owned_inno_colour(Accessor *styler, Sci_PositionU end, int style) {
#include "notex_lexer_span_inno_colour_body.inc"
}
#define notex_json_read original_json_read
#include "notex_reference_lexer_span_json_read.inc"
#undef notex_json_read
void owned_json_read(LexAccessor *styler, Sci_PositionU start, Sci_PositionU count,
	unsigned char *text, Sci_PositionU styleCount, unsigned char *styles) {
#include "notex_lexer_span_json_read_body.inc"
}
#define notex_lisp_paint original_lisp_colour
#include "notex_reference_lexer_span_lisp_colour.inc"
#undef notex_lisp_paint
void owned_lisp_colour(Accessor *accessor, Sci_Position end, int style) {
#include "notex_lexer_span_lisp_colour_body.inc"
}
#define notex_make_colour_to original_make_colour
#include "notex_reference_lexer_span_make_colour.inc"
#undef notex_make_colour_to
void owned_make_colour(Accessor *styler, Sci_PositionU end, int style) {
#include "notex_lexer_span_make_colour_body.inc"
}
#define notex_make_read original_make_read
#include "notex_reference_lexer_span_make_read.inc"
#undef notex_make_read
void owned_make_read(Accessor *styler, Sci_PositionU start, Sci_PositionU count, unsigned char *text) {
#include "notex_lexer_span_make_read_body.inc"
}
#define notex_maxima_style original_maxima_colour
#include "notex_reference_lexer_span_maxima_colour.inc"
#undef notex_maxima_style
void owned_maxima_colour(Accessor *accessor, Sci_Position end, int style) {
#include "notex_lexer_span_maxima_colour_body.inc"
}
#define notex_plain_end original_plain_end
#include "notex_reference_lexer_span_plain_end.inc"
#undef notex_plain_end
void owned_plain_end(Accessor *document, Sci_PositionU position) {
#include "notex_lexer_span_plain_end_body.inc"
}
#define notex_plm_paint original_plm_colour
#include "notex_reference_lexer_span_plm_colour.inc"
#undef notex_plm_paint
void owned_plm_colour(Accessor *accessor, Sci_Position end, int style) {
#include "notex_lexer_span_plm_colour_body.inc"
}
#define notex_powershell_read original_powershell_read
#include "notex_reference_lexer_span_powershell_read.inc"
#undef notex_powershell_read
void owned_powershell_read(Accessor *styler, Sci_PositionU start, Sci_PositionU count,
                          unsigned char *text, unsigned char *styles) {
#include "notex_lexer_span_powershell_read_body.inc"
}
#define notex_props_colour_to original_props_colour
#include "notex_reference_lexer_span_props_colour.inc"
#undef notex_props_colour_to
void owned_props_colour(Accessor *styler, Sci_PositionU end, int style) {
#include "notex_lexer_span_props_colour_body.inc"
}
#define notex_props_read original_props_read
#include "notex_reference_lexer_span_props_read.inc"
#undef notex_props_read
void owned_props_read(Accessor *styler, Sci_PositionU start, Sci_PositionU count,
                     unsigned char *text, unsigned char *styles) {
#include "notex_lexer_span_props_read_body.inc"
}
#define notex_r_read original_r_read
#include "notex_reference_lexer_span_r_read.inc"
#undef notex_r_read
void owned_r_read(Accessor *styler, Sci_PositionU start, Sci_PositionU count,
                  unsigned char *text, unsigned char *styles) {
#include "notex_lexer_span_r_read_body.inc"
}
#define notex_registry_read original_registry_read
#include "notex_reference_lexer_span_registry_read.inc"
#undef notex_registry_read
void owned_registry_read(LexAccessor *styler, Sci_PositionU start, Sci_PositionU count,
	unsigned char *text, Sci_PositionU styleCount, unsigned char *styles) {
#include "notex_lexer_span_registry_read_body.inc"
}
#define notex_rust_colour original_rust_colour
#include "notex_reference_lexer_span_rust_colour.inc"
#undef notex_rust_colour
void owned_rust_colour(LexAccessor *accessor, Sci_Position end, int style) {
#include "notex_lexer_span_rust_colour_body.inc"
}
#define notex_rust_keyword original_rust_keyword
#include "notex_reference_lexer_span_rust_keyword.inc"
#undef notex_rust_keyword
int owned_rust_keyword(const WordList *words, const char *text) {
#include "notex_lexer_span_rust_keyword_body.inc"
}
#define notex_search_result_mark_count original_search_marks
#include "notex_reference_lexer_span_search_marks.inc"
#undef notex_search_result_mark_count
Sci_Position owned_search_marks(const SearchResultMarkings *markings, Sci_Position line) {
#include "notex_lexer_span_search_marks_body.inc"
}
#define notex_sml_paint original_sml_paint
#include "notex_reference_lexer_span_sml_paint.inc"
#undef notex_sml_paint
void owned_sml_paint(StyleContext *context, Accessor *accessor, Sci_Position end, int next) {
#include "notex_lexer_span_sml_paint_body.inc"
}
#define notex_caml_white_end original_sml_white
#include "notex_reference_lexer_span_sml_white.inc"
#undef notex_caml_white_end
int owned_sml_white(Accessor *accessor, Sci_Position end) {
#include "notex_lexer_span_sml_white_body.inc"
}
#define notex_toml_read original_toml_read
#include "notex_reference_lexer_span_toml_read.inc"
#undef notex_toml_read
void owned_toml_read(Accessor *styler, Sci_PositionU start, Sci_PositionU count, unsigned char *text) {
#include "notex_lexer_span_toml_read_body.inc"
}
#define notex_yaml_colour_to original_yaml_colour
#include "notex_reference_lexer_span_yaml_colour.inc"
#undef notex_yaml_colour_to
void owned_yaml_colour(Accessor *styler, Sci_PositionU end, int style) {
#include "notex_lexer_span_yaml_colour_body.inc"
}
#define notex_yaml_read original_yaml_read
#include "notex_reference_lexer_span_yaml_read.inc"
#undef notex_yaml_read
void owned_yaml_read(Accessor *styler, Sci_PositionU start, Sci_PositionU count, unsigned char *text) {
#include "notex_lexer_span_yaml_read_body.inc"
}
bool Compare(){size_t cases=0;for(int seed=0;seed<180;++seed)for(int kind=0;kind<32;++kind)for(int fail=-1;fail<8;++fail){Model a,b;a.seed=b.seed=seed;a.fail=b.fail=fail;a.length=b.length=seed%90;a.segment=b.segment=seed%70;a.encoding=b.encoding=static_cast<EncodingType>(seed%3);StyleContext ca,cb;ca.currentPos=cb.currentPos=seed%80;ca.state=cb.state=seed%40;a.observe=&ca;b.observe=&cb;std::array<unsigned char,512>ta,tb,sa,sb;ta.fill('!');tb=ta;sa.fill('?');sb=sa;a.output=ta.data();b.output=tb.data();std::array<WordList,7>wa,wb;for(int i=0;i<7;++i){wa[i]={&a,i};wb[i]={&b,i};}std::array<SearchResultMarkingLine,12>ma,mb;for(size_t i=0;i<ma.size();++i){ma[i]._segmentPostions.resize((seed+i)%3000);mb[i]._segmentPostions.resize(ma[i]._segmentPostions.size());}SearchResultMarkings marksA{seed%16-2,ma.data()},marksB{seed%16-2,mb.data()};if(marksA._length>12)marksA._length=marksB._length=12;ptrdiff_t widthA=-9,widthB=-9,ra=0,rb=0;bool ea=false,eb=false;const size_t start=seed%100,count=seed%33,styles=seed%20;const ptrdiff_t end=seed%130-10;unsigned char*styA=seed%13==0?ta.data()+4:sa.data();unsigned char*styB=seed%13==0?tb.data()+4:sb.data();
auto run=[&](bool owned){auto*m=owned?&b:&a;auto*t=owned?tb.data():ta.data();auto*s=owned?styB:styA;auto*c=owned?&cb:&ca;auto*w=owned?&widthB:&widthA;switch(kind){
case 0:if(owned){owned_batch_colour(m,end,seed%256);return ptrdiff_t(0);}else{original_batch_colour(m,end,seed%256);return ptrdiff_t(0);}
case 1:if(owned){owned_batch_read(m,start,count,t);return ptrdiff_t(0);}else{original_batch_read(m,start,count,t);return ptrdiff_t(0);}
case 2:if(owned){owned_batch_start(m,start);return ptrdiff_t(0);}else{original_batch_start(m,start);return ptrdiff_t(0);}
case 3:if(owned){owned_bullant_colour(m,end,seed%256);return ptrdiff_t(0);}else{original_bullant_colour(m,end,seed%256);return ptrdiff_t(0);}
case 4:if(owned){owned_cmake_colour(m,end,seed%256);return ptrdiff_t(0);}else{original_cmake_colour(m,end,seed%256);return ptrdiff_t(0);}
case 5:if(owned){return static_cast<ptrdiff_t>(owned_cpp_character(m,seed%100-5,w));}else{return static_cast<ptrdiff_t>(original_cpp_character(m,seed%100-5,w));}
case 6:if(owned){owned_crontab_colour(m,end,seed%256);return ptrdiff_t(0);}else{original_crontab_colour(m,end,seed%256);return ptrdiff_t(0);}
case 7:if(owned){owned_diff_colour(m,end,seed%256);return ptrdiff_t(0);}else{original_diff_colour(m,end,seed%256);return ptrdiff_t(0);}
case 8:if(owned){owned_diff_read(m,start,count,t);return ptrdiff_t(0);}else{original_diff_read(m,start,count,t);return ptrdiff_t(0);}
case 9:if(owned){owned_gui4cli_colour(c,m,end,seed%256);return ptrdiff_t(0);}else{original_gui4cli_colour(c,m,end,seed%256);return ptrdiff_t(0);}
case 10:if(owned){return static_cast<ptrdiff_t>(owned_html_range(m,seed%110-5,end,reinterpret_cast<char*>(t),seed%24));}else{return static_cast<ptrdiff_t>(original_html_range(m,seed%110-5,end,reinterpret_cast<char*>(t),seed%24));}
case 11:if(owned){owned_inno_colour(m,end,seed%256);return ptrdiff_t(0);}else{original_inno_colour(m,end,seed%256);return ptrdiff_t(0);}
case 12:if(owned){owned_json_read(m,start,count,t,styles,s);return ptrdiff_t(0);}else{original_json_read(m,start,count,t,styles,s);return ptrdiff_t(0);}
case 13:if(owned){owned_lisp_colour(m,end,seed%256);return ptrdiff_t(0);}else{original_lisp_colour(m,end,seed%256);return ptrdiff_t(0);}
case 14:if(owned){owned_make_colour(m,end,seed%256);return ptrdiff_t(0);}else{original_make_colour(m,end,seed%256);return ptrdiff_t(0);}
case 15:if(owned){owned_make_read(m,start,count,t);return ptrdiff_t(0);}else{original_make_read(m,start,count,t);return ptrdiff_t(0);}
case 16:if(owned){owned_maxima_colour(m,end,seed%256);return ptrdiff_t(0);}else{original_maxima_colour(m,end,seed%256);return ptrdiff_t(0);}
case 17:if(owned){owned_plain_end(m,start);return ptrdiff_t(0);}else{original_plain_end(m,start);return ptrdiff_t(0);}
case 18:if(owned){owned_plm_colour(m,end,seed%256);return ptrdiff_t(0);}else{original_plm_colour(m,end,seed%256);return ptrdiff_t(0);}
case 19:if(owned){owned_powershell_read(m,start,count,t,s);return ptrdiff_t(0);}else{original_powershell_read(m,start,count,t,s);return ptrdiff_t(0);}
case 20:if(owned){owned_props_colour(m,end,seed%256);return ptrdiff_t(0);}else{original_props_colour(m,end,seed%256);return ptrdiff_t(0);}
case 21:if(owned){owned_props_read(m,start,count,t,seed%4==0?nullptr:s);return ptrdiff_t(0);}else{original_props_read(m,start,count,t,seed%4==0?nullptr:s);return ptrdiff_t(0);}
case 22:if(owned){owned_r_read(m,start,count,t,s);return ptrdiff_t(0);}else{original_r_read(m,start,count,t,s);return ptrdiff_t(0);}
case 23:if(owned){owned_registry_read(m,start,count,t,styles,s);return ptrdiff_t(0);}else{original_registry_read(m,start,count,t,styles,s);return ptrdiff_t(0);}
case 24:if(owned){owned_rust_colour(m,end,seed%256);return ptrdiff_t(0);}else{original_rust_colour(m,end,seed%256);return ptrdiff_t(0);}
case 25:if(owned){return static_cast<ptrdiff_t>(owned_rust_keyword(owned?wb.data():wa.data(),"token"));}else{return static_cast<ptrdiff_t>(original_rust_keyword(owned?wb.data():wa.data(),"token"));}
case 26:if(owned){return static_cast<ptrdiff_t>(owned_search_marks(owned?&marksB:&marksA,seed%18-3));}else{return static_cast<ptrdiff_t>(original_search_marks(owned?&marksB:&marksA,seed%18-3));}
case 27:if(owned){owned_sml_paint(c,m,end,seed%31);return ptrdiff_t(0);}else{original_sml_paint(c,m,end,seed%31);return ptrdiff_t(0);}
case 28:if(owned){return static_cast<ptrdiff_t>(owned_sml_white(m,end));}else{return static_cast<ptrdiff_t>(original_sml_white(m,end));}
case 29:if(owned){owned_toml_read(m,start,count,t);return ptrdiff_t(0);}else{original_toml_read(m,start,count,t);return ptrdiff_t(0);}
case 30:if(owned){owned_yaml_colour(m,end,seed%256);return ptrdiff_t(0);}else{original_yaml_colour(m,end,seed%256);return ptrdiff_t(0);}
case 31:if(owned){owned_yaml_read(m,start,count,t);return ptrdiff_t(0);}else{original_yaml_read(m,start,count,t);return ptrdiff_t(0);}
}return ptrdiff_t(0);};try{ra=run(false);}catch(...){ea=true;}try{rb=run(true);}catch(...){eb=true;}if(ea!=eb||ra!=rb||widthA!=widthB||a.events!=b.events||a.segment!=b.segment||ca.state!=cb.state||ta!=tb||sa!=sb){std::fprintf(stderr,"lexer span mismatch seed=%d kind=%d fail=%d errors=%d/%d return=%lld/%lld width=%lld/%lld events=%zu/%zu\n",seed,kind,fail,ea,eb,static_cast<long long>(ra),static_cast<long long>(rb),static_cast<long long>(widthA),static_cast<long long>(widthB),a.events.size(),b.events.size());return false;}++cases;}
std::printf("PASS lexer span: %zu original read/zero/lookahead/styles/alias/paint/character/marks/Rust-keyword/partial-SDK-failure cases\n",cases);return true;}}
extern "C" bool notex_compare_lexer_span_reference(){return NotexLexerSpanReference::Compare();}
