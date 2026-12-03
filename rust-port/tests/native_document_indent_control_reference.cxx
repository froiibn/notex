#include <algorithm>
#include <cstddef>
#include <cstdio>
#include <exception>
#include <functional>
#include <map>
#include <optional>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
namespace Sci {using Position=ptrdiff_t;using Line=ptrdiff_t;}
namespace {
using Event=std::tuple<int,Sci::Position,Sci::Position,int>;
std::function<void(Sci::Position,int,bool)> create;
std::string CreateIndentation(Sci::Position indent,int tab,bool spaces){create(indent,tab,spaces);std::string result;if(!spaces){result.assign(static_cast<size_t>(indent/tab),'\t');indent%=tab;}result.append(static_cast<size_t>(indent),' ');return result;}
struct Base {int tabInChars=4,indentSize=3,depth=0;bool useTabs=true;std::map<Sci::Line,std::string> lines;std::function<void(int,Sci::Position,Sci::Position)> event;
	Sci::Position GetLineIndentation(Sci::Line line){event(0,line,0);const auto &s=lines[line];Sci::Position columns=0;for(char ch:s){if(ch==' ')++columns;else if(ch=='\t')columns=((columns/tabInChars)+1)*tabInChars;else break;}return columns;}
	Sci::Position LineStart(Sci::Line line){event(1,line,0);return line*64;}Sci::Position LineEnd(Sci::Line line){event(2,line,0);return line*64+static_cast<Sci::Position>(lines[line].size());}
	Sci::Position GetLineIndentPosition(Sci::Line line){event(3,line,0);return line*64+static_cast<Sci::Position>(lines[line].find_first_not_of(" \t") == std::string::npos?lines[line].size():lines[line].find_first_not_of(" \t"));}
	void BeginUndoAction()noexcept{++depth;try{event(4,0,0);}catch(...) {}}void EndUndoAction()noexcept{try{event(5,0,0);}catch(...){}--depth;}
	bool DeleteChars(Sci::Position p,Sci::Position n){event(6,p,n);lines[p/64].erase(0,static_cast<size_t>(n));return true;}Sci::Position InsertString(Sci::Position p,const std::string &s){event(7,p,s.size());lines[p/64].insert(0,s);return s.size();}int IndentSize(){event(8,0,0);return indentSize;}
};
template<class D>class Undo {D *document;public:explicit Undo(D *d)noexcept:document(d){d->BeginUndoAction();}~Undo(){document->EndUndoAction();}};
#define DECLARE_DOCUMENT struct Document:Base {Sci::Position SetLineIndentation(Sci::Line,Sci::Position);void Indent(bool,Sci::Line,Sci::Line);};using UndoGroup=Undo<Document>;
namespace Original {DECLARE_DOCUMENT
#include "notex_reference_document_indent_control.inc"
}
namespace Port {DECLARE_DOCUMENT
#include "notex_document_indent_control_adapter.inc"
}
struct Result {std::vector<Event> events;std::string error;std::map<Sci::Line,std::string> lines;Sci::Position result=0;int depth=0;bool operator==(const Result &b)const{return events==b.events&&error==b.error&&lines==b.lines&&result==b.result&&depth==b.depth;}};
template<class D>Result Run(int mode,Sci::Line line,Sci::Position indent,int flags,int failure){D d;Result r;int count=0;d.lines={{0,"  abc"},{1,"\tq"},{2,""},{3,"    text"}};d.useTabs=flags&1;d.tabInChars=flags&2?8:4;d.indentSize=flags&4?2:3;
	d.event=[&](int op,Sci::Position a,Sci::Position b){r.events.emplace_back(op,a,b,d.depth);if(count++==failure)throw std::runtime_error("failure");};create=[&](Sci::Position n,int tab,bool spaces){d.event(9,n,tab+(spaces?100:0));};
	try{if(mode==0)r.result=d.SetLineIndentation(line,indent);else d.Indent(mode==1,line,indent);}catch(const std::exception &e){r.error=e.what();}create={};r.lines=d.lines;r.depth=d.depth;return r;
}
}
extern "C" bool notex_compare_document_indent_control_reference(){size_t cases=0;for(int mode=0;mode<3;++mode)for(Sci::Line line=-1;line<=4;++line)for(Sci::Position indent=-2;indent<=12;++indent)for(int flags=0;flags<8;++flags)for(int failure=-1;failure<35;++failure){if(!(Run<Original::Document>(mode,line,indent,flags,failure)==Run<Port::Document>(mode,line,indent,flags,failure))){std::fprintf(stderr,"indent control mismatch %d %lld %lld %d %d\n",mode,(long long)line,(long long)indent,flags,failure);return false;}++cases;}std::printf("Document indent control original differential passed: %zu cases\n",cases);return true;}
