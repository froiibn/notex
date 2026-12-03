#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <functional>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
namespace NotexDocumentGuardsFixture {
namespace Sci{using Position=ptrdiff_t;using Line=ptrdiff_t;}
using Sci_Position=ptrdiff_t;
#define SCI_METHOD
constexpr int CpUtf8=65001;bool UTF8IsAscii(unsigned char byte){return byte<128;}
using Event=std::tuple<int,ptrdiff_t,ptrdiff_t>;
std::function<void(int,ptrdiff_t,ptrdiff_t)> event;
struct CharacterExtracted{unsigned int character,widthBytes;};const CharacterExtracted characterEmpty{0xfffd,0};
struct Buffer{unsigned char byte=0;ptrdiff_t start=0;unsigned char UCharAt(ptrdiff_t pos)const{event(0,pos,0);return byte;}ptrdiff_t LineStart(ptrdiff_t line)const{event(1,line,0);return start;}int AllView()const{event(2,0,0);return 0;}};
struct Base{Buffer cb;int dbcsCodePage=0,tabInChars=8;ptrdiff_t lines=5,start=0,end=10;ptrdiff_t LinesTotal()const{event(3,0,0);return lines;}ptrdiff_t LineStart(ptrdiff_t line)const{event(4,line,0);return start;}ptrdiff_t LineEnd(ptrdiff_t line)const{event(5,line,0);return end;}};
int DocumentByteView(const Buffer &){event(6,0,0);return 0;}
struct Decoded{unsigned int value,width;};Decoded notex_document_character_before(int,int page,ptrdiff_t pos){event(7,page,pos);return {0x10000u+static_cast<unsigned int>(page),3};}
struct IndentScan{size_t bytes;int columns;};IndentScan ScanIndentation(const Buffer &,ptrdiff_t start,int tab){event(8,start,tab);return {static_cast<size_t>(start&7),tab*3};}
ptrdiff_t leading=0;ptrdiff_t ParagraphLeadingEnd(int,std::pair<ptrdiff_t,ptrdiff_t> range){event(9,range.first,range.second);return leading;}
#define DECLARE_GUARDS struct Document:Base{CharacterExtracted CharacterBefore(ptrdiff_t)const noexcept;int GetLineIndentation(ptrdiff_t);ptrdiff_t GetLineIndentPosition(ptrdiff_t)const noexcept;bool IsWhiteLine(ptrdiff_t)const;};
namespace Original {DECLARE_GUARDS
#include "notex_reference_document_guards.inc"
}
namespace Port {DECLARE_GUARDS
#include "notex_document_guards_adapter.inc"
}
struct Result{std::vector<Event> events;std::string error;ptrdiff_t result=0,width=0;bool operator==(const Result &b)const{return events==b.events&&error==b.error&&result==b.result&&width==b.width;}};
template<class D>Result Run(int kind,int page,int byte,ptrdiff_t line,int tab,ptrdiff_t start,ptrdiff_t end,int fault){D d;Result r;d.dbcsCodePage=page;d.cb.byte=static_cast<unsigned char>(byte);d.cb.start=d.start=start;d.end=end;d.tabInChars=tab;leading=(start+end)/2;int counter=0;event=[&](int op,ptrdiff_t a,ptrdiff_t b){r.events.emplace_back(op,a,b);if(counter++==fault&&(kind==1||kind==3)&&(op==3||op==4||op==5))throw std::runtime_error("guard getter");};try{switch(kind){case 0:{auto c=d.CharacterBefore(line);r.result=c.character;r.width=c.widthBytes;break;}case 1:r.result=d.GetLineIndentation(line);break;case 2:r.result=d.GetLineIndentPosition(line);break;case 3:r.result=d.IsWhiteLine(line);break;}}catch(const std::exception &e){r.error=e.what();}return r;}
extern "C" bool notex_compare_document_guards_reference(){size_t cases=0;for(int kind=0;kind<4;++kind)for(int page:{0,65001,932,1252,-1})for(int byte:{0,9,65,127,128,194,255})for(ptrdiff_t line:{ptrdiff_t(-1),ptrdiff_t(0),ptrdiff_t(1),ptrdiff_t(4),ptrdiff_t(5),ptrdiff_t(99),ptrdiff_t(1)<<35})for(int tab:{-3,0,1,8})for(ptrdiff_t start:{ptrdiff_t(0),ptrdiff_t(7),ptrdiff_t(1)<<35})for(ptrdiff_t end:{ptrdiff_t(-2),ptrdiff_t(0),ptrdiff_t(20)})for(int fault=-1;fault<5;++fault){if(!(Run<Original::Document>(kind,page,byte,line,tab,start,end,fault)==Run<Port::Document>(kind,page,byte,line,tab,start,end,fault))){std::fprintf(stderr,"document guards kind=%d page=%d byte=%d line=%lld tab=%d start=%lld end=%lld fault=%d\n",kind,page,byte,(long long)line,tab,(long long)start,(long long)end,fault);return false;}++cases;}
 std::printf("Document lazy wrapper guards differential passed: %zu cases\n",cases);return true;}
}
