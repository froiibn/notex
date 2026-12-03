using namespace Scintilla;using namespace Scintilla::Internal;
struct Editor;
struct Event{int op;ptrdiff_t a,b;PRectangle rect;double x,y;};
struct Trace{std::vector<Event>events;int fail=-1,mutateAt=0;void(*mutate)(Editor*)=nullptr;Editor*owner=nullptr;void Hit(int op,ptrdiff_t a=0,ptrdiff_t b=0,PRectangle rect=PRectangle{},double x=0,double y=0){events.push_back({op,a,b,rect,x,y});if(mutate&&static_cast<int>(events.size())>mutateAt)mutate(owner);if(static_cast<int>(events.size())==fail)throw std::runtime_error("caret view failure");}};
struct SelectionPosition{Sci::Position position=0,space=0;SelectionPosition()=default;explicit SelectionPosition(Sci::Position p,Sci::Position s=0):position(p),space(std::max<Sci::Position>(s,0)){}Sci::Position Position()const{return position;}Sci::Position VirtualSpace()const{return space;}bool IsValid()const{return position>=0;}void Add(Sci::Position value){position+=value;}void SetVirtualSpace(Sci::Position value){space=value;}};
struct SelectionRange{SelectionPosition caret,anchor;explicit SelectionRange(SelectionPosition p=SelectionPosition{}):caret(p),anchor(p){}SelectionRange(SelectionPosition c,SelectionPosition a):caret(c),anchor(a){}};
struct Selection{enum class SelTypes{none,stream,rectangle,lines,thin};std::vector<SelectionRange>ranges{SelectionRange(SelectionPosition(43)),SelectionRange(SelectionPosition(65)),SelectionRange(SelectionPosition(83))};size_t Count()const{return ranges.size();}SelectionRange&Range(size_t index){return ranges[index];}SelectionRange&RangeMain(){return ranges[0];}Sci::Position MainCaret()const{return ranges[0].caret.Position();}};
enum class XYScrollOptions{none=0,useMargin=1,vertical=2,horizontal=4,all=7};constexpr XYScrollOptions operator|(XYScrollOptions a,XYScrollOptions b){return static_cast<XYScrollOptions>(static_cast<int>(a)|static_cast<int>(b));}
struct CaretPolicySlop{CaretPolicy policy=CaretPolicy::Slop;int slop=3;};struct CaretPolicies{CaretPolicySlop x,y;};
enum class WorkItems{none=0,style=1,updateUI=2};
struct Document{Trace*trace=nullptr;Sci::Line SciLineFromPosition(Sci::Position p)const{trace->Hit(0,p);return p/10;}Sci::Position LineStart(Sci::Line line)const{trace->Hit(1,line);return line*10;}int AnnotationLines(Sci::Line line)const{trace->Hit(2,line);return line%3;}Sci::Position Length()const{trace->Hit(3);return 120;}};
struct Contraction{Trace*trace=nullptr;Sci::Line DisplayFromDoc(Sci::Line line)const{trace->Hit(4,line);return line*2;}Sci::Line DocFromDisplay(Sci::Line line)const{trace->Hit(5,line);return line/2;}int GetHeight(Sci::Line line)const{trace->Hit(6,line);return 2+line%3;}};
struct ViewStyle{int lineHeight=13;AnnotationVisible annotationVisible=AnnotationVisible::Standard;};
struct Editor{
 using SelectionPositionType=SelectionPosition;using SelectionRangeType=SelectionRange;using PolicyType=CaretPolicies;
 enum class TickReason{caret,scroll,widen,dwell,platform};enum class WrapScope{wsAll,wsVisible,wsIdle};static constexpr int tickerToleranceFraction=10;
 struct XYScrollPosition{int xOffset;Sci::Line topLine;XYScrollPosition(int x,Sci::Line top):xOffset(x),topLine(top){}};
 Trace trace;Document document;Document*pdoc=&document;Contraction contraction;Contraction*pcs=&contraction;ViewStyle vs;Selection sel;SelectionPosition posDrag{-1};CaretPolicies caretPolicies;
 struct Caret{bool active=true,on=false;int period=500;}caret;struct Pending{Sci::Line start=2;}wrapPending;
 struct Margin{struct Highlight{Trace*trace=nullptr;bool enabled=false;bool NeedsDrawing(Sci::Line line)const{trace->Hit(7,line);return enabled;}}highlightDelimiter;}marginView;
 Sci::Line topLine=3;int xOffset=5,lastXChosen=31,scrollWidth=150;bool hasFocus=true,horizontalScrollBarVisible=true,virtualSpace=false,wrapChanged=true;Sci::Position hitPosition=45;Sci::Line desiredTop=4;int desiredX=7;PRectangle client{20.5,0,180.75,90};
 Editor(){trace.owner=this;document.trace=contraction.trace=marginView.highlightDelimiter.trace=&trace;}
 PRectangle GetTextRectangle(){trace.Hit(8,0,0,client);return client;}Point PointMainCaret(){trace.Hit(9);return LocationFromPosition(sel.RangeMain().caret);}
 Point LocationFromPosition(SelectionPosition pos){trace.Hit(10,pos.Position(),pos.VirtualSpace());return Point((pos.Position()%5)*8+pos.VirtualSpace()*4-xOffset,(pos.Position()/5-topLine)*vs.lineHeight);}
 Point LocationFromPosition(Sci::Position pos){return LocationFromPosition(SelectionPosition(pos));}
 Sci::Line LinesOnScreen(){trace.Hit(11);return 6;}bool UserVirtualSpace(){trace.Hit(12);return virtualSpace;}
 SelectionPosition SPositionFromLocation(Point point,bool invalid,bool character,bool space){trace.Hit(13,invalid,character,PRectangle{},point.x,point.y);return SelectionPosition(hitPosition,space?3:0);}
 void MovePositionTo(SelectionPosition position,Selection::SelTypes type,bool visible){trace.Hit(14,position.Position(),visible,PRectangle{},position.VirtualSpace(),static_cast<int>(type));sel.RangeMain().caret=position;}
 void SetTopLine(Sci::Line value){trace.Hit(15,value);topLine=value;}void SetVerticalScrollPos(){trace.Hit(16);}void ContainerNeedsUpdate(Update update){trace.Hit(17,static_cast<int>(update));}
 void SetScrollBars(){trace.Hit(18);}void SetHorizontalScrollPos(){trace.Hit(19);}void Redraw(){trace.Hit(20);}void UpdateSystemCaret(){trace.Hit(21);}
 void FineTickerCancel(TickReason reason){trace.Hit(22,static_cast<int>(reason),caret.period,PRectangle{},caret.active,caret.on);}void FineTickerStart(TickReason reason,int period,int tolerance){trace.Hit(23,static_cast<int>(reason),period,PRectangle{},tolerance);}
 void InvalidateRange(Sci::Position start,Sci::Position end){trace.Hit(24,start,end);}
 bool WrapLines(WrapScope scope){trace.Hit(25,static_cast<int>(scope));return wrapChanged;}
 XYScrollPosition XYScrollToMakeVisible(const SelectionRange&range,XYScrollOptions options,CaretPolicies policies){trace.Hit(26,range.caret.Position(),static_cast<int>(options),PRectangle{},policies.x.slop,policies.y.slop);return XYScrollPosition(desiredX,desiredTop);}
 void ScrollTo(Sci::Line value){trace.Hit(27,value);topLine=value;}void InvalidateSelection(SelectionRange range,bool whole){trace.Hit(28,range.caret.Position(),whole);}
 void NotifyCaretMove(){trace.Hit(29);}void ClaimSelection(){trace.Hit(30);}void SetHoverIndicatorPosition(Sci::Position position){trace.Hit(31,position);}void QueueIdleWork(WorkItems items){trace.Hit(32,static_cast<int>(items));}void RedrawSelMargin(){trace.Hit(33);}
 void MoveCaretInsideView(bool ensureVisible);void SetXYScroll(XYScrollPosition newXY);void ScrollRange(SelectionRange range);void EnsureCaretVisible(bool useMargin,bool vert,bool horiz);
 void ShowCaretAtCurrentPosition();void DropCaret();void CaretSetPeriod(int period);void InvalidateCaret();
 void MovedCaret(SelectionPosition newPos,SelectionPosition previousPos,bool ensureVisible,CaretPolicies policies);SelectionPosition PositionUpOrDown(SelectionPosition spStart,int direction,int lastX);
};
