using namespace Scintilla;using Scintilla::Internal::PRectangle;using Scintilla::Internal::XYPOSITION;using Scintilla::Internal::ColourRGBA;
using ColourOptional=std::optional<ColourRGBA>;enum class DrawPhase{none=0,back=1,indicatorsBack=2,text=4,indentationGuides=8,indicatorsFore=16,selectionTranslucent=32,lineTranslucent=64};
struct Event{int operation=0;ptrdiff_t first=0,second=0,third=0;double real=0;};
struct Trace{std::vector<Event>events;int fail=-1,calls=0;void(*onDraw)(void*)=nullptr;void *context=nullptr;void Add(Event event){events.push_back(event);if(calls++==fail)throw std::runtime_error("native drawline binding");if(event.operation>=20&&onDraw)onDraw(context);}};
struct Range{ptrdiff_t start,end;};struct ForwardRange{ptrdiff_t start,end;ForwardRange(ptrdiff_t first,ptrdiff_t last):start(first),end(last){}explicit ForwardRange(Range range):start(range.start),end(range.end){}ptrdiff_t First()const{return start;}ptrdiff_t Last()const{return end;}};
struct MockDocument{Trace *trace;explicit MockDocument(Trace&t):trace(&t){}Sci::Position LineStart(Sci::Line line)const{trace->Add({1,line});return line*17;}};
struct EditModel{Trace *trace;MockDocument *pdoc;struct{bool active=false;}caret;EditModel(Trace&t,MockDocument&d):trace(&t),pdoc(&d){}int GetMark(Sci::Line line)const{trace->Add({2,line});return 42;}};
struct ViewStyle{Trace *trace;struct{bool visible=true;}selection;bool opaque=true;explicit ViewStyle(Trace&t):trace(&t){}ColourOptional Background(int mark,bool active,bool contains)const{trace->Add({3,mark,active,contains});return ColourRGBA(0x71234567);}bool IsLineFrameOpaque(bool active,bool contains)const{trace->Add({6,active,contains});return opaque;}};
struct LineLayout{Trace *trace;int lines=3;double wrapIndent=5.75;bool containsCaret=false;enum class Scope{visibleOnly,includeEnd};explicit LineLayout(Trace&t):trace(&t){}Range SubLineRange(int sub,Scope scope)const{trace->Add({4,sub,static_cast<int>(scope)});return {sub*4,sub*4+(scope==Scope::visibleOnly?4:5)};}double GetPosition(ptrdiff_t position)const{trace->Add({5,position});return position*5.25;}};
struct Surface{Trace *trace;explicit Surface(Trace&t):trace(&t){}void SetClip(PRectangle){trace->Add({8});}void PopClip(){trace->Add({9});}};
using DrawWrapMarkerFn=void(*)(Surface *,PRectangle,bool,ColourRGBA);
void DrawWrapIndentAndMarker(Surface *surface,const ViewStyle&,const LineLayout*,int x,PRectangle,ColourOptional,DrawWrapMarkerFn,bool active){surface->trace->Add({21,x,active});}
void DrawBackground(Surface*surface,const EditModel&,const ViewStyle&,const LineLayout*,int x,PRectangle,int sub,ForwardRange range,Sci::Position start,ColourOptional){surface->trace->Add({22,x,sub,range.Last(),static_cast<double>(start)});}
void DrawCaretLineFramed(Surface *surface,const ViewStyle&,const LineLayout*,PRectangle,int sub){surface->trace->Add({26,sub});}
void DrawIndicators(Surface *surface,const EditModel&,const ViewStyle&,const LineLayout*,Sci::Line line,int x,PRectangle,int sub,Sci::Position end,bool under,int tab){surface->trace->Add({27,x,under,end,static_cast<double>(tab+sub)});}
void DrawEdgeLine(Surface*surface,const ViewStyle&,const LineLayout*,int x,PRectangle,ForwardRange range){surface->trace->Add({28,x,range.First(),range.Last()});}
void DrawMarkUnderline(Surface*surface,const EditModel&,const ViewStyle&,Sci::Line line,PRectangle){surface->trace->Add({29,line});}
void DrawTranslucentSelection(Surface*surface,const EditModel&,const ViewStyle&,const LineLayout*,Sci::Line line,int x,PRectangle,int sub,ForwardRange range,int tab,Layer layer){surface->trace->Add({30,x,static_cast<int>(layer),range.Last(),static_cast<double>(tab+sub)});}
void DrawTranslucentLineState(Surface*surface,const EditModel&,const ViewStyle&,const LineLayout*,Sci::Line line,PRectangle,int sub,Layer layer){surface->trace->Add({31,line,sub,static_cast<int>(layer)});}
class EditView{public:Trace *trace;bool bufferedDraw=true,overlap=false;PhasesDraw phasesDraw=PhasesDraw::Two;DrawWrapMarkerFn customDrawWrapMarker=nullptr;int tabWidthMinimumPixels=2;explicit EditView(Trace&t):trace(&t){}bool LinesOverlap()const{trace->Add({7});return overlap;}
 void DrawAnnotation(Surface*,const EditModel&,const ViewStyle&,const LineLayout*,Sci::Line line,int x,PRectangle,int sub,DrawPhase phase){trace->Add({20,x,sub,static_cast<int>(phase),static_cast<double>(line)});}
 void DrawFoldDisplayText(Surface*,const EditModel&,const ViewStyle&,const LineLayout*,Sci::Line line,int x,PRectangle,int sub,double start,DrawPhase phase){trace->Add({23,x,static_cast<int>(phase),sub,start});}
 void DrawEOLAnnotationText(Surface*,const EditModel&,const ViewStyle&,const LineLayout*,Sci::Line line,int x,PRectangle,int sub,double start,DrawPhase phase){trace->Add({24,x,static_cast<int>(phase),sub,start});}
 void DrawEOL(Surface*,const EditModel&,const ViewStyle&,const LineLayout*,Sci::Line line,int x,PRectangle,int sub,Sci::Position end,double start,ColourOptional){trace->Add({25,x,sub,end,start});}
 void DrawForeground(Surface*,const EditModel&,const ViewStyle&,const LineLayout*,int x,PRectangle,int sub,Sci::Line visible,ForwardRange range,Sci::Position start,ColourOptional){trace->Add({32,x,sub,visible,static_cast<double>(start+range.Last())});}
 void DrawIndentGuidesOverEmpty(Surface*,const EditModel&,const ViewStyle&,const LineLayout*,Sci::Line line,int x,PRectangle,int sub,Sci::Line visible){trace->Add({33,x,sub,line,static_cast<double>(visible)});}
 void DrawLine(Surface*,const EditModel&,const ViewStyle&,const LineLayout*,Sci::Line,Sci::Line,int,PRectangle,int,DrawPhase);
};
struct Scene{Trace trace;MockDocument document;EditModel model;ViewStyle style;LineLayout line;Surface surface;EditView view;Scene():document(trace),model(trace,document),style(trace),line(trace),surface(trace),view(trace){}}
;
