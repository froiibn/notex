using namespace Scintilla;
using Scintilla::Internal::Point;
using Scintilla::Internal::PRectangle;
constexpr int StyleDefault=static_cast<int>(StylesCommon::Default);
constexpr int StyleCallTip=static_cast<int>(StylesCommon::CallTip);
struct ScintillaBase;
struct AutoSurface {
	ScintillaBase *host;explicit AutoSurface(ScintillaBase *);~AutoSurface();
	operator int()const{return 51;}
};
struct Style {int fore,back,font;};
struct ScintillaBase {
	TipInput state;std::vector<TipEvent> events;int steps=0,uses=0,wMain=8;
	struct View {std::vector<Style> styles;int lineHeight;}vs;
	void Read(int op,double first=0,double second=0,PRectangle rect=PRectangle()){events.push_back({op,first,second,rect});}
	void Action(int op,double first=0,double second=0,PRectangle rect=PRectangle()){Read(op,first,second,rect);if(steps++==state.failure)throw std::runtime_error("tip native failure");}
	struct Completion {ScintillaBase &host;void Cancel(){host.Action(1);}}ac;
	struct TipWindow {
		ScintillaBase &host;
		void SetPositionRelative(PRectangle rect,int *window){host.Action(2,*window,0,rect);}
		void Show(){host.Action(3);}
		void InvalidateAll(){host.Action(4);}
	};
	struct Tip {
		ScintillaBase &host;TipWindow wCallTip;
		bool UseStyleCallTip(){host.Read(5);return host.state.flip?((host.uses++%2)?!host.state.styled:host.state.styled):host.state.styled;}
		void SetForeBack(int fore,int back){host.Action(6,fore,back);}
		PRectangle CallTipStart(ptrdiff_t caret,Point point,int height,const char *definition,int page,int surface,int font){host.Action(7,caret,height,PRectangle(point.x,point.y,static_cast<double>(page),static_cast<double>(font+surface)));host.Read(8,std::strlen(definition));return host.state.popup;}
	}ct;
	struct Margin {ScintillaBase &host;bool Created(){host.Read(9);return host.state.margin;}}wMargin;
	struct Selection {ScintillaBase &host;ptrdiff_t MainCaret(){host.Read(10);return 13;}}sel;
	explicit ScintillaBase(TipInput input):state(input),vs{std::vector<Style>(40),input.lineHeight},ac{*this},ct{*this,{*this}},wMargin{*this},sel{*this}{for(int index=0;index<40;++index)vs.styles[index]={index,index+100,index+200};}
	Point GetVisibleOriginInMain(){Action(11);return Point(7.25,-4.5);}
	int CodePage(){Read(12);return 65001;}
	PRectangle GetClientRectangle(){Action(13);if(state.flip)vs.lineHeight=19;return state.client;}
	void CreateCallTipWindow(PRectangle rect){Action(14,0,0,rect);}
	void CallTipShow(Point,const char *);
};
AutoSurface::AutoSurface(ScintillaBase *host):host(host){host->Action(15);}
AutoSurface::~AutoSurface(){host->Read(16,std::uncaught_exceptions());}
