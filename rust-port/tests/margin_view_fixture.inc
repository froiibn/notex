using namespace Scintilla;
using Scintilla::Internal::ColourRGBA;
using Scintilla::Internal::ColourOptional;
using Scintilla::Internal::Point;
using Scintilla::Internal::PRectangle;
using Scintilla::Internal::XYPOSITION;
using Scintilla::Internal::white;
using Scintilla::Internal::black;
constexpr int StyleDefault=32,StyleLineNumber=33;
struct Event {
	int operation=0,id=0;
	ptrdiff_t first=0,second=0;
	PRectangle rectangle{};
	double real=0;
	std::string text{};
	bool operator==(const Event &other) const {return operation==other.operation&&id==other.id&&first==other.first&&second==other.second&&rectangle==other.rectangle&&real==other.real&&text==other.text;}
};
struct Trace {
	std::vector<Event> events;
	int nextSurface=1,drawSteps=0,failDraw=-1;
	void Add(Event value,bool draw=false) {events.push_back(std::move(value));if(draw&&drawSteps++==failDraw)throw std::runtime_error("surface");}
};
class Font {};
class Surface {
public:
	Trace *trace;
	int id;
	Surface(Trace &trace_,int id_=0):trace(&trace_),id(id_){}
	virtual ~Surface(){trace->Add(Event{99,id});}
	std::unique_ptr<Surface> AllocatePixMap(int width,int height) {trace->Add(Event{1,id,width,height},true);return std::make_unique<Surface>(*trace,trace->nextSurface++);}
	void FillRectangle(PRectangle area,ColourRGBA colour) {Event event{2,id,colour.AsInteger()};event.rectangle=area;trace->Add(std::move(event),true);}
	void FillRectangle(PRectangle area,Surface &pattern) {Event event{3,id,pattern.id};event.rectangle=area;trace->Add(std::move(event),true);}
	void FlushDrawing(){trace->Add(Event{4,id},true);}
	double WidthText(const Font *,std::string_view text) {Event event{5,id};event.text=std::string(text);trace->Add(std::move(event),true);return text.size()*7.25;}
};
struct Style {ColourRGBA fore=black,back=white;std::shared_ptr<Font> font=std::make_shared<Font>();double aveCharWidth=7.25;};
class MarginStyle {
public:
	MarginType style=MarginType::Symbol;
	ColourRGBA back=white;
	int width=0,mask=0;
	MarginStyle()=default;
	MarginStyle(MarginType style_,int width_,int mask_):style(style_),width(width_),mask(mask_){}
	bool ShowsFolding() const noexcept {return (mask&MaskFolders)!=0;}
};
class LineMarker {
public:
	enum class FoldPart {undefined,head,body,tail,headWithTail};
	MarkerSymbol markType=MarkerSymbol::Circle;
	int identity=0;
	void Draw(Surface *surface,const PRectangle &area,const Font *,FoldPart part,MarginType style) const {
		Event event{6,surface->id,identity,static_cast<int>(part)};event.rectangle=area;event.real=static_cast<int>(style);surface->trace->Add(std::move(event),true);
	}
};
struct ViewStyle {
	std::vector<Style> styles=std::vector<Style>(64);
	std::vector<LineMarker> markers=std::vector<LineMarker>(32);
	std::vector<MarginStyle> ms;
	struct {WrapVisualFlag visualFlags=WrapVisualFlag::Margin;}wrap;
	int lineHeight=12,maskDrawWrapped=3,marginNumberPadding=3,marginStyleOffset=0;
	double maxAscent=9.5;
	ColourRGBA selbar=ColourRGBA(0x112233),selbarlight=white;
	ColourOptional foldmarginColour,foldmarginHighlightColour;
	bool validMargin=true;
	Trace *trace=nullptr;
};
#include HIGHLIGHT_FIXTURE_FILE
struct StyledText {
	size_t length;const char *text;bool multipleStyles;size_t style;const unsigned char *styles;
	StyledText(size_t length_,const char *text_,bool multipleStyles_,int style_,const unsigned char *styles_) noexcept:length(length_),text(text_),multipleStyles(multipleStyles_),style(style_),styles(styles_){}
	size_t StyleAt(size_t index) const noexcept {return multipleStyles?styles[index]:style;}
};
struct MockDocument {
	Trace *trace;
	std::vector<int> levels,marks,states,annotations;
	std::vector<std::string> texts;
	std::vector<unsigned char> textStyles;
	bool absentText=false,multipleStyles=false;
	explicit MockDocument(Trace &trace_):trace(&trace_){}
	int At(const std::vector<int> &values,ptrdiff_t line,int defaultValue=0)const {return line>=0&&static_cast<size_t>(line)<values.size()?values[line]:defaultValue;}
	FoldLevel GetFoldLevel(Sci::Line line)const {trace->Add(Event{20,0,line});return static_cast<FoldLevel>(At(levels,line,0x400));}
	int GetLineState(Sci::Line line)const {trace->Add(Event{21,0,line});return At(states,line);}
	StyledText MarginStyledText(Sci::Line line)const {trace->Add(Event{22,0,line});if(absentText||line<0||static_cast<size_t>(line)>=texts.size())return {0,nullptr,false,2,nullptr};return {texts[line].size(),texts[line].c_str(),multipleStyles,2,textStyles.data()};}
	int AnnotationLines(Sci::Line line)const {trace->Add(Event{23,0,line});return At(annotations,line);}
	Sci::Line SciLineFromPosition(Sci::Position position)const {trace->Add(Event{24,0,position});return position/8;}
	void GetHighlightDelimiters(HighlightDelimiter &highlight,Sci::Line line,Sci::Line last)const {trace->Add(Event{25,0,line,last});highlight.Set(1,4,0,5);}
};
struct MockContraction {
	Trace *trace;
	std::vector<Sci::Line> rows;
	std::vector<bool> expanded;
	explicit MockContraction(Trace &trace_):trace(&trace_){}
	Sci::Line DocFromDisplay(Sci::Line display)const {trace->Add(Event{30,0,display});if(display<0)return -1;if(static_cast<size_t>(display)>=rows.size())return rows.empty()?0:rows.back()+1;return rows[display];}
	Sci::Line LinesDisplayed()const noexcept {trace->Add(Event{31});return rows.size();}
	Sci::Line DisplayFromDoc(Sci::Line line)const {trace->Add(Event{32,0,line});const auto found=std::find(rows.begin(),rows.end(),line);return found==rows.end()?rows.size():found-rows.begin();}
	Sci::Line DisplayLastFromDoc(Sci::Line line)const {trace->Add(Event{33,0,line});const auto found=std::find(rows.rbegin(),rows.rend(),line);return found==rows.rend()?rows.size():rows.rend()-found-1;}
	bool GetExpanded(Sci::Line line)const noexcept {trace->Add(Event{34,0,line});return line>=0&&static_cast<size_t>(line)<expanded.size()?expanded[line]:true;}
	bool GetVisible(Sci::Line line)const noexcept {trace->Add(Event{35,0,line});return std::find(rows.begin(),rows.end(),line)!=rows.end();}
};
struct MockSelection {Sci::Position caret=17;Sci::Position MainCaret()const noexcept{return caret;}};
struct EditModel {
	Trace *trace;
	MockDocument *pdoc;
	std::unique_ptr<MockContraction> pcs;
	FoldFlag foldFlags=FoldFlag::None;
	MockSelection sel;
	Sci::Line top=0;
	Point origin{0,0.5};
	EditModel(Trace &trace_,MockDocument &document):trace(&trace_),pdoc(&document),pcs(std::make_unique<MockContraction>(trace_)){}
	Point GetVisibleOriginInMain()const {trace->Add(Event{40});return origin;}
	Sci::Line TopLineOfMain()const noexcept {trace->Add(Event{41});return top;}
	Sci::Line LinesOnScreen()const noexcept {trace->Add(Event{42});return 6;}
	int GetMark(Sci::Line line)const {trace->Add(Event{43,0,line});return pdoc->At(pdoc->marks,line);}
};
enum class DrawPhase {all=0x1ff};
bool ValidStyledText(const ViewStyle &view,size_t offset,const StyledText &text)noexcept {view.trace->Add(Event{50,0,static_cast<ptrdiff_t>(offset),static_cast<ptrdiff_t>(text.length)});return view.validMargin;}
int WidestLineWidth(Surface *surface,const ViewStyle &view,int offset,const StyledText &text) {surface->trace->Add(Event{51,0,offset});return static_cast<int>(surface->WidthText(view.styles[text.StyleAt(0)+offset].font.get(),{text.text,text.length}));}
void DrawTextNoClipPhase(Surface *surface,PRectangle area,const Style &,double baseline,std::string_view text,DrawPhase) {Event event{52,surface->id};event.rectangle=area;event.real=baseline;event.text=std::string(text);surface->trace->Add(std::move(event),true);}
void DrawStyledText(Surface *surface,const ViewStyle &,int offset,PRectangle area,const StyledText &text,size_t start,size_t length,DrawPhase) {Event event{53,surface->id,offset,static_cast<ptrdiff_t>(length)};event.rectangle=area;event.text=std::string(text.text+start,length);surface->trace->Add(std::move(event),true);}
#include "notex_margin_view_fixture_class.inc"
void DrawWrapMarker(Surface *surface,PRectangle area,bool end,ColourRGBA colour) {Event event{54,surface->id,end,colour.AsInteger()};event.rectangle=area;surface->trace->Add(std::move(event),true);}
void CustomWrap(Surface *surface,PRectangle area,bool end,ColourRGBA colour) {Event event{55,surface->id,end,colour.AsInteger()};event.rectangle=area;surface->trace->Add(std::move(event),true);}
MarginView::MarginView()noexcept {wrapMarkerPaddingRight=3;customDrawWrapMarker=nullptr;}
void MarginView::DropGraphics()noexcept {pixmapSelMargin.reset();pixmapSelPattern.reset();pixmapSelPatternOffset1.reset();}
struct Scene {
	Trace trace;
	MockDocument document;
	EditModel model;
	ViewStyle view;
	Surface surface;
	MarginView margin;
	Scene():document(trace),model(trace,document),surface(trace) {
		view.trace=&trace;
		document.levels={0x2400,0x401,0x1401,0x1401,0x400,0x2401,0x402,0x1401,0x400};
		document.marks={3,1,5,2,3,1,7,2,0};
		document.states={-1,0x1234,std::numeric_limits<int>::min(),0,123,4,6,7,8};
		document.annotations={0,1,0,2,0,1,0,0,0};
		document.texts={"zero","one\nsecond","two","three","four","five","six","seven","eight"};
		document.textStyles.assign(64,3);
		model.pcs->rows={0,0,1,1,1,2,3,3,3,4,5,5,6,7,8};
		model.pcs->expanded={true,false,true,true,true,false,true,true,true};
		view.ms={{MarginType::Number,35,0},{MarginType::Symbol,14,-1},{MarginType::Text,45,7},{MarginType::RText,30,7},{MarginType::Colour,0,0}};
		for(size_t index=0;index<view.markers.size();++index){view.markers[index].identity=index;view.markers[index].markType=index<3?MarkerSymbol::Bar:MarkerSymbol::Circle;}
		view.markers[25].markType=MarkerSymbol::Empty;view.markers[26].markType=MarkerSymbol::Empty;
		margin.highlightDelimiter.SetEnabled(true);margin.highlightDelimiter.Set(1,4,0,5);
	}
};
