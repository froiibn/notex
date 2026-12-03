using namespace Scintilla;using namespace Scintilla::Internal;
struct PointDocument:Point{explicit PointDocument(Point point):Point(point){}};
struct Range{Sci::Position start,end;explicit Range(Sci::Position position=0):start(position),end(position){}Range(Sci::Position a,Sci::Position b):start(a),end(b){}Sci::Position First()const{return std::min(start,end);}Sci::Position Last()const{return std::max(start,end);}};
struct Event{int op;ptrdiff_t a,b;PRectangle rect;bool operator==(const Event&o)const{return op==o.op&&a==o.a&&b==o.b&&rect==o.rect;}};
struct Editor;
struct Trace{
 std::vector<Event>events;int fail=-1;void(*mutate)(Editor*)=nullptr;Editor*owner=nullptr;
 void Hit(int op,ptrdiff_t a=0,ptrdiff_t b=0,PRectangle rect=PRectangle{},bool throws=true){events.push_back({op,a,b,rect});if(mutate)mutate(owner);if(throws&&static_cast<int>(events.size())==fail)throw std::runtime_error("viewport failure");}
};
struct Window{Trace*trace=nullptr;bool created=false;PRectangle client{0.5,1.25,250.75,170.5};int id=0;bool Created()const noexcept{trace->Hit(10+id,created,0,PRectangle{},false);return created;}PRectangle GetClientPosition()const{trace->Hit(20+id,0,0,client);return client;}void InvalidateRectangle(PRectangle r){trace->Hit(30+id,0,0,r);}void InvalidateAll(){trace->Hit(40+id);}};
struct Surface{};
struct ViewStyle{Trace*trace=nullptr;Technology technology=Technology::Default;int lineHeight=13,textStart=25,rightMarginWidth=6,fixedColumnWidth=22,largestMarkerHeight=21,leftMarginWidth=4,lineOverlap=2;unsigned maskInLine=0,maskDrawInText=0;void Refresh(Surface&,int tabs){trace->Hit(50,tabs);}};
struct LineLayout{enum class ValidLevel{invalid,positions};};
struct Cache{Trace*trace=nullptr;void Invalidate(LineLayout::ValidLevel level)noexcept{trace->Hit(51,static_cast<int>(level),0,PRectangle{},false);}};
struct PositionCache{Trace*trace=nullptr;void Clear()noexcept{trace->Hit(52,0,0,PRectangle{},false);}};
struct EditView{Cache llc;PositionCache cache;PositionCache*posCache=&cache;bool overlap=false;Trace*trace=nullptr;bool LinesOverlap()const{trace->Hit(53,overlap);return overlap;}};
struct Document{Trace*trace=nullptr;int tabInChars=4;Sci::Position LineStart(Sci::Line line)const{trace->Hit(54,line);return line*10;}Sci::Line SciLineFromPosition(Sci::Position p)const{trace->Hit(55,p);return p/10;}};
struct Contraction{Trace*trace=nullptr;Sci::Line displayed=41;Sci::Line LinesDisplayed()const{trace->Hit(56,displayed);return displayed;}Sci::Line DocFromDisplay(Sci::Line line)const{trace->Hit(57,line);return line/2;}Sci::Line DisplayFromDoc(Sci::Line line)const{trace->Hit(58,line);return line*2;}Sci::Line DisplayLastFromDoc(Sci::Line line)const{trace->Hit(59,line);return line*2+1;}};
struct AutoSurface{Editor*editor;bool created;explicit AutoSurface(const Editor*);~AutoSurface();operator Surface*()const;Surface surface;};
struct Editor{
 using RangeType=Range;
 enum class PaintState{notPainting,painting,abandoned};
 Trace trace;Window wMain,wMargin;ViewStyle vs;EditView view;Document document;Document*pdoc=&document;Contraction contraction;Contraction*pcs=&contraction;
 Technology technology=Technology::DirectWrite;bool stylesValid=false,paintingAllText=false,redrawPendingText=false,redrawPendingMargin=false,endAtLastLine=true,surfaceAvailable=true;
 PaintState paintState=PaintState::notPainting;Sci::Line topLine=3;Sci::Position posTopLine=15;int xOffset=4;
 Editor(){trace.owner=this;wMain.trace=wMargin.trace=vs.trace=view.trace=view.llc.trace=view.cache.trace=document.trace=contraction.trace=&trace;wMargin.id=1;}
 void DropGraphics()noexcept{trace.Hit(60,0,0,PRectangle{},false);}void NeedWrapping(){trace.Hit(61);}void SetScrollBars(){trace.Hit(62);}void SetRectangularRange(){trace.Hit(63);}void ContainerNeedsUpdate(Update update){trace.Hit(64,static_cast<int>(update));}
 bool HasMarginWindow()const noexcept{return wMargin.Created();}
 PRectangle GetClientRectangle()const{return wMain.GetClientPosition();}PRectangle GetClientDrawingRectangle(){return GetClientRectangle();}
 void InvalidateStyleData()noexcept;void InvalidateStyleRedraw();void RefreshStyleData();
 virtual Point GetVisibleOriginInMain()const;PointDocument DocumentPointFromView(Point ptView)const;Sci::Line TopLineOfMain()const noexcept;
 Point ClientSize()const;PRectangle GetTextRectangle()const;Sci::Line LinesOnScreen()const;Sci::Line LinesToScroll()const;Sci::Line MaxScrollPos()const;
 void SetTopLine(Sci::Line topLineNew);bool AbandonPaint();void RedrawRect(PRectangle rc);void Redraw();void RedrawSelMargin(Sci::Line line,bool allAfter);
 PRectangle RectangleFromRange(Range r,int overlap);void InvalidateRange(Sci::Position start,Sci::Position end);
 virtual ~Editor()=default;
};
AutoSurface::AutoSurface(const Editor*owner):editor(const_cast<Editor*>(owner)),created(editor->surfaceAvailable){editor->trace.Hit(65,created);}
AutoSurface::~AutoSurface(){editor->trace.Hit(66,std::uncaught_exceptions(),0,PRectangle{},false);}
AutoSurface::operator Surface*()const{return created?const_cast<Surface*>(&surface):nullptr;}
struct OffsetEditor:Editor{Point GetVisibleOriginInMain()const override{const_cast<Trace&>(trace).Hit(67);return Point(3.25,-8.5);}};

