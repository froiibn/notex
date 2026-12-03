#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <functional>
#include <memory>
#include <new>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
namespace Sci {using Position=ptrdiff_t;}
using Sci_Position=ptrdiff_t;
#define SCI_METHOD
namespace {
constexpr int CpUtf8=65001;constexpr double styleOneByteExpected=1.0/1'000'000,styleOneByteMinimum=styleOneByteExpected/10,styleOneByteMaximum=styleOneByteExpected*10;
enum class DocumentOption {Default=0,StylesNone=1,TextLarge=0x100};enum class EndOfLine {CrLf=0,Lf=2};enum class LineEndType {Default=0};enum class Status {Ok=0,Failure=1,BadAlloc=2};enum class CharacterClass {space,newLine,word,punctuation};
DocumentOption operator|(DocumentOption a,DocumentOption b){return static_cast<DocumentOption>(static_cast<int>(a)|static_cast<int>(b));}bool FlagSet(DocumentOption a,DocumentOption b){return (static_cast<int>(a)&static_cast<int>(b))!=0;}
bool IsPunctuation(int ch){return (ch>=0x21&&ch<=0x2f)||(ch>=0x3a&&ch<=0x40)||(ch>=0x5b&&ch<=0x60)||(ch>=0x7b&&ch<=0x7e);}
using Event=std::tuple<int,int,int>;
std::function<void(int,int,int,bool)> event;
struct PerLine {int id;explicit PerLine(int n):id(n){if(event)event(100+n,0,0,true);}virtual ~PerLine(){if(event)event(200+id,0,0,false);}};
struct LineMarkers:PerLine{LineMarkers():PerLine(0){}};struct LineLevels:PerLine{LineLevels():PerLine(1){}};struct LineState:PerLine{LineState():PerLine(2){}};struct LineAnnotation:PerLine{LineAnnotation():PerLine(3){}};
struct Decoration {bool large;explicit Decoration(bool l):large(l){if(event)event(104,l,0,true);}};
std::unique_ptr<Decoration> DecorationListCreate(bool large){return std::make_unique<Decoration>(large);}
struct ActionDuration {double initial,minimum,maximum;ActionDuration(double a,double b,double c)noexcept:initial(a),minimum(b),maximum(c){}};
struct Buffer {bool styles,large,unicode=false;void *perLine=nullptr;Buffer(bool s,bool l):styles(s),large(l){if(event)event(1,s,l,true);}bool HasStyles()const noexcept{return styles;}void SetPerLine(void *p){perLine=p;if(event)event(2,0,0,false);}void SetUTF8Substance(bool value){unicode=value;if(event)event(3,value,0,false);}};
struct Regex {int failure=0;std::vector<Event> *events;template<class D>const char *SubstituteByPosition(D *,const char *text,Sci::Position *length){events->emplace_back(9,static_cast<int>(*length),text!=nullptr);++*length;if(failure==1)throw std::runtime_error("regex");return text;}};
#define DECLARE_DOCUMENT struct Document {static constexpr int standardTabSize=8;int refCount;Buffer cb;Sci::Position endStyled;int styleClock,enteredModification,enteredStyling,enteredReadOnlyCount;bool insertionSet;std::unique_ptr<PerLine> perLineData[6];enum{ldMarkers,ldLevels,ldState,ldMargin,ldAnnotation,ldEOLAnnotation};std::unique_ptr<Decoration> decorations;std::unique_ptr<Regex> regex;EndOfLine eolMode;int dbcsCodePage;LineEndType lineEndBitSet;int tabInChars,indentInChars,actualIndentInChars;bool useTabs,tabIndents,backspaceUnindents;ActionDuration durationStyleOneByte;int wordClass=2,failLength=0,failInsert=0;std::vector<Event> calls;explicit Document(DocumentOption);DocumentOption Options()const noexcept;const char *SubstituteByPosition(const char *,Sci::Position *);bool IsWordPartSeparator(unsigned int)const;int AddData(const char *,Sci_Position);bool IsLarge()const noexcept{return cb.large;}CharacterClass WordCharacterClass(unsigned int)const{return static_cast<CharacterClass>(wordClass);}Sci::Position Length(){calls.emplace_back(7,0,0);if(failLength==1)throw std::bad_alloc();if(failLength==2)throw std::runtime_error("length");return 3;}Sci::Position InsertString(Sci::Position p,const char *,Sci::Position n){calls.emplace_back(8,static_cast<int>(p),static_cast<int>(n));if(failInsert==1)throw std::bad_alloc();if(failInsert==2)throw std::runtime_error("insert");return n;}};
namespace Original {DECLARE_DOCUMENT
#include "notex_reference_document_defaults.inc"
}
namespace Port {DECLARE_DOCUMENT
#include "notex_document_defaults_adapter.inc"
}
struct Result {std::vector<Event> events;std::vector<int64_t> fields;std::vector<double> durations;std::string error;bool operator==(const Result &b)const{return events==b.events&&fields==b.fields&&durations==b.durations&&error==b.error;}};
template<class D>Result Defaults(int options,int failure){Result r;int count=0;event=[&](int op,int a,int b,bool canThrow){r.events.emplace_back(op,a,b);if(canThrow&&count++==failure)throw std::bad_alloc();};
	try{auto d=std::make_unique<D>(static_cast<DocumentOption>(options));r.fields={d->refCount,d->cb.styles,d->cb.large,d->cb.unicode,d->cb.perLine==d.get(),d->endStyled,d->styleClock,d->enteredModification,d->enteredStyling,d->enteredReadOnlyCount,d->insertionSet,static_cast<int>(d->eolMode),d->dbcsCodePage,static_cast<int>(d->lineEndBitSet),d->tabInChars,d->indentInChars,d->actualIndentInChars,d->useTabs,d->tabIndents,d->backspaceUnindents,d->decorations->large,static_cast<int>(d->Options())};for(const auto &p:d->perLineData)r.fields.push_back(p?p->id:-1);r.durations={d->durationStyleOneByte.initial,d->durationStyleOneByte.minimum,d->durationStyleOneByte.maximum};}catch(const std::bad_alloc &){r.error="allocation";}event={};return r;
}
template<class D>Result Other(int flags,int action,int failure){D d(DocumentOption::Default);Result r;d.cb.large=flags&1;d.cb.styles=flags&2;d.wordClass=action%4;r.fields.push_back(static_cast<int>(d.Options()));for(unsigned int ch=0;ch<0x20000;++ch)r.fields.push_back(d.IsWordPartSeparator(ch));if(flags&4){d.regex=std::make_unique<Regex>();d.regex->events=&r.events;d.regex->failure=failure%2;}
	Sci::Position length=5;const char text[]="abc";try{const char *p=d.SubstituteByPosition(text,&length);r.fields.push_back(p==text);r.fields.push_back(p==nullptr);}catch(const std::exception &e){r.error=e.what();}r.fields.push_back(length);d.failLength=failure%3;d.failInsert=(failure/3)%3;r.fields.push_back(d.AddData(text,action-1));r.events.insert(r.events.end(),d.calls.begin(),d.calls.end());return r;
}
}
extern "C" bool notex_compare_document_defaults_reference(){size_t cases=0;for(int options=-1;options<514;++options)for(int failure=-1;failure<9;++failure){if(!(Defaults<Original::Document>(options,failure)==Defaults<Port::Document>(options,failure))){std::fprintf(stderr,"default mismatch %d %d\n",options,failure);return false;}++cases;}
	for(int flags=0;flags<8;++flags)for(int action=0;action<4;++action)for(int failure=0;failure<9;++failure){if(!(Other<Original::Document>(flags,action,failure)==Other<Port::Document>(flags,action,failure))){std::fprintf(stderr,"document option/status mismatch %d %d %d\n",flags,action,failure);return false;}++cases;}
	std::printf("Document defaults/options/status original differential passed: %zu scenarios, 37748736 word predicates\n",cases);return true;
}
