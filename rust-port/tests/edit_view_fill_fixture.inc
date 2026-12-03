using namespace Scintilla;using Scintilla::Internal::Point;using Scintilla::Internal::PRectangle;using Scintilla::Internal::XYPOSITION;using Scintilla::Internal::ColourRGBA;using Scintilla::Internal::Fill;using Scintilla::Internal::Clamp;using Scintilla::Internal::Edge;
using ColourOptional=std::optional<ColourRGBA>;
constexpr int StyleDefault=32,StyleBraceLight=34,StyleBraceBad=35,StyleControlChar=36;
enum InSelection{inNone,inMain,inAdditional};
struct Event{int operation=0;ptrdiff_t first=0,second=0;PRectangle rect{};double y=0;std::string text{};};
struct Trace{std::vector<Event>events;int fail=-1,calls=0;void(*onFill)(void*)=nullptr;void *context=nullptr;void Add(Event e){events.push_back(std::move(e));if(calls++==fail)throw std::runtime_error("native fill binding");}};
struct Font{int identity=0;};
struct ViewStyle{
 struct Style{ColourRGBA back;bool eolFilled=false;double capitalHeight=9.25;std::shared_ptr<Font>font=std::make_shared<Font>();};
 Trace *trace;std::vector<Style>styles=std::vector<Style>(64);std::map<Element,ColourRGBA>elements;ColourOptional background;struct{Layer layer=Layer::Base;bool visible=true,eolFilled=true;}selection;EdgeVisualStyle edgeState=EdgeVisualStyle::Background;struct{ColourRGBA colour=ColourRGBA(0x12345678);}theEdge;double maxAscent=11.5;
 explicit ViewStyle(Trace&t):trace(&t){for(size_t i=0;i<styles.size();++i){styles[i].back=ColourRGBA(static_cast<int>(i*977+0x70000000));styles[i].font->identity=static_cast<int>(i);styles[i].eolFilled=i%2==0;}}
 ColourOptional ElementColour(Element element)const{trace->Add({1,static_cast<int>(element)});const auto found=elements.find(element);return found==elements.end()?ColourOptional{}:ColourOptional{found->second};}
 ColourOptional Background(int mark,bool active,bool contains)const{trace->Add({2,mark,static_cast<int>(active)+static_cast<int>(contains)*2});return background;}
};
struct LineLayout{Trace *trace;int edgeColumn=3,numCharsBeforeEOL=12,lines=3,lastStyle=4;bool containsCaret=false;explicit LineLayout(Trace&t):trace(&t){}int LastStyle()const{trace->Add({3});return lastStyle;}};
struct MockDocument{Trace *trace;int count=5;explicit MockDocument(Trace&t):trace(&t){}Sci::Line LinesTotal()const{trace->Add({4});return count;}};
struct EditModel{Trace *trace;MockDocument *pdoc;bool primarySelection=true,hasFocus=true;struct{bool active=false;}caret;InSelection selected=inNone;explicit EditModel(Trace&t,MockDocument&d):trace(&t),pdoc(&d){}InSelection LineEndInSelection(Sci::Line line)const{trace->Add({5,line});return selected;}int GetMark(Sci::Line line)const{trace->Add({6,line});return 0x1234;}};
struct Surface{Trace *trace;explicit Surface(Trace&t):trace(&t){}void FillRectangleAligned(PRectangle rect,Fill fill){trace->Add({7,fill.colour.AsInteger(),0,rect});if(trace->onFill)trace->onFill(trace->context);}void DrawTextClippedUTF8(PRectangle rect,const Font*font,double y,std::string_view text,ColourRGBA back,ColourRGBA fore){trace->Add({8,back.AsInteger(),fore.AsInteger(),rect,y,std::string(text)});trace->events.back().text+=std::to_string(font->identity);}};
struct Scene{Trace trace;ViewStyle style;LineLayout line;MockDocument document;EditModel model;Surface surface;Scene():style(trace),line(trace),document(trace),model(trace,document),surface(trace){}}
;
