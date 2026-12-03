using namespace Scintilla;
using Scintilla::Internal::Point;
using Scintilla::Internal::PRectangle;
using Scintilla::Internal::XYPOSITION;
enum class PointEnd{start=0,lineEnd=1,subLineEnd=2,endEither=3};
struct Range{Sci::Position start,end;Range(Sci::Position start_,Sci::Position end_):start(start_),end(end_){} };
struct SelectionPosition{Sci::Position position,space;explicit SelectionPosition(Sci::Position position_=-1,Sci::Position space_=0):position(position_),space(std::max<Sci::Position>(space_,0)){}Sci::Position Position()const noexcept{return position;}Sci::Position VirtualSpace()const noexcept{return space;}double VirtualSpaceWidth(double width)const noexcept{return static_cast<double>(space)*width;}};
struct PointDocument{double x,y;PointDocument(double x_,double y_):x(x_),y(y_){} };
struct Event{int operation=0;ptrdiff_t first=0,second=0;double real=0;bool operator==(const Event &other)const{return operation==other.operation&&first==other.first&&second==other.second&&real==other.real;}};
struct Trace{std::vector<Event> events;int calls=0,fail=-1;void Add(Event event,bool mayThrow=false){events.push_back(event);if(mayThrow&&calls++==fail)throw std::runtime_error("native hit binding");}};
struct ViewStyle{struct Style{double spaceWidth=5.5;};std::vector<Style> styles=std::vector<Style>(64);int lineHeight=12,textStart=30;};
struct MockDocument{
	Trace *trace;explicit MockDocument(Trace &trace_):trace(&trace_){}
	Sci::Line SciLineFromPosition(Sci::Position position)const{trace->Add(Event{1,position},true);return std::clamp<Sci::Line>(position/17,0,3);}
	Sci::Position LineStart(Sci::Line line)const{trace->Add(Event{2,line},true);return std::clamp<Sci::Position>(line*17,0,67);}
	Sci::Line LinesTotal()const noexcept{trace->Add(Event{3});return 4;}
	Sci::Position Length()const noexcept{trace->Add(Event{4});return 67;}
	Sci::Position MovePositionOutsideChar(Sci::Position value,int direction,bool check=true)const{trace->Add(Event{5,value,direction,static_cast<double>(check)},true);return value%3==1?value+direction:value;}
};
struct MockContraction{
	Trace *trace;explicit MockContraction(Trace &trace_):trace(&trace_){}
	Sci::Line DisplayFromDoc(Sci::Line line)const noexcept{trace->Add(Event{6,line});return line*3;}
	Sci::Line DocFromDisplay(Sci::Line line)const noexcept{trace->Add(Event{7,line});return line<0?-1:line/3;}
};
struct EditModel{
	Trace *trace;MockDocument *pdoc;std::unique_ptr<MockContraction> pcs;int xOffset=3,wrapWidth=120;bool bidi=false;
	EditModel(Trace &trace_,MockDocument &doc):trace(&trace_),pdoc(&doc),pcs(std::make_unique<MockContraction>(trace_)){}
	bool BidirectionalEnabled()const noexcept{trace->Add(Event{8,bidi});return bidi;}
};
struct LineLayout{
	Trace *trace;int lines=3,numCharsInLine=13,numCharsBeforeEOL=12;double wrapIndent=2.5;Sci::Line document;
	explicit LineLayout(Trace &trace_,Sci::Line document_):trace(&trace_),document(document_){}
	~LineLayout(){trace->Add(Event{80,document});}
	int Start(int subline)const noexcept{constexpr int starts[]={0,4,8,13};return starts[std::clamp(subline,0,3)];}
	int LineStart(int subline)const noexcept{trace->Add(Event{10,subline});return Start(subline);}
	int LineLength(int subline)const noexcept{trace->Add(Event{11,subline});return Start(subline+1)-Start(subline);}
	enum class Scope{visibleOnly,includeEnd};
	Range SubLineRange(int subline,Scope scope)const noexcept{trace->Add(Event{12,subline,static_cast<int>(scope)});return {Start(subline),subline==lines-1?numCharsBeforeEOL:Start(subline+1)};}
	double GetPosition(Sci::Position position)const noexcept{trace->Add(Event{13,position});return position*5.25;}
	int SubLineFromPosition(int position,PointEnd end)const noexcept{trace->Add(Event{14,position,static_cast<int>(end)});if((static_cast<int>(end)&2)&&position>0&&(position==4||position==8))--position;return position<4?0:position<8?1:2;}
	Point PointFromPosition(int position,int height,PointEnd end)const noexcept{trace->Add(Event{15,position,height});const int line=SubLineFromPosition(position,end);return Point((position-Start(line))*5.25+(line>0?wrapIndent:0),line*height);}
	int EndLineStyle()const noexcept{trace->Add(Event{16});return 3;}
	int FindPositionFromX(double x,Range range,bool character)const noexcept{trace->Add(Event{17,range.start,range.end,x});const auto value=static_cast<Sci::Position>(character?std::round(x/5.25):std::floor(x/5.25));return static_cast<int>(std::clamp(value,range.start,range.end));}
};
struct ScreenLine{
	const LineLayout *line;size_t start,length;double width;Trace *trace;
	ScreenLine(const LineLayout *line_,int subline,const ViewStyle &,double width_,int minimum):line(line_),start(line_->LineStart(subline)),length(line_->LineLength(subline)),width(width_),trace(line_->trace){trace->Add(Event{20,static_cast<ptrdiff_t>(start),minimum,width},true);}
	~ScreenLine(){trace->Add(Event{91});}
};
struct IScreenLineLayout{virtual ~IScreenLineLayout()noexcept=default;virtual size_t PositionFromX(double,bool)=0;virtual double XFromPosition(size_t)=0;};
struct Surface;
struct ScreenLayout:IScreenLineLayout{
	Surface *surface;const ScreenLine *line;
	ScreenLayout(Surface *surface_,const ScreenLine *line_):surface(surface_),line(line_){}
	~ScreenLayout()noexcept;
	size_t PositionFromX(double,bool)override;
	double XFromPosition(size_t)override;
};
struct Surface{
	Trace *trace;void (*onDrop)(void *)=nullptr;void *dropContext=nullptr;
	explicit Surface(Trace &trace_):trace(&trace_){}
	std::unique_ptr<IScreenLineLayout> Layout(const ScreenLine *line){trace->Add(Event{21,0,0,line->width},true);return std::make_unique<ScreenLayout>(this,line);}
};
ScreenLayout::~ScreenLayout()noexcept{surface->trace->Add(Event{90});if(surface->onDrop)surface->onDrop(surface->dropContext);}
size_t ScreenLayout::PositionFromX(double x,bool character){surface->trace->Add(Event{22,character,0,x},true);return static_cast<size_t>(std::clamp<Sci::Position>(static_cast<Sci::Position>(character?std::round(x/6.5):std::floor(x/6.5)),0,line->length));}
double ScreenLayout::XFromPosition(size_t position){surface->trace->Add(Event{23,static_cast<ptrdiff_t>(position)},true);return position*6.5+1.25;}
class EditView{
public:
	Trace *trace;int tabWidthMinimumPixels=2;bool missingLayout=false;
	explicit EditView(Trace &trace_):trace(&trace_){}
	std::shared_ptr<LineLayout> RetrieveLineLayout(Sci::Line line,const EditModel &){trace->Add(Event{30,line},true);return missingLayout||line<0||line>=4?std::shared_ptr<LineLayout>{}:std::make_shared<LineLayout>(*trace,line);}
	void LayoutLine(const EditModel &,Surface *,const ViewStyle &,LineLayout *line,int width){trace->Add(Event{31,line->document,width},true);}
	static void UpdateBidiData(const EditModel &model,const ViewStyle &,LineLayout *){model.trace->Add(Event{32});model.BidirectionalEnabled();}
	Point LocationFromPosition(Surface *,const EditModel &,SelectionPosition,Sci::Line,const ViewStyle &,PointEnd,const PRectangle);
	Range RangeDisplayLine(Surface *,const EditModel &,Sci::Line,const ViewStyle &);
	SelectionPosition SPositionFromLocation(Surface *,const EditModel &,PointDocument,bool,bool,bool,const ViewStyle &,const PRectangle);
	SelectionPosition SPositionFromLineX(Surface *,const EditModel &,Sci::Line,int,const ViewStyle &);
	Sci::Line DisplayFromPosition(Surface *,const EditModel &,Sci::Position,const ViewStyle &);
	Sci::Position StartEndDisplayLine(Surface *,const EditModel &,Sci::Position,bool,const ViewStyle &);
};
struct Scene{Trace trace;MockDocument document;EditModel model;ViewStyle style;Surface surface;EditView view;Scene():document(trace),model(trace,document),surface(trace),view(trace){} };
