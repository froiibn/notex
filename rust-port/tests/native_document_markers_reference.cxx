#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <functional>
#include <map>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
namespace Sci {using Position=ptrdiff_t;using Line=ptrdiff_t;}
using Sci_Position=ptrdiff_t;
#define SCI_METHOD
namespace {
enum class ModificationFlags {ChangeMarker=0x200,ChangeFold=8,ChangeIndicator=0x4000,User=16};
constexpr ModificationFlags operator|(ModificationFlags a,ModificationFlags b){return static_cast<ModificationFlags>(static_cast<int>(a)|static_cast<int>(b));}
enum class MarkerOutline {HistoryRevertedToOrigin=21};enum class FoldLevel:int {None=0};
struct DocModification {ModificationFlags modificationType;Sci::Position position,length;Sci::Line line;FoldLevel foldLevelNow=FoldLevel::None,foldLevelPrev=FoldLevel::None;DocModification(ModificationFlags f,Sci::Position p=0,Sci::Position n=0,Sci::Line=0,const char * =nullptr,Sci::Line l=0):modificationType(f),position(p),length(n),line(l){}};
using Event=std::tuple<int,Sci::Position,Sci::Position,Sci::Position,Sci::Position>;
struct MarkerStore {std::map<Sci::Line,uint32_t> marks;std::function<void(int,Sci::Position,Sci::Position,Sci::Position)> event;
	int MarkValue(Sci::Line l)const{auto i=marks.find(l);return i==marks.end()?0:static_cast<int>(i->second);}
	int AddMark(Sci::Line l,int n,Sci::Line lines){event(0,l,n,lines);const int previous=MarkValue(l);marks[l]|=1u<<(n&31);return previous;}
	bool DeleteMark(Sci::Line l,int n,bool all){event(1,l,n,all);auto i=marks.find(l);if(i==marks.end())return false;const uint32_t old=i->second;i->second=n<0?0:i->second&~(1u<<(n&31));return i->second!=old;}
	void DeleteMarkFromHandle(int handle){event(2,handle,0,0);marks.erase(handle);}
};
struct LevelStore {std::map<Sci::Line,int> levels;std::function<void(int,Sci::Position,Sci::Position,Sci::Position)> event;int SetLevel(Sci::Line l,int value,Sci::Line lines){event(3,l,value,lines);const int previous=levels[l];levels[l]=value;return previous;}};
template<class T>struct FillResult{bool changed;T position,fillLength;};
struct Decoration {std::function<void(int,Sci::Position,Sci::Position,Sci::Position)> event;FillResult<Sci::Position> FillRange(Sci::Position p,int value,Sci::Position n){event(4,p,value,n);return {bool(value&1),p+1,n-1};}};
struct Base {MarkerStore markers;LevelStore levels;Decoration *decorations;Sci::Line lines=4;std::function<void(DocModification)> notify;MarkerStore *Markers(){return &markers;}const MarkerStore *Markers()const{return &markers;}LevelStore *Levels(){return &levels;}Sci::Line LinesTotal()const noexcept{return lines;}Sci::Position LineStart(Sci::Line l)const noexcept{return l*5;}Sci::Position LineEnd(Sci::Line l)const noexcept{return l*5+3;}int EditionAt(Sci::Position p)const noexcept{return static_cast<int>((p+20)%5);}Sci::Position EditionEndRun(Sci::Position p)const noexcept{return p+1;}int EditionDeletesAt(Sci::Position p)const noexcept{return static_cast<int>(p+20)%16;}Sci::Position EditionNextDelete(Sci::Position p)const noexcept{return p+2;}void NotifyModified(DocModification m){notify(m);}};
#define DECLARE_DOCUMENT struct Document:Base {int GetMark(Sci::Line,bool)const;int AddMark(Sci::Line,int);void AddMarkSet(Sci::Line,int);void DeleteMark(Sci::Line,int);void DeleteMarkFromHandle(int);void DeleteAllMarks(int);int SetLevel(Sci_Position,int);void DecorationFillRange(Sci_Position,int,Sci_Position);};
namespace Original {DECLARE_DOCUMENT
#include "notex_reference_document_markers.inc"
}
namespace Port {DECLARE_DOCUMENT
#include "notex_document_markers_adapter.inc"
}
struct Result {std::vector<Event> events;std::string error;std::map<Sci::Line,uint32_t> marks;std::map<Sci::Line,int> levels;Sci::Line lines=0;int result=0;bool operator==(const Result &b)const{return events==b.events&&error==b.error&&marks==b.marks&&levels==b.levels&&lines==b.lines&&result==b.result;}};
template<class D>Result Run(int op,Sci::Line line,int value,int flags,int action,int failure){D d;Decoration decoration;d.decorations=&decoration;Result r;int events=0;for(int row=0;row<4;++row)d.markers.marks[row]=(flags&1)?0x8000000d:0;d.levels.levels[1]=value;
	auto event=[&](int op,Sci::Position a,Sci::Position b,Sci::Position c){r.events.emplace_back(op,a,b,c,d.lines);if(events++==failure)throw std::runtime_error("storage");if(action==1&&op==0)d.lines=2;if(action==2&&op==1)d.lines=1;};d.markers.event=d.levels.event=decoration.event=event;
	d.notify=[&](DocModification m){r.events.emplace_back(5,static_cast<int>(m.modificationType),m.line,m.position,m.length);r.events.emplace_back(6,static_cast<int>(m.foldLevelNow),static_cast<int>(m.foldLevelPrev),0,0);if(events++==failure)throw std::runtime_error("watcher");};
	try{switch(op){case 0:r.result=d.GetMark(line,flags&2);break;case 1:r.result=d.AddMark(line,value);break;case 2:d.AddMarkSet(line,value);break;case 3:d.DeleteMark(line,value);break;case 4:d.DeleteMarkFromHandle(value);break;case 5:d.DeleteAllMarks(value);break;case 6:r.result=d.SetLevel(line,value);break;case 7:d.DecorationFillRange(line,value,9);break;}}
	catch(const std::exception &e){r.error=e.what();}r.marks=d.markers.marks;r.levels=d.levels.levels;r.lines=d.lines;return r;
}
}
extern "C" bool notex_compare_document_markers_reference(){size_t cases=0;for(int op=0;op<8;++op)for(Sci::Line line=-1;line<6;++line)for(int value:{-1,0,1,2,5,static_cast<int>(0x80000001u)})for(int flags=0;flags<4;++flags)for(int action=0;action<3;++action)for(int failure=-1;failure<35;++failure){if(!(Run<Original::Document>(op,line,value,flags,action,failure)==Run<Port::Document>(op,line,value,flags,action,failure))){std::fprintf(stderr,"marker mismatch %d %lld %d %d %d %d\n",op,(long long)line,value,flags,action,failure);return false;}++cases;}std::printf("Document marker/fold/indicator original differential passed: %zu cases\n",cases);return true;}
