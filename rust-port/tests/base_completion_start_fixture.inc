using namespace Scintilla;
using Scintilla::Internal::Point;using Scintilla::Internal::PRectangle;
using Scintilla::Internal::XYPOSITION;
constexpr int StyleDefault=static_cast<int>(StylesCommon::Default);
struct ListOptions {int fore,back,selected,selectedBack;AutoCompleteOption options;float scale;};
struct ScintillaBase;
struct AutoSurface {
	struct Measure{ScintillaBase *host;double Height(const int *font); } measure;
	explicit AutoSurface(ScintillaBase *);~AutoSurface();Measure *operator->(){return &measure;}
};
struct ScintillaBase {
	StartInput state;std::vector<StartEvent> events;int steps=0,listType,maxListWidth,xOffset=7,technology=4;
	std::string listStorage;
	void Read(int op,ptrdiff_t first=0,ptrdiff_t second=0,PRectangle rect=PRectangle(),std::string text={}){events.push_back({op,first,second,rect,std::move(text)});}
	void Action(int op,ptrdiff_t first=0,ptrdiff_t second=0,PRectangle rect=PRectangle(),std::string text={}){Read(op,first,second,rect,std::move(text));if(steps++==state.failure)throw std::runtime_error("completion start native failure");}
	struct View {
		struct Style {std::shared_ptr<int> font;double aveCharWidth;};ScintillaBase &host;std::vector<Style> styles;int autocStyle,lineHeight;
		int ElementColour(Element element){host.Read(1,static_cast<int>(element));return static_cast<int>(element)+5;}
	}vs;
	struct Window {ScintillaBase &host;PRectangle GetMonitorRect(Point point){host.Action(2,0,0,PRectangle(point.x,point.y));return host.state.monitor;}}wMain;
	enum{idAutoComplete=2};
	struct Selection{ScintillaBase &host;ptrdiff_t MainCaret(){host.Read(3);return host.state.caret;}}sel;
	struct ListBox {
		ScintillaBase &host;
		int CaretFromEdge(){host.Read(4);return host.state.edge;}
		void SetPositionRelative(PRectangle rectangle,Window *){host.Action(5,0,0,rectangle);if(host.state.mutate){host.vs.lineHeight=17;host.maxListWidth=4;}}
		void SetFont(const int *font){host.Action(6,*font);}
		void SetAverageCharWidth(int width){host.Action(7,width);}
		void SetDelegate(ScintillaBase *){host.Action(8);}
		PRectangle GetDesiredRect(){host.Action(9);return host.state.desired;}
	};
	struct Completion {
		ScintillaBase &host;ListBox box;ListBox *lb;bool chooseSingle,ignoreCase;AutoCompleteOption options=AutoCompleteOption::Normal;float imageScale=1.25f;int widthLBDefault=60,heightLBDefault=100;
		explicit Completion(ScintillaBase &host):host(host),box{host},lb(&box),chooseSingle(host.state.single),ignoreCase(host.state.insensitive){}
		char GetSeparator(){host.Read(10);return host.state.separator;}
		char GetTypesep(){host.Read(11);if(host.state.mutate&&!host.listStorage.empty())host.listStorage[0]='z';return host.state.typeSeparator;}
		void Start(Window &,int id,ptrdiff_t caret,Point point,ptrdiff_t entered,int lineHeight,bool unicode,int technology,const ListOptions &options){host.Action(12,entered,lineHeight,PRectangle(point.x,point.y,static_cast<double>(caret),options.scale),std::to_string(id)+":"+std::to_string(unicode)+":"+std::to_string(technology));}
		void SetList(const char *list){host.Action(13,0,0,PRectangle(),list);if(host.state.mutate)host.state.edge=5;}
		void Show(bool show){host.Action(14,show);}
		void Cancel(){host.Action(15);}
	}ac;
	struct Tip {ScintillaBase &host;void CallTipCancel(){host.Action(16);}}ct;
	struct Margin {ScintillaBase &host;bool Created(){host.Read(17);return host.state.margin;}}wMargin;
	explicit ScintillaBase(StartInput input,std::string text):state(input),listType(input.listType),maxListWidth(input.maxWidth),listStorage(std::move(text)),vs{*this,std::vector<View::Style>(40),input.style,input.lineHeight},wMain{*this},sel{*this},ac(*this),ct{*this},wMargin{*this}{for(int style=0;style<40;++style)vs.styles[style]={std::make_shared<int>(style),5.75+style%3};}
	void AutoCompleteInsert(ptrdiff_t first,ptrdiff_t remove,std::string_view text){Action(18,first,remove,PRectangle(),std::string(text));state.caret+=2;}
	void AutoCompleteNotifyCompleted(char ch,CompletionMethods method,ptrdiff_t first,const char *text){Action(19,first,ch,PRectangle(),std::to_string(static_cast<int>(method))+":"+text);}
	Point PointMainCaret(){Read(20);return state.caretPoint;}
	bool IsUnicodeMode(){Read(21);return state.unicode;}
	PRectangle GetClientRectangle(){Action(22);return state.client;}
	Point LocationFromPosition(ptrdiff_t position){Action(23,position);return state.location;}
	void HorizontalScrollTo(int position){Action(24,position);state.caretPoint=Point(30.5,90.75);}
	void Redraw(){Action(25);}
	Point GetVisibleOriginInMain(){Action(26);return Point(3.25,4.5);}
	void AutoCompleteMoveToCurrentWord(){Action(27);}
	void AutoCompleteStart(ptrdiff_t,const char *);
};
AutoSurface::AutoSurface(ScintillaBase *host):measure{host}{host->Action(28);if(host->state.mutate)host->vs.autocStyle=6;}
AutoSurface::~AutoSurface(){measure.host->Read(29,std::uncaught_exceptions());}
double AutoSurface::Measure::Height(const int *font){host->Action(30,*font);return 13.5;}
