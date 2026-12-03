#include <array>
#include <cstddef>
#include <cstdio>
#include <exception>
#include <functional>
#include <memory>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
namespace Sci {using Position=ptrdiff_t;using Line=ptrdiff_t;}
namespace {
constexpr int CpUtf8=65001;
enum class LineEndType {Default=0,Unicode=1};
constexpr LineEndType operator&(LineEndType a,LineEndType b){return static_cast<LineEndType>(static_cast<int>(a)&static_cast<int>(b));}
using Event=std::tuple<int,int,Sci::Position,Sci::Position,int,int>;
struct Buffer {LineEndType active=LineEndType::Default;bool unicode=false;std::function<void(int,int)> event;void SetLineEndTypes(LineEndType v){event(1,static_cast<int>(v));active=v;}LineEndType GetLineEndTypes()const noexcept{return active;}void SetUTF8Substance(bool value){event(2,value);unicode=value;}};
struct Lexer {LineEndType supported=LineEndType::Default;std::function<void(int,int)> event;LineEndType LineEndTypesSupported(){event(3,0);return supported;}};
struct PerLine {int id;std::function<void(int,int,Sci::Position,Sci::Position)> event;explicit PerLine(int n):id(n){}virtual ~PerLine()=default;virtual void Init(){event(5,id,0,0);}virtual void InsertLine(Sci::Line line){event(6,id,line,0);}virtual void InsertLines(Sci::Line line,Sci::Line count){event(7,id,line,count);}virtual void RemoveLine(Sci::Line line){event(8,id,line,0);}};
struct Base {int dbcsCodePage=0;LineEndType lineEndBitSet=LineEndType::Default;Buffer cb;Lexer *pli=nullptr;Sci::Position endStyled=40;std::unique_ptr<PerLine> perLineData[6];std::function<void(int,int)> event;void SetCaseFolder(std::nullptr_t){event(0,0);}void ModifiedAt(Sci::Position p){event(4,0);endStyled=p;}};
#define DECLARE_DOCUMENT struct Document:Base {LineEndType LineEndTypesSupported()const;bool SetDBCSCodePage(int);bool SetLineEndTypesAllowed(LineEndType);void Init();void InsertLine(Sci::Line);void InsertLines(Sci::Line,Sci::Line);void RemoveLine(Sci::Line);};
namespace Original {DECLARE_DOCUMENT
#include "notex_reference_document_configuration.inc"
}
namespace Port {DECLARE_DOCUMENT
#include "notex_document_configuration_adapter.inc"
}
struct Result {std::vector<Event> events;std::string error;int codepage=0,mask=0,active=0,result=0;Sci::Position end=0;bool unicode=false;std::array<bool,6> present{};bool operator==(const Result &b)const{return events==b.events&&error==b.error&&codepage==b.codepage&&mask==b.mask&&active==b.active&&result==b.result&&end==b.end&&unicode==b.unicode&&present==b.present;}};
template<class D>Result Config(int mode,int cp,int value,int mask,int active,int supported,bool present,int action,int failure){D d;Lexer lexer;Result r;int events=0;d.dbcsCodePage=cp;d.lineEndBitSet=static_cast<LineEndType>(mask);d.cb.active=static_cast<LineEndType>(active);lexer.supported=static_cast<LineEndType>(supported);d.pli=present?&lexer:nullptr;
	d.event=[&](int op,int value){r.events.emplace_back(op,value,0,0,d.dbcsCodePage,static_cast<int>(d.lineEndBitSet));if(events++==failure)throw std::runtime_error("configuration");if(action==1&&op==0)d.lineEndBitSet=static_cast<LineEndType>(3);if(action==2&&op==1)d.dbcsCodePage=932;};d.cb.event=lexer.event=d.event;
	try{if(mode==0)r.result=static_cast<int>(d.LineEndTypesSupported());if(mode==1)r.result=d.SetDBCSCodePage(value);if(mode==2)r.result=d.SetLineEndTypesAllowed(static_cast<LineEndType>(value));}catch(const std::exception &e){r.error=e.what();}
	r.codepage=d.dbcsCodePage;r.mask=static_cast<int>(d.lineEndBitSet);r.active=static_cast<int>(d.cb.active);r.unicode=d.cb.unicode;r.end=d.endStyled;return r;
}
template<class D>Result PerLineRun(int mode,int flags,int action,int failure){D d;Result r;int events=0;
	std::function<void(int,int,Sci::Position,Sci::Position)> event=[&](int op,int id,Sci::Position line,Sci::Position count){r.events.emplace_back(op,id,line,count,0,0);if(events++==failure)throw std::runtime_error("per-line");if(action==1&&id==0)d.perLineData[3].reset();if(action==2&&id==0&&!d.perLineData[4]){d.perLineData[4]=std::make_unique<PerLine>(4);d.perLineData[4]->event=event;}};
	for(int i=0;i<6;++i)if(flags&(1<<i)){d.perLineData[i]=std::make_unique<PerLine>(i);d.perLineData[i]->event=event;}
	try{if(mode==0)d.Init();if(mode==1)d.InsertLine(-1);if(mode==2)d.InsertLines(7,5);if(mode==3)d.RemoveLine(3);}catch(const std::exception &e){r.error=e.what();}for(int i=0;i<6;++i)r.present[i]=d.perLineData[i]!=nullptr;return r;
}
}
extern "C" bool notex_compare_document_configuration_reference(){size_t cases=0;
	for(int mode=0;mode<3;++mode)for(int cp:{0,932,65001})for(int value:{0,932,65001,1,3})for(int mask=0;mask<4;++mask)for(int active=0;active<2;++active)for(int supported=0;supported<4;++supported)for(bool present:{false,true})for(int action=0;action<3;++action)for(int failure=-1;failure<5;++failure){if(!(Config<Original::Document>(mode,cp,value,mask,active,supported,present,action,failure)==Config<Port::Document>(mode,cp,value,mask,active,supported,present,action,failure))){std::fprintf(stderr,"config mismatch %d %d %d %d %d %d %d %d %d\n",mode,cp,value,mask,active,supported,present,action,failure);return false;}++cases;}
	for(int mode=0;mode<4;++mode)for(int flags=0;flags<64;++flags)for(int action=0;action<3;++action)for(int failure=-1;failure<7;++failure){if(!(PerLineRun<Original::Document>(mode,flags,action,failure)==PerLineRun<Port::Document>(mode,flags,action,failure)))return false;++cases;}
	std::printf("Document configuration/per-line original differential passed: %zu cases\n",cases);return true;
}
