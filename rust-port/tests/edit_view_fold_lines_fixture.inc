using namespace Scintilla;using Scintilla::Internal::PRectangle;using Scintilla::Internal::ColourRGBA;using Scintilla::Internal::Side;using Scintilla::Internal::Edge;
using ColourOptional=std::optional<ColourRGBA>;constexpr int StyleDefault=32;
struct Event{int operation=0;ptrdiff_t first=0;PRectangle rect{};};
struct Trace{std::vector<Event>events;int fail=-1,calls=0;void(*onExpand)(void*)=nullptr;void(*onFill)(void*)=nullptr;void *context=nullptr;void Add(Event event){events.push_back(event);if(calls++==fail)throw std::runtime_error("native fold lines binding");}};
struct MockDocument{Trace *trace;FoldLevel level=static_cast<FoldLevel>(0x2400),next=static_cast<FoldLevel>(0x401);explicit MockDocument(Trace&t):trace(&t){}FoldLevel GetFoldLevel(Sci::Line line)const{trace->Add({1,line});return line==3?level:next;}};
struct Contraction{Trace *trace;bool expanded=false,visible=true,nextVisible=false;explicit Contraction(Trace&t):trace(&t){}bool GetExpanded(Sci::Line line)const{trace->Add({2,line});if(trace->onExpand)trace->onExpand(trace->context);return expanded;}bool GetVisible(Sci::Line line)const{trace->Add({3,line});return line==3?visible:nextVisible;}};
struct EditModel{MockDocument *pdoc;Contraction *pcs;FoldFlag foldFlags=static_cast<FoldFlag>(30);};
struct ViewStyle{struct Style{ColourRGBA fore=ColourRGBA(0x71234567);};Trace *trace;std::vector<Style>styles=std::vector<Style>(64);ColourOptional fold=ColourRGBA(0x51234567),hidden=ColourRGBA(0x61234567);explicit ViewStyle(Trace&t):trace(&t){}ColourOptional ElementColour(Element element)const{trace->Add({4,static_cast<int>(element)});return element==Element::FoldLine?fold:hidden;}};
struct LineLayout{int lines=3;};
struct Surface{Trace *trace;explicit Surface(Trace&t):trace(&t){}void FillRectangleAligned(PRectangle rect,ColourRGBA colour){trace->Add({5,colour.AsInteger(),rect});if(trace->onFill)trace->onFill(trace->context);}};
struct Scene{Trace trace;MockDocument document;Contraction contraction;EditModel model;ViewStyle style;LineLayout line;Surface surface;Scene():document(trace),contraction(trace),model{&document,&contraction},style(trace),surface(trace){}}
;
