using namespace Scintilla;
using Scintilla::Internal::Point;using Scintilla::Internal::ColourRGBA;
using uptr_t=uintptr_t;using sptr_t=ptrdiff_t;
constexpr int StyleCallTip=static_cast<int>(StylesCommon::CallTip);
struct ILexer5{};
struct Editor {
	DispatchInput input;std::vector<DispatchEvent> events;int steps=0;ptrdiff_t documentLength=71;
	explicit Editor(DispatchInput input):input(input){}
	void Action(int op,ptrdiff_t first=0,ptrdiff_t second=0,std::string text={}){events.push_back({op,first,second,std::move(text)});if(steps++==input.failure)throw std::runtime_error("dispatch native failure");}
	static const char *ConstCharPtrFromSPtr(sptr_t value){return reinterpret_cast<const char *>(value);}
	static const char *ConstCharPtrFromUPtr(uptr_t value){return reinterpret_cast<const char *>(value);}
	static char *CharPtrFromSPtr(sptr_t value){return reinterpret_cast<char *>(value);}
	static const unsigned char *ConstUCharPtrFromSPtr(sptr_t value){return reinterpret_cast<const unsigned char *>(value);}
	static void *PtrFromSPtr(sptr_t value){return reinterpret_cast<void *>(value);}
	static sptr_t SPtrFromUPtr(uptr_t value){return static_cast<sptr_t>(value);}
	static ptrdiff_t PositionFromUPtr(uptr_t value){return static_cast<ptrdiff_t>(value);}
	sptr_t StringResult(sptr_t,const char *text){Action(1,0,0,text?text:"<null>");return text?std::strlen(text):0;}
	sptr_t WndProc(Message message,uptr_t w,sptr_t l){Action(2,static_cast<int>(message),static_cast<ptrdiff_t>(w));return l;}
};
struct LexState {
	Editor &host;
#define STRING0(name,code) const char *name(){host.Action(code);return "value";}
#define STRING1(name,code,type) const char *name(type value){host.Action(code,static_cast<ptrdiff_t>(value));return "value";}
#define INTEGER0(name,code) int name(){host.Action(code);return 3;}
#define INTEGER1(name,code) int name(int value){host.Action(code,value);return value+2;}
	INTEGER0(GetIdentifier,10)
	void SetInstance(ILexer5 *value){host.Action(11,reinterpret_cast<ptrdiff_t>(value));}
	bool UseContainerLexing(){host.Action(12);return host.input.container;}
	void Colourise(ptrdiff_t start,ptrdiff_t end){host.Action(13,start,end);}
	void PropSet(const char *key,const char *value){host.Action(14,0,0,std::string(key)+":"+value);}
	const char *PropGet(const char *key){host.Action(15,0,0,key);return "value";}
	int PropGetInt(const char *key,int value){host.Action(16,value,0,key);return -3;}
	void SetWordList(int index,const char *text){host.Action(17,index,0,text);}
	STRING0(GetName,18)
	void *PrivateCall(int op,void *value){host.Action(19,op,reinterpret_cast<ptrdiff_t>(value));return reinterpret_cast<void *>(uintptr_t(123));}
	STRING0(PropertyNames,20)
	TypeProperty PropertyType(const char *name){host.Action(21,0,0,name);return TypeProperty::Boolean;}
	const char *DescribeProperty(const char *name){host.Action(22,0,0,name);return "description";}
	STRING0(DescribeWordListSets,23)
	LineEndType LineEndTypesSupported(){host.Action(24);return LineEndType::Default;}
	int AllocateSubStyles(int first,int second){host.Action(25,first,second);return first;}
	INTEGER1(SubStylesStart,26) INTEGER1(SubStylesLength,27) INTEGER1(StyleFromSubStyle,28) INTEGER1(PrimaryStyleFromStyle,29)
	void FreeSubStyles(){host.Action(30);}
	void SetIdentifiers(int style,const char *text){host.Action(31,style,0,text);}
	INTEGER0(DistanceToSecondaryStyles,32) STRING0(GetSubStyleBases,33) INTEGER0(NamedStyles,34)
	STRING1(NameOfStyle,35,int) STRING1(TagsOfStyle,36,int) STRING1(DescriptionOfStyle,37,int)
#undef STRING0
#undef STRING1
#undef INTEGER0
#undef INTEGER1
};
struct ScintillaBase:Editor {
	int listType=4,maxListWidth=7;MultiAutoComplete multiAutoCMode=MultiAutoComplete::Once;PopUp displayPopupMenu=PopUp::All;
	struct ListBox {
		ScintillaBase &host;int rows=6;
		void SetVisibleRows(int value){host.Action(40,value);rows=value;}
		int GetVisibleRows(){host.Action(41);return rows;}
		void RegisterImage(int id,const char *text){host.Action(42,id,0,text);}
		void RegisterRGBAImage(int id,int width,int height,const unsigned char *){host.Action(43,id,width,std::to_string(height));}
		void ClearRegisteredImages(){host.Action(44);}
	};
	struct Completion {
		ScintillaBase &host;ListBox box;ListBox *lb;bool cancelAtStartPos=false,chooseSingle=false,ignoreCase=false,autoHide=true,dropRestOfWord=false;
		CaseInsensitiveBehaviour ignoreCaseBehaviour=static_cast<CaseInsensitiveBehaviour>(0);Ordering autoSort=static_cast<Ordering>(0);AutoCompleteOption options=AutoCompleteOption::Normal;
		ptrdiff_t posStart=19;float imageScale=2.25f;char separator=' ',typesep='?';
		explicit Completion(ScintillaBase &host):host(host),box{host},lb(&box){}
		void Cancel(){host.Action(45);}
		bool Active(){host.Action(46);return host.input.active;}
		void SetSeparator(char value){host.Action(47,value);separator=value;}
		char GetSeparator(){host.Action(48);return separator;}
		void SetStopChars(const char *text){host.Action(49,0,0,text);}
		void Select(const char *text){host.Action(50,0,0,text);}
		void SetFillUpChars(const char *text){host.Action(51,0,0,text);}
		void SetTypesep(char value){host.Action(52,value);typesep=value;}
		char GetTypesep(){host.Action(53);return typesep;}
	}ac;
	struct Tip {
		ScintillaBase &host;bool inCallTipMode=true;ptrdiff_t posStartCallTip=12;ColourRGBA colourBG{1,2,3},colourUnSel{4,5,6},colourSel{7,8,9};
		void CallTipCancel(){host.Action(54);}
		void SetHighlight(uptr_t first,sptr_t last){host.Action(55,first,last);}
		void SetTabSize(int value){host.Action(56,value);}
		void SetPosition(bool value){host.Action(57,value);}
	}ct;
	struct View {struct Style{ColourRGBA fore{10,11,12},back{13,14,15};};int autocStyle=32;std::vector<Style>styles=std::vector<Style>(40);}vs;
	struct Size {double x=15,y=16;}sizeRGBAImage;
	struct Document {
		ScintillaBase &host;
		void ModifiedAt(ptrdiff_t first){host.Action(58,first);if(host.input.mutate){host.documentLength=93;host.input.container=!host.input.container;}}
		ptrdiff_t Length(){host.Action(59);return host.documentLength;}
	}document;Document *pdoc;LexState lexer;
	explicit ScintillaBase(DispatchInput input):Editor(input),ac(*this),ct{*this},document{*this},pdoc(&document),lexer{*this}{}
	void AutoCompleteStart(ptrdiff_t entered,const char *text){Action(60,entered,0,text);}
	void AutoCompleteCompleted(char ch,CompletionMethods method){Action(61,ch,static_cast<int>(method));}
	int AutoCompleteGetCurrent(){Action(62);return 5;}
	int AutoCompleteGetCurrentText(char *text){Action(63);if(text)std::strcpy(text,"current");return 7;}
	void InvalidateStyleRedraw(){Action(64);}
	Point LocationFromPosition(uptr_t position){Action(65,position);return Point(5,6);}
	void CallTipShow(Point point,const char *text){Action(66,static_cast<ptrdiff_t>(point.x),0,text);}
	LexState *DocumentLexState(){Action(67);return &lexer;}
	void NotifyStyleToNeeded(ptrdiff_t end){Action(68,end);}
	void Redraw(){Action(69);}
	sptr_t WndProc(Message,uptr_t,sptr_t);
	template<class...Values>static std::vector<uint64_t> Snapshot(Values...values){return {static_cast<uint64_t>(values)...};}
	std::vector<uint64_t> State()const {
		unsigned int scale;std::memcpy(&scale,&ac.imageScale,4);
		return Snapshot(listType,maxListWidth,multiAutoCMode,displayPopupMenu,ac.box.rows,ac.cancelAtStartPos,ac.chooseSingle,ac.ignoreCase,ac.autoHide,ac.dropRestOfWord,ac.ignoreCaseBehaviour,ac.autoSort,ac.options,scale,static_cast<unsigned char>(ac.separator),static_cast<unsigned char>(ac.typesep),ct.posStartCallTip,ct.colourBG.AsInteger(),ct.colourUnSel.AsInteger(),ct.colourSel.AsInteger(),vs.autocStyle,vs.styles[StyleCallTip].fore.AsInteger(),vs.styles[StyleCallTip].back.AsInteger());
	}
};
