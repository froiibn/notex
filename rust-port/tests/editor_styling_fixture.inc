using namespace Scintilla;using namespace Scintilla::Internal;
struct Editor;
struct Event{int op;ptrdiff_t a,b;PRectangle rect;double real;};
struct Trace{std::vector<Event>events;int fail=-1,mutateAt=0;void(*mutate)(Editor*)=nullptr;Editor*owner=nullptr;void Hit(int op,ptrdiff_t a=0,ptrdiff_t b=0,PRectangle rect=PRectangle{},double real=0,bool throws=true){events.push_back({op,a,b,rect,real});if(mutate&&static_cast<int>(events.size())>mutateAt)mutate(owner);if(throws&&static_cast<int>(events.size())==fail)throw std::runtime_error("styling failure");}};
template<typename T,typename...A>constexpr bool AnyOf(T t,A...a){return((t==a)||...);}
struct Range{Sci::Position start,end;explicit Range(Sci::Position p=0):start(p),end(p){}Range(Sci::Position a,Sci::Position b):start(a),end(b){}bool Valid()const{return start!=-1&&end!=-1;}};
enum class WorkItems{none=0,style=1,updateUI=2};
struct WorkNeeded{WorkItems items=WorkItems::none;Sci::Position upTo=0;void Reset(){items=WorkItems::none;upTo=0;}};
struct Surface{};
struct LineLayout{Trace*trace;Sci::Line line;int lines=2;LineLayout(Trace*trace,Sci::Line line):trace(trace),line(line){trace->Hit(0,line);}~LineLayout(){trace->Hit(1,line,std::uncaught_exceptions(),PRectangle{},0,false);}};
struct ViewStyle{int lineHeight=10,textStart=20;AnnotationVisible annotationVisible=AnnotationVisible::Standard;EOLAnnotationVisible eolAnnotationVisible=EOLAnnotationVisible::Hidden;};
struct View{Trace*trace=nullptr;bool nullLayout=false;std::shared_ptr<LineLayout>RetrieveLineLayout(Sci::Line line,Editor&){trace->Hit(2,line);if(nullLayout)return{};return std::make_shared<LineLayout>(trace,line);}void LayoutLine(Editor&,Surface*,const ViewStyle&,LineLayout*line,int width){trace->Hit(3,line->line,width);line->lines=1+line->line%3;}};
struct Document{
 Trace*trace=nullptr;Sci::Position endStyled=15;int salt=0;bool styleChanges=false;
 struct Duration{Trace*trace=nullptr;size_t actions=10000;size_t ActionsInAllowedTime(double seconds){trace->Hit(4,actions,0,PRectangle{},seconds);return actions;}}durationStyleOneByte;
 Sci::Position LineStart(Sci::Line line)const{trace->Hit(5,line);return line*10;}
 Sci::Position Length()const{trace->Hit(6);return 120;}
 int StyleIndexAt(Sci::Position position)const{trace->Hit(7,position,salt);return static_cast<int>(position%3)+salt;}
 void EnsureStyledTo(Sci::Position position){trace->Hit(8,position);endStyled=position;if(styleChanges)++salt;}
 Sci::Position GetEndStyled()const{trace->Hit(9,endStyled);return endStyled;}
 Sci::Line SciLineFromPosition(Sci::Position p)const{trace->Hit(10,p);return p/10;}
 Sci::Line LineFromPosition(Sci::Position p)const{trace->Hit(11,p);return p/10;}
 Sci::Line LineFromPositionAfter(Sci::Line start,size_t actions)const{trace->Hit(12,start,actions);return std::min<Sci::Line>(12,start+actions/1000+1);}
 Sci::Line LinesTotal()const{trace->Hit(13);return 12;}
 void StyleToAdjustingLineDuration(Sci::Position position){trace->Hit(14,position);endStyled=position;}
 int AnnotationLines(Sci::Line line)const{trace->Hit(15,line);return line%3;}
};
struct Contraction{Trace*trace=nullptr;std::array<int,32>heights{};Sci::Line LinesDisplayed()const{trace->Hit(16);return 24;}Sci::Line DocFromDisplay(Sci::Line line)const{trace->Hit(17,line);return line/2;}bool SetHeight(Sci::Line line,int height){trace->Hit(18,line,height);int&old=heights[static_cast<size_t>(line)%heights.size()];const bool changed=old!=height;old=height;return changed;}int GetHeight(Sci::Line line)const{trace->Hit(19,line);return heights[static_cast<size_t>(line)%heights.size()];}};
struct AutoSurface{Editor*editor;Surface surface;bool created;explicit AutoSurface(const Editor*);~AutoSurface();operator Surface*()const{return created?const_cast<Surface*>(&surface):nullptr;}};
struct Editor{
 using RangeType=Range;
 enum class PaintState{notPainting,painting,abandoned};enum class WrapScope{wsAll,wsVisible,wsIdle};enum class TickReason{caret,scroll,widen,dwell,platform};
 Trace trace;Document document;Document*pdoc=&document;Contraction contraction;Contraction*pcs=&contraction;ViewStyle vs;View view;
 struct Caret{bool on=false,active=false;}caret;
 struct WrapPending{bool needed=true;bool NeedsWrap()const{return needed;}}wrapPending;
 WorkNeeded workNeeded;IdleStyling idleStyling=IdleStyling::None;VirtualSpace virtualSpaceOptions=VirtualSpace::None;
 bool needIdleStyling=false,hasFocus=false,dwelling=false,paintAbandonedByStyling=false,paintingAllText=false,wrapping=true,capture=false,surfaceAvailable=true,marginWindow=false;
 Point ptMouseLast{5,6};PRectangle client{0,0,200,70},rcPaint{0,0,200,70};Sci::Line topLine=2;int wrapWidth=180;std::array<Sci::Position,2>braces{-1,-1};int bracesMatchStyle=0;PaintState paintState=PaintState::notPainting;
 Editor(){trace.owner=this;document.trace=document.durationStyleOneByte.trace=contraction.trace=view.trace=&trace;}
 bool NotifyUpdateUI(){trace.Hit(20);return true;}bool Wrapping()const noexcept{return wrapping;}bool WrapLines(WrapScope scope){trace.Hit(21,static_cast<int>(scope));wrapPending.needed=false;return true;}
 void InvalidateCaret(){trace.Hit(22,caret.on,caret.active);}bool HaveMouseCapture(){trace.Hit(23);return capture;}
 void ButtonMoveWithModifiers(Point point,unsigned time,KeyMod modifiers){trace.Hit(24,time,static_cast<int>(modifiers),PRectangle{},point.x+point.y);}void FineTickerCancel(TickReason reason){trace.Hit(25,static_cast<int>(reason));}
 void SetScrollBars(){trace.Hit(26);}void NotifyDwelling(Point point,bool state){trace.Hit(27,state,0,PRectangle{},point.x+point.y);}void Redraw(){trace.Hit(28);}void NotifyFocus(bool state){trace.Hit(29,state);}void CancelModes(){trace.Hit(30);}void ShowCaretAtCurrentPosition(){trace.Hit(31);}
 Sci::Line TopLineOfMain()const{const_cast<Trace&>(trace).Hit(32);return topLine;}PRectangle GetClientDrawingRectangle()const{const_cast<Trace&>(trace).Hit(33,0,0,client);return client;}
 void DiscardOverdraw(){trace.Hit(34);client.bottom-=10;}bool SynchronousStylingToVisible()const noexcept{return idleStyling==IdleStyling::None||idleStyling==IdleStyling::AfterVisible;}
 bool SetIdle(bool state){trace.Hit(35,state);return true;}PRectangle GetClientRectangle()const{const_cast<Trace&>(trace).Hit(36,0,0,client);return client;}
 bool HasMarginWindow()const noexcept{return marginWindow;}
 PRectangle RectangleFromRange(Range range,int overlap){trace.Hit(37,range.start,range.end);return PRectangle(0,(range.start/10-topLine)*10,200,(range.end/10-topLine+2)*10+overlap);}
 PRectangle GetTextRectangle()const{const_cast<Trace&>(trace).Hit(38);return PRectangle(20,0,200,70);}bool AbandonPaint(){trace.Hit(39);paintState=PaintState::abandoned;return true;}
 void RefreshStyleData(){trace.Hit(40);}void SetVerticalScrollPos(){trace.Hit(41);}
 bool Idle();void TickFor(TickReason reason);void SetFocusState(bool focusState);Sci::Position PositionAfterArea(PRectangle rcArea)const;
 void StyleToPositionInView(Sci::Position pos);Sci::Position PositionAfterMaxStyling(Sci::Position posMax,bool scrolling)const;void StartIdleStyling(bool truncatedLastStyling);
 void StyleAreaBounded(PRectangle rcArea,bool scrolling);void IdleStyle();void IdleWork();bool PaintContains(PRectangle rc);bool PaintContainsMargin();
 void CheckForChangeOutsidePaint(Range r);void SetBraceHighlight(Sci::Position pos0,Sci::Position pos1,int matchStyle);void SetAnnotationHeights(Sci::Line start,Sci::Line end);
 void SetAnnotationVisible(AnnotationVisible visible);void SetEOLAnnotationVisible(EOLAnnotationVisible visible);
};
AutoSurface::AutoSurface(const Editor*owner):editor(const_cast<Editor*>(owner)),created(editor->surfaceAvailable){editor->trace.Hit(42,created);}
AutoSurface::~AutoSurface(){editor->trace.Hit(43,std::uncaught_exceptions(),0,PRectangle{},0,false);}
