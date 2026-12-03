using namespace Scintilla;using Scintilla::Internal::Point;using Scintilla::Internal::PRectangle;using Scintilla::Internal::XYPOSITION;using Scintilla::Internal::ColourRGBA;using Scintilla::Internal::Fill;using Scintilla::Internal::Side;using Scintilla::Internal::Edge;
using ColourOptional=std::optional<ColourRGBA>;constexpr int MarkerMax=31,StyleDefault=32;
struct Event{int operation=0;ptrdiff_t argument=0;PRectangle rect{};};
struct Trace{std::vector<Event>events;int fail=-1,calls=0;void(*onFill)(void*)=nullptr;void *context=nullptr;void Add(Event e){events.push_back(e);if(calls++==fail)throw std::runtime_error("native decoration binding");}};
struct ViewStyle{
 struct Marker{MarkerSymbol markType=MarkerSymbol::Underline;Layer layer=Layer::Base;ColourRGBA back;ColourRGBA BackWithAlpha()const{return ColourRGBA(back,0x79);}};
 struct EdgeProperty{int column=3;ColourRGBA colour=ColourRGBA(0x71234567);ColourRGBA back=ColourRGBA(0x53123456);};
 Trace *trace;std::vector<Marker>markers=std::vector<Marker>(32);std::vector<EdgeProperty>theMultiEdge;EdgeProperty theEdge;std::vector<EdgeProperty>styles=std::vector<EdgeProperty>(64);EdgeVisualStyle edgeState=EdgeVisualStyle::None;double spaceWidth=5.25,aveCharWidth=6.75;ColourOptional caretBackground=ColourRGBA(0x56123456);int width=2;bool opaque=false;int maskDrawInText=0x55555555,maskInLine=static_cast<int>(0xaaaaaaaa);struct{Layer layer=Layer::Base;bool subLine=false,alwaysShow=false;int frame=0;}caretLine;struct{WrapVisualFlag visualFlags=WrapVisualFlag::None;WrapVisualLocation visualFlagsLocation=WrapVisualLocation::Default;}wrap;
 explicit ViewStyle(Trace&t):trace(&t){for(size_t i=0;i<markers.size();++i){markers[i].back=ColourRGBA(static_cast<int>(0x31415926+i));markers[i].markType=static_cast<MarkerSymbol>(i%3==0?22:i%3==1?29:5);markers[i].layer=static_cast<Layer>(i%3);}theMultiEdge={{-1,ColourRGBA(1)},{3,ColourRGBA(2)},{30,ColourRGBA(3)}};}
 ColourOptional ElementColour(Element element)const{trace->Add({1,static_cast<int>(element)});return caretBackground;}
 ColourRGBA ElementColourForced(Element element)const{trace->Add({2,static_cast<int>(element)});return caretBackground.value_or(ColourRGBA(0x123));}
 int GetFrameWidth()const{trace->Add({3});return width;}
 bool IsLineFrameOpaque(bool active,bool contains)const{trace->Add({4,static_cast<int>(active)+static_cast<int>(contains)*2});return opaque;}
 ColourRGBA WrapColour()const{trace->Add({5});return ColourRGBA(0x55123456);}
};
struct LineLayout{double wrapIndent=5.75;int lines=3;bool containsCaret=false;};
struct EditModel{Trace *trace;int marks=0;struct{bool active=false;}caret;explicit EditModel(Trace&t):trace(&t){}int GetMark(Sci::Line line)const{trace->Add({6,line});return marks;}};
struct ForwardRange{ptrdiff_t first,last;ForwardRange(ptrdiff_t a,ptrdiff_t b):first(a),last(b){}ptrdiff_t First()const{return first;}ptrdiff_t Last()const{return last;}};
struct Surface{Trace *trace;explicit Surface(Trace&t):trace(&t){}void FillRectangleAligned(PRectangle rect,Fill fill){trace->Add({7,fill.colour.AsInteger(),rect});if(trace->onFill)trace->onFill(trace->context);}};
using DrawWrapMarkerFn=void(*)(Surface *,PRectangle,bool,ColourRGBA);
void DrawWrapMarker(Surface *surface,PRectangle rect,bool end,ColourRGBA colour){surface->trace->Add({8,colour.AsInteger()+end,rect});}
void CustomWrapMarker(Surface *surface,PRectangle rect,bool end,ColourRGBA colour){surface->trace->Add({9,colour.AsInteger()+end,rect});}
struct Scene{Trace trace;ViewStyle style;LineLayout line;EditModel model;Surface surface;Scene():style(trace),model(trace),surface(trace){}}
;

