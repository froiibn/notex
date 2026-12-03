using namespace Scintilla;
using Scintilla::Internal::ColourRGBA;
using Scintilla::Internal::Point;
using Scintilla::Internal::PRectangle;
using Scintilla::Internal::XYPOSITION;
using Scintilla::Internal::Fill;
using Scintilla::Internal::MakeUpperCase;
using Scintilla::Internal::MakeLowerCase;
using Scintilla::Internal::IsUpperOrLowerCase;
constexpr int StyleDefault=32,StyleBraceLight=34,StyleControlChar=36,StyleIndentGuide=37;
using XWidth=float;
using SingleByteWidths=float[256];
enum class DrawPhase{none=0,back=1,text=4,all=0x1ff};
struct Event {
	int operation=0,id=0;
	ptrdiff_t first=0,second=0;
	PRectangle rectangle{};
	double real=0;
	std::string text{};
	bool operator==(const Event &other)const{return operation==other.operation&&id==other.id&&first==other.first&&second==other.second&&rectangle==other.rectangle&&real==other.real&&text==other.text;}
};
struct Trace {
	std::vector<Event> events;
	int nextSurface=1,drawSteps=0,failDraw=-1;
	void Add(Event event,bool draw=false){events.push_back(std::move(event));if(draw&&drawSteps++==failDraw)throw std::runtime_error("native callback");}
};
inline Trace *activeTrace=nullptr;
class Font{};
class Surface {
public:
	Trace *trace;int id;
	Surface(Trace &trace_,int id_=0):trace(&trace_),id(id_){}
	virtual ~Surface(){trace->Add(Event{99,id});}
	std::unique_ptr<Surface> AllocatePixMap(int width,int height){trace->Add(Event{1,id,width,height},true);return std::make_unique<Surface>(*trace,trace->nextSurface++);}
	void FillRectangle(PRectangle area,ColourRGBA color){Event event{2,id,color.AsInteger()};event.rectangle=area;trace->Add(std::move(event),true);}
	void FlushDrawing(){trace->Add(Event{4,id},true);}
	void DrawTextNoClip(PRectangle area,const Font *,double baseline,std::string_view text,ColourRGBA fore,ColourRGBA back){Event event{5,id,fore.AsInteger(),back.AsInteger()};event.rectangle=area;event.real=baseline;event.text=std::string(text);trace->Add(std::move(event),true);}
	void FillRectangleAligned(PRectangle area,Fill fill){Event event{6,id,fill.colour.AsInteger()};event.rectangle=area;trace->Add(std::move(event),true);}
	void DrawTextTransparent(PRectangle area,const Font *,double baseline,std::string_view text,ColourRGBA fore){Event event{7,id,fore.AsInteger()};event.rectangle=area;event.real=baseline;event.text=std::string(text);trace->Add(std::move(event),true);}
};
struct Style {
	enum class CaseForce{mixed,upper,lower,camel};
	bool visible=true;
	ColourRGBA fore=ColourRGBA(0xFF123456),back=ColourRGBA(0xFF987654);
	std::shared_ptr<Font> font=std::make_shared<Font>();
};
struct ViewStyle {std::vector<Style> styles=std::vector<Style>(64);int lineHeight=12,ctrlCharPadding=3;bool ValidStyle(size_t index)const noexcept{return index<styles.size();}};
struct StyledText{size_t length;const char *text;bool multipleStyles;size_t style;const unsigned char *styles;};
struct Representation {
	static constexpr size_t maxLength=200;
	std::string stringRep;
	RepresentationAppearance appearance=RepresentationAppearance::Blob;
};
struct SpecialRepresentations {
	Trace *trace;
	std::array<Representation,256> entries;
	explicit SpecialRepresentations(Trace &trace_):trace(&trace_){for(size_t index=0;index<entries.size();++index){entries[index].stringRep=std::string(index%5+1,static_cast<char>('A'+index%26));entries[index].appearance=index%2?RepresentationAppearance::Plain:RepresentationAppearance::Blob;}}
	const Representation *GetRepresentation(std::string_view key)const{const unsigned char value=key.front();trace->Add(Event{20,0,value});return &entries[value];}
};
struct MockDocument {
	Trace *trace;
	explicit MockDocument(Trace &trace_):trace(&trace_){}
	Sci::Position LineStart(Sci::Line line)const{trace->Add(Event{30,0,line});return line*17;}
	Sci::Line SciLineFromPosition(Sci::Position position)const{trace->Add(Event{31,0,position});return position/17;}
	int GetStyleClock()const noexcept{trace->Add(Event{32});return 42;}
	Sci::Line LinesTotal()const noexcept{trace->Add(Event{33});return 90;}
};
struct MockSelection{Sci::Position MainCaret()const noexcept{return 38;}};
struct EditModel {
	Trace *trace;MockDocument *pdoc;MockSelection sel;
	std::unique_ptr<SpecialRepresentations> reprs;
	EditModel(Trace &trace_,MockDocument &doc):trace(&trace_),pdoc(&doc),reprs(std::make_unique<SpecialRepresentations>(trace_)){}
	Sci::Line LinesOnScreen()const noexcept{trace->Add(Event{34});return 12;}
};
class LineTabstops {
public:
	Trace *trace=activeTrace;
	std::map<Sci::Line,std::set<int>> tabs;
	void InsertLine(Sci::Line line){trace->Add(Event{40,0,line},true);}
	void RemoveLine(Sci::Line line){trace->Add(Event{41,0,line},true);}
	bool ClearTabstops(Sci::Line line)noexcept{trace->Add(Event{42,0,line});return tabs.erase(line)>0;}
	bool AddTabstop(Sci::Line line,int x){trace->Add(Event{43,0,line,x},true);return tabs[line].insert(x).second;}
	int GetNextTabstop(Sci::Line line,int x)const noexcept{trace->Add(Event{44,0,line,x});const auto found=tabs.find(line);if(found==tabs.end())return 0;const auto next=found->second.upper_bound(x);return next==found->second.end()?0:*next;}
};
struct LineLayout{int id=7;};
struct LineLayoutCache {
	Trace *trace=activeTrace;
	std::array<ptrdiff_t,6> arguments{};
	std::shared_ptr<LineLayout> Retrieve(Sci::Line line,Sci::Line caret,int length,int clock,Sci::Line screen,Sci::Line total){trace->Add(Event{50,0,line,caret},true);arguments={line,caret,length,clock,screen,total};return std::make_shared<LineLayout>();}
};
struct IPositionCache {
	Trace *trace=activeTrace;
	void (*afterMeasure)(void *)=nullptr;void *callbackContext=nullptr;
	double multiplier=1.125;
	void MeasureWidths(Surface *,const ViewStyle &,unsigned int style,bool unicode,std::string_view text,double *positions,bool locking){Event event{51,0,style,unicode};event.real=locking;event.text=std::string(text);trace->Add(std::move(event),true);for(size_t index=0;index<text.size();++index)positions[index]=(index+1)*multiplier+style/100.;if(afterMeasure)afterMeasure(callbackContext);}
};
class EditView {
public:
	std::unique_ptr<LineTabstops> ldTabstops;
	int tabWidthMinimumPixels=2;
	PhasesDraw phasesDraw=PhasesDraw::Two;
	std::unique_ptr<Surface> pixmapIndentGuide,pixmapIndentGuideHighlight;
	enum class SinglesState{invalid,valid,impossible}singlesState=SinglesState::invalid;
	SingleByteWidths singles{};
	LineLayoutCache llc;
	std::unique_ptr<IPositionCache> posCache=std::make_unique<IPositionCache>();
	unsigned int maxLayoutThreads=1;
	bool SetTwoPhaseDraw(bool)noexcept;bool SetPhasesDraw(int)noexcept;bool LinesOverlap()const noexcept;
	void SetLayoutThreads(unsigned int)noexcept;
	unsigned int GetLayoutThreads()const noexcept{return maxLayoutThreads;}
	double NextTabstopPos(Sci::Line,double,double)const noexcept;
	bool ClearTabstops(Sci::Line)noexcept;bool AddTabstop(Sci::Line,int);int GetNextTabstop(Sci::Line,int)const noexcept;
	void LinesAddedOrRemoved(Sci::Line,Sci::Line);
	void RefreshPixMaps(Surface *,const ViewStyle &);
	void CalculateSingles(const EditModel &,Surface *,const ViewStyle &,bool);
	std::shared_ptr<LineLayout> RetrieveLineLayout(Sci::Line,const EditModel &);
};
struct Scene {
	Trace trace;MockDocument document;EditModel model;ViewStyle style;Surface surface;std::unique_ptr<EditView> view;
	Scene():document(trace),model(trace,document),surface(trace){activeTrace=&trace;view=std::make_unique<EditView>();}
};
