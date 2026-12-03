using namespace Scintilla;using namespace Scintilla::Internal;
using SurfaceID=void*;using WindowID=void*;
struct Editor;
struct Event{int op;ptrdiff_t a,b;PRectangle rect;double x,y;};
struct Trace{std::vector<Event>events;int fail=-1,mutateAt=0;void(*mutate)(Editor*)=nullptr;Editor*owner=nullptr;void Hit(int op,ptrdiff_t a=0,ptrdiff_t b=0,PRectangle rect=PRectangle{},double x=0,double y=0,bool throws=true){events.push_back({op,a,b,rect,x,y});if(mutate&&static_cast<int>(events.size())>mutateAt)mutate(owner);if(throws&&static_cast<int>(events.size())==fail)throw std::runtime_error("surface geometry failure");}};
inline Trace*activeTrace=nullptr;
struct Surface{
 Trace*trace;Technology technology;WindowID window=nullptr;SurfaceID drawing=nullptr;int mode=0;
 explicit Surface(Technology technology):trace(activeTrace),technology(technology){}
 static std::unique_ptr<Surface>Allocate(Technology technology){activeTrace->Hit(0,static_cast<int>(technology));return std::make_unique<Surface>(technology);}
 ~Surface(){trace->Hit(1,static_cast<int>(technology),std::uncaught_exceptions(),PRectangle{},0,0,false);}
 void Init(WindowID id){trace->Hit(2,reinterpret_cast<ptrdiff_t>(id));window=id;}
 void Init(SurfaceID sid,WindowID id){trace->Hit(3,reinterpret_cast<ptrdiff_t>(sid),reinterpret_cast<ptrdiff_t>(id));window=id;drawing=sid;}
 void SetMode(int value){trace->Hit(4,value);mode=value;}
};
struct Window{Trace*trace=nullptr;WindowID id=reinterpret_cast<void*>(21);WindowID GetID()const{trace->Hit(5,reinterpret_cast<ptrdiff_t>(id));return id;}};
struct SelectionPosition{Sci::Position position,space;explicit SelectionPosition(Sci::Position p=-1,Sci::Position s=0):position(p),space(std::max<Sci::Position>(0,s)){}Sci::Position Position()const{return position;}Sci::Position VirtualSpace()const{return space;}};
struct PointDocument{double x,y;PointDocument(double x=0,double y=0):x(x),y(y){}explicit PointDocument(Point point):x(point.x),y(point.y){}};
enum class PointEnd{start,lineEnd,subLineEnd,endEither};
struct Range{Sci::Position start,end;Range(Sci::Position start,Sci::Position end):start(start),end(end){}};
struct LineLayout{Trace*trace;Sci::Line line;int lines=2;LineLayout(Trace*trace,Sci::Line line):trace(trace),line(line){trace->Hit(6,line);}~LineLayout(){trace->Hit(7,line,std::uncaught_exceptions(),PRectangle{},0,0,false);}};
struct ViewStyle{int textStart=25,lineHeight=13;};
struct View{
 Trace*trace=nullptr;bool nullLayout=false;
 std::shared_ptr<LineLayout>RetrieveLineLayout(Sci::Line line,Editor&){trace->Hit(8,line);if(nullLayout)return{};return std::make_shared<LineLayout>(trace,line);}
 void LayoutLine(Editor&,Surface*,const ViewStyle&,LineLayout*line,int width){trace->Hit(9,line->line,width);line->lines=1+line->line%4;}
 Point LocationFromPosition(Surface*,Editor&,SelectionPosition position,Sci::Line top,const ViewStyle&,PointEnd end,PRectangle client){trace->Hit(10,position.Position(),static_cast<int>(end),client,position.VirtualSpace(),top);return Point(position.Position()*1.25+static_cast<int>(end),top*7+client.top+position.VirtualSpace());}
 SelectionPosition SPositionFromLocation(Surface*,Editor&,PointDocument point,bool invalid,bool character,bool space,const ViewStyle&,PRectangle client){trace->Hit(11,invalid,character,client,point.x,point.y);return SelectionPosition(static_cast<int>(point.x+point.y*3),space?2:0);}
 SelectionPosition SPositionFromLineX(Surface*,Editor&,Sci::Line line,int x,const ViewStyle&){trace->Hit(12,line,x);return SelectionPosition(line*10+x/3,x%3);}
 Sci::Line DisplayFromPosition(Surface*,Editor&,Sci::Position position,const ViewStyle&){trace->Hit(13,position);return position/4;}
 Range RangeDisplayLine(Surface*,Editor&,Sci::Line line,const ViewStyle&){trace->Hit(14,line);return Range(line*10,line*10+9);}
 Sci::Position StartEndDisplayLine(Surface*,Editor&,Sci::Position position,bool start,const ViewStyle&){trace->Hit(15,position,start);return position%3==0?-1:position+(start?-4:4);}
};
struct Document{Trace*trace=nullptr;Sci::Line LinesTotal()const{trace->Hit(16);return 12;}Sci::Position Length()const{trace->Hit(17);return 120;}};
struct Contraction{Trace*trace=nullptr;Sci::Line DocFromDisplay(Sci::Line line)const noexcept{trace->Hit(18,line,0,PRectangle{},0,0,false);return line/2;}};
struct AutoSurface{Editor*editor;std::unique_ptr<Surface>surface;explicit AutoSurface(const Editor*);~AutoSurface();operator Surface*()const{return surface.get();}};
struct Editor{
 using SelectionPositionType=SelectionPosition;using PointEndType=PointEnd;
 Trace trace;Window wMain;Technology technology=Technology::DirectWrite;ViewStyle vs;View view;Document document;Document*pdoc=&document;Contraction contraction;Contraction*pcs=&contraction;
 Sci::Line topLine=3;int xOffset=4,wrapWidth=100;PRectangle client{25,1,200,90};
 Editor(){trace.owner=this;activeTrace=&trace;wMain.trace=view.trace=document.trace=contraction.trace=&trace;}
 int CurrentSurfaceMode()const{const_cast<Trace&>(trace).Hit(19);return 27;}
 PRectangle GetTextRectangle()const{const_cast<Trace&>(trace).Hit(20,0,0,client);return client;}
 void RefreshStyleData(){trace.Hit(21);}
 Point GetVisibleOriginInMain()const{const_cast<Trace&>(trace).Hit(22);return Point(2.5,3.25);}
 PointDocument DocumentPointFromView(Point point)const{const_cast<Trace&>(trace).Hit(23,0,0,PRectangle{},point.x,point.y);return PointDocument(point.x+xOffset,point.y+topLine*vs.lineHeight);}
 std::unique_ptr<Surface>CreateMeasurementSurface()const;std::unique_ptr<Surface>CreateDrawingSurface(SurfaceID sid,std::optional<Technology>technologyOpt)const;
 Sci::Line WrapCount(Sci::Line line);Point LocationFromPosition(SelectionPosition pos,PointEnd pe=PointEnd::start);int XFromPosition(SelectionPosition sp);
 SelectionPosition SPositionFromLocation(Point pt,bool canReturnInvalid,bool charPosition,bool virtualSpace);SelectionPosition SPositionFromLineX(Sci::Line lineDoc,int x);Sci::Line LineFromLocation(Point pt)const noexcept;
 Sci::Line DisplayFromPosition(Sci::Position pos);Range RangeDisplayLine(Sci::Line lineVisible);Sci::Position StartEndDisplayLine(Sci::Position pos,bool start);
};
AutoSurface::AutoSurface(const Editor*owner):editor(const_cast<Editor*>(owner)),surface(editor->CreateMeasurementSurface()){editor->trace.Hit(24);}
AutoSurface::~AutoSurface(){editor->trace.Hit(25,std::uncaught_exceptions(),0,PRectangle{},0,0,false);}
