#include <algorithm>
#include <cstddef>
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
enum class ModificationFlags {ChangeLineState=0x8000,ChangeMargin=0x10000,ChangeAnnotation=0x20000,ChangeEOLAnnotation=0x400000};
struct DocModification {ModificationFlags modificationType;Sci::Position position,length;Sci::Line line,annotationLinesAdded=0;DocModification(ModificationFlags f,Sci::Position p,Sci::Position n=0,Sci::Line=0,const char * =nullptr,Sci::Line l=0):modificationType(f),position(p),length(n),line(l){}};
struct Storage {
	int kind=0;std::map<Sci::Line,std::tuple<int,int,int>> data;std::function<void(int,int,Sci::Line,int)> event;
	bool Empty()const noexcept{return data.empty();}
	void SetText(Sci::Line l,const char *text){event(0,kind,l,text?1:0);std::get<0>(data[l])=text?static_cast<int>(1+std::count(text,text+std::char_traits<char>::length(text),'\n')):0;}
	void SetStyle(Sci::Line l,int style){event(1,kind,l,style);std::get<1>(data[l])=style;}
	void SetStyles(Sci::Line l,const unsigned char *styles){event(2,kind,l,styles?*styles:0);std::get<2>(data[l])=styles?*styles:0;}
	int Lines(Sci::Line l)const noexcept{auto it=data.find(l);return it==data.end()?0:std::get<0>(it->second);}
	void ClearAll(){event(3,kind,0,0);data.clear();}
};
struct State {std::map<Sci::Line,int> data;std::function<void(int,int,Sci::Line,int)> event;int SetLineState(Sci::Line l,int state,Sci::Line lines){event(4,static_cast<int>(lines),l,state);const int previous=data[l];data[l]=state;return previous;}};
using Event=std::tuple<int,int,Sci::Line,Sci::Position,Sci::Position>;
struct Base {Storage margin,annotation,eol;State states;Sci::Line lines=4;std::function<void(DocModification)> notify;
	Storage *Margins(){return &margin;}Storage *Annotations(){return &annotation;}Storage *EOLAnnotations(){return &eol;}State *States(){return &states;}Sci::Line LinesTotal()const noexcept{return lines;}Sci::Position LineStart(Sci::Line l)const noexcept{return l*9;}int AnnotationLines(Sci::Line l)const noexcept{return annotation.Lines(l);}void NotifyModified(DocModification m){notify(m);}
};
#define DECLARE_DOCUMENT struct Document:Base {void MarginSetText(Sci::Line,const char *);void MarginSetStyle(Sci::Line,int);void MarginSetStyles(Sci::Line,const unsigned char *);void MarginClearAll();void AnnotationSetText(Sci::Line,const char *);void AnnotationSetStyle(Sci::Line,int);void AnnotationSetStyles(Sci::Line,const unsigned char *);void AnnotationClearAll();void EOLAnnotationSetText(Sci::Line,const char *);void EOLAnnotationSetStyle(Sci::Line,int);void EOLAnnotationClearAll();int SetLineState(Sci_Position,int);};
namespace Original {DECLARE_DOCUMENT
#include "notex_reference_document_annotations.inc"
}
namespace Port {DECLARE_DOCUMENT
#include "notex_document_annotations_adapter.inc"
}
struct Result {std::vector<Event> events;std::string error;std::map<Sci::Line,std::tuple<int,int,int>> data[3];std::map<Sci::Line,int> states;Sci::Line lines=0;int previous=0;bool operator==(const Result &b)const{return events==b.events&&error==b.error&&data[0]==b.data[0]&&data[1]==b.data[1]&&data[2]==b.data[2]&&states==b.states&&lines==b.lines&&previous==b.previous;}};
template<class D>Result Run(int kind,int operation,Sci::Line line,int initial,int action,int failure){
	D d;Result r;int events=0;bool recursive=false;Storage *storage[]={&d.margin,&d.annotation,&d.eol};
	for(int i=0;i<3;++i){storage[i]->kind=i;for(int row=0;row<initial;++row)storage[i]->data[row]={row+1,4,2};storage[i]->event=[&](int op,int k,Sci::Line l,int value){r.events.emplace_back(op,k,l,value,d.lines);if(events++==failure)throw std::runtime_error("storage");};}
	d.states.event=storage[0]->event;d.states.data[1]=5;
	d.notify=[&](DocModification m){r.events.emplace_back(5,static_cast<int>(m.modificationType),m.line,m.position,m.annotationLinesAdded);if(events++==failure)throw std::runtime_error("watcher");if(action==1)d.lines=1;if(action==2&&!recursive){recursive=true;d.AnnotationSetStyle(0,7);recursive=false;}};
	const unsigned char styles[]={3,4};
	try{if(operation==4)r.previous=d.SetLineState(line,initial);else if(kind==0){if(operation==0)d.MarginSetText(line,"a\nb\nc");if(operation==1)d.MarginSetStyle(line,8);if(operation==2)d.MarginSetStyles(line,styles);if(operation==3)d.MarginClearAll();}else if(kind==1){if(operation==0)d.AnnotationSetText(line,"a\nb\nc");if(operation==1)d.AnnotationSetStyle(line,8);if(operation==2)d.AnnotationSetStyles(line,styles);if(operation==3)d.AnnotationClearAll();}else{if(operation==0)d.EOLAnnotationSetText(line,"a\nb\nc");if(operation==1)d.EOLAnnotationSetStyle(line,8);if(operation==3)d.EOLAnnotationClearAll();}}
	catch(const std::exception &e){r.error=e.what();}
	for(int i=0;i<3;++i)r.data[i]=storage[i]->data;
	r.states=d.states.data;
	r.lines=d.lines;
	return r;
}
}
extern "C" bool notex_compare_document_annotations_reference(){size_t cases=0;
	for(int kind=0;kind<3;++kind)for(int operation=0;operation<5;++operation)for(Sci::Line line=-1;line<6;++line)for(int initial=0;initial<6;++initial)for(int action=0;action<3;++action)for(int failure=-1;failure<12;++failure){
		if(kind==2&&operation==2)continue;
		if(!(Run<Original::Document>(kind,operation,line,initial,action,failure)==Run<Port::Document>(kind,operation,line,initial,action,failure))){std::fprintf(stderr,"annotation mismatch %d %d %lld %d %d %d\n",kind,operation,(long long)line,initial,action,failure);
		return false;
		}++cases;
	}
	std::printf("document annotations original differential passed: %zu cases\n",cases);return true;
}
