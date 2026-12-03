using namespace Scintilla;
using XYPOSITION=double;constexpr int CpUtf8=65001;
struct Event{int operation=0;ptrdiff_t first=0,second=0;double real=0;};
struct Trace{std::vector<Event>events;int fail=-1,calls=0;void(*onDrop)(void*)=nullptr;void *dropContext=nullptr;void Add(Event e){events.push_back(e);if(calls++==fail)throw std::runtime_error("layout native binding");}void Drop(Event e)noexcept{events.push_back(e);if(onDrop)onDrop(dropContext);}};
struct Style{enum class CaseForce{mixed,upper,lower,camel};CaseForce caseForce=CaseForce::mixed;};
struct ViewStyle{std::vector<Style>styles=std::vector<Style>(64);bool viewEOL=false,someStylesForceCase=false;EdgeVisualStyle edgeState=EdgeVisualStyle::None;struct{ptrdiff_t column=8;}theEdge;struct{WrapVisualFlag visualFlags=WrapVisualFlag::None;WrapIndentMode indentMode=WrapIndentMode::Fixed;int visualStartIndent=2;Wrap state=Wrap::Word;}wrap;double aveCharWidth=5.75,spaceWidth=4.25;};
struct MockDocument{
 Trace *trace;std::string text{};std::vector<unsigned char>styles;int dbcsCodePage=65001;int indent=4;explicit MockDocument(Trace&t,int length):trace(&t),text(length,' '),styles(length){for(int i=0;i<length;++i){text[i]=i%11<3?' ':static_cast<char>('A'+i%26);styles[i]=i%4;}if(length>=2){text[length-2]='\r';text[length-1]='\n';}}
 Sci::Position LineStart(Sci::Line line)const{trace->Add({1,line});return line<=1?100:100+text.length();}
 Sci::Position LineEnd(Sci::Line line)const{trace->Add({2,line});return 100+std::max<int>(0,static_cast<int>(text.length())-2);}
 char CharAt(Sci::Position index)const{trace->Add({3,index});return text.at(index-100);}
 int StyleIndexAt(Sci::Position index)const{trace->Add({4,index});return styles.at(index-100);}
 Sci::Position FindColumn(Sci::Line line,Sci::Position column)const{trace->Add({5,line,column});return 100+column;}
 void GetCharRange(char *output,Sci::Position start,Sci::Position length)const{trace->Add({6,start,length});std::copy_n(text.data()+start-100,length,output);}
 void GetStyleRange(unsigned char *output,Sci::Position start,Sci::Position length)const{trace->Add({7,start,length});std::copy_n(styles.data()+start-100,length,output);}
 int IndentSize()const{trace->Add({8});return indent;}
 Sci::Line LinesTotal()const{return 3;}
};
struct EditModel{MockDocument *pdoc;std::unique_ptr<int>reprs=std::make_unique<int>(0);};
struct EditView;
struct LineLayout{enum class ValidLevel{invalid,checkTextAndStyle,positions,lines};static constexpr int wrapWidthInfinite=0x7ffffff;
 Trace *trace;int maxLineLength=4096,numCharsInLine=0,numCharsBeforeEOL=0,xHighlightGuide=17,edgeColumn=99,widthLine=wrapWidthInfinite,lines=7;double wrapIndent=1.25;ValidLevel validity=ValidLevel::invalid;std::unique_ptr<char[]>chars=std::make_unique<char[]>(4097);std::unique_ptr<unsigned char[]>styles=std::make_unique<unsigned char[]>(4097);std::vector<float>positions=std::vector<float>(4097,17);
 explicit LineLayout(Trace&t):trace(&t){}Sci::Line LineNumber()const{trace->Add({10});return 1;}
 void ClearPositions(){trace->Add({11});std::fill(positions.begin(),positions.end(),0);}
 void CalculatePositions(Sci::Line line,const EditView&,const ViewStyle&){trace->Add({12,line});float current=0;for(int i=0;i<numCharsInLine;++i){const float width=positions[i];positions[i]=current;current+=width;}positions[numCharsInLine]=current;}
 double GetPosition(Sci::Position index)const{trace->Add({13,index});return positions[index];}
 void WrapLine(const MockDocument*,Sci::Position start,Wrap wrap,double width){trace->Add({14,start,static_cast<int>(wrap),width});lines=3;}
};
struct TextSegment{int start,length;};struct ForwardRange{ptrdiff_t start,end;ForwardRange(ptrdiff_t s,ptrdiff_t e):start(s),end(e){} };
using SingleByteWidths=float[256];
class BreakFinder{LineLayout *line;Trace *trace;int position=0,end;public:enum class BreakFor{Text};BreakFinder(LineLayout*l,const void*,ForwardRange r,Sci::Position start,double,BreakFor,const MockDocument*,const int*,const void*):line(l),trace(l->trace),end(static_cast<int>(r.end)){trace->Add({20,start,end});}~BreakFinder()noexcept{trace->Drop({24});}bool More()const{trace->Add({21,position});return position<end;}bool SetNextSingleByteWidth(const SingleByteWidths&){trace->Add({22,position});if(position%7==0){line->positions[position++]=2.5f;return true;}return false;}TextSegment Next(){trace->Add({23,position});const int length=std::min(300,end-position);const TextSegment segment{position,length};position+=length;return segment;}};
struct Surface{Trace *trace;bool safe=true;explicit Surface(Trace&t):trace(&t){}bool SupportsFeature(Supports feature){trace->Add({30,static_cast<int>(feature)});return safe;}};
struct IPositionCache{Trace *trace;explicit IPositionCache(Trace&t):trace(&t){} };
thread_local Trace *threadsTrace=nullptr;
template<typename Func>void RunThreads(size_t threads,Func fun){threadsTrace->Add({40,static_cast<ptrdiff_t>(threads)});for(size_t i=0;i<std::max<size_t>(1,threads);++i)fun();}
namespace { void LayoutSegments(IPositionCache *cache,Surface*,const ViewStyle&,LineLayout*line,const std::vector<TextSegment>&segments,std::atomic<uint32_t>&next,bool unicode,bool multi){cache->trace->Add({41,unicode,multi});while(true){const uint32_t index=next.fetch_add(1);if(index>=segments.size())break;const auto &segment=segments[index];for(int i=0;i<segment.length;++i)line->positions[segment.start+i]=static_cast<float>(1.5+(i%5)*0.125);}}
} char CaseForce(Style::CaseForce mode,char ch,char previous){const auto upper=[](unsigned char value){return value>='a'&&value<='z'?value-'a'+'A':value;};const auto lower=[](unsigned char value){return value>='A'&&value<='Z'?value-'A'+'a':value;};const auto letter=[](unsigned char value){return (value>='A'&&value<='Z')||(value>='a'&&value<='z');};switch(mode){case Style::CaseForce::mixed:return ch;case Style::CaseForce::upper:return static_cast<char>(upper(ch));case Style::CaseForce::lower:return static_cast<char>(lower(ch));default:return static_cast<char>(letter(ch)&&!letter(previous)?upper(ch):lower(ch));}}
bool IsSpaceOrTab(char ch){return ch==' '||ch=='\t';}
class EditView{public:enum class SinglesState{invalid,valid,impossible};SinglesState singlesState=SinglesState::invalid;SingleByteWidths singles{};unsigned int maxLayoutThreads=4;static constexpr int bytesPerLayoutThread=1000;std::unique_ptr<IPositionCache>posCache;explicit EditView(Trace&t):posCache(std::make_unique<IPositionCache>(t)){}void CalculateSingles(const EditModel&,Surface*,const ViewStyle&,bool multi){posCache->trace->Add({50,multi});singlesState=SinglesState::valid;}void LayoutLine(const EditModel&,Surface*,const ViewStyle&,LineLayout*,int,bool=false);};
struct Scene{Trace trace;MockDocument document;EditModel model;LineLayout line;Surface surface;ViewStyle style;EditView view;explicit Scene(int length):document(trace,length),model{&document},line(trace),surface(trace),view(trace){threadsTrace=&trace;}}
;

