using namespace Scintilla;
using Scintilla::Internal::Point;
struct ScintillaBase;
struct LexInterface {virtual ~LexInterface()=default;};
struct Document {
	ScintillaBase &host;std::unique_ptr<LexInterface> lexer;
	bool CanUndo()const;bool CanRedo()const;
	void DecorationSetCurrentIndicator(int);void DecorationFillRange(ptrdiff_t,int,ptrdiff_t);
	LexInterface *GetLexInterface();void SetLexInterface(std::unique_ptr<LexInterface>);
	ptrdiff_t GetEndStyled();ptrdiff_t LineStartPosition(ptrdiff_t);
};
struct LexState:LexInterface {
	Document *document;explicit LexState(Document *doc):document(doc){}
	bool UseContainerLexing();void Colourise(ptrdiff_t,ptrdiff_t);
};
struct Editor {
	ShellInput state;mutable std::vector<ShellEvent> events;int steps=0;
	explicit Editor(const ShellInput &input):state(input){}
	void Read(int op,ptrdiff_t a=0,ptrdiff_t b=0,std::string text={})const{events.push_back({op,a,b,std::move(text)});}
	void Action(int op,ptrdiff_t a=0,ptrdiff_t b=0,std::string text={}){Read(op,a,b,std::move(text));if(steps++==state.failure)throw std::runtime_error("native shell failure");}
	void CancelModes(){Action(100);}
	void ButtonDownWithModifiers(Point point,unsigned int time,KeyMod modifiers){Action(101,time,static_cast<int>(modifiers),std::to_string(point.x));}
	void RightButtonDownWithModifiers(Point point,unsigned int time,KeyMod modifiers){Action(102,time,static_cast<int>(modifiers),std::to_string(point.x));}
	void Finalise(){Action(103);}
	void NotifyStyleToNeeded(ptrdiff_t end){Action(104,end);}
};
struct SelectionRange {
	ptrdiff_t value=0;
	SelectionRange()=default;explicit SelectionRange(ptrdiff_t value):value(value){}
	struct PositionValue {ptrdiff_t value;ptrdiff_t Position()const{return value;}};
	PositionValue Start()const{return {value};}
};
struct ListBoxEvent {enum class EventType {selectionChange,doubleClick}event;};
struct ScintillaBase:Editor {
	enum {idCallTip=1,idAutoComplete=2,idcmdUndo=10,idcmdRedo=11,idcmdCut=12,idcmdCopy=13,idcmdPaste=14,idcmdDelete=15,idcmdSelectAll=16};
	PopUp displayPopupMenu;int listType=2,wMain=7;
	struct Selection {
		ScintillaBase &host;std::vector<SelectionRange> ranges;
		size_t Count()const{host.Read(1);return ranges.size();}
		SelectionRange &Range(size_t index){return ranges[index];}
		bool Empty()const{host.Read(2);return host.state.empty;}
	}sel;
	struct Completion {
		ScintillaBase &host;ptrdiff_t posStart=9,startLen=3;
		int GetSelection(){host.Read(3);return host.state.item;}
		std::string GetValue(int item){host.Action(4,item);if(host.state.mutate){posStart=15;startLen=8;host.listType=7;}return "item";}
	}ac;
	struct Tip {ScintillaBase &host;void CallTipCancel(){host.Action(5);}}ct;
	struct Popup {
		ScintillaBase &host;
		void CreatePopUp(){host.Action(6);if(host.state.mutate)host.state.readonly=!host.state.readonly;}
		void Show(Point point,int window){host.Action(7,window,0,std::to_string(point.x));}
		void Destroy(){host.Action(8);}
	}popup;
	Document document;Document *pdoc;
	explicit ScintillaBase(const ShellInput &input):Editor(input),displayPopupMenu(static_cast<PopUp>(input.mode)),sel{*this,{}},ac{*this},ct{*this},popup{*this},document{*this,{}},pdoc(&document){for(int index=0;index<input.ranges;++index)sel.ranges.emplace_back(index*4-1);if(input.lexer)document.lexer=std::make_unique<LexState>(&document);}
	ptrdiff_t WndProc(Message message,uintptr_t,ptrdiff_t){Action(9,static_cast<int>(message));if(message==Message::GetReadOnly)return state.readonly;if(message==Message::CanPaste)return state.paste;return 27;}
	void AutoCompleteCancel(){Action(10);}
	void AutoCompleteCompleted(char ch,CompletionMethods method){Action(11,ch,static_cast<int>(method));}
	void NotifyParent(NotificationData event){Action(12,event.position,event.lParam,std::to_string(static_cast<int>(event.nmhdr.code))+":"+std::to_string(event.listType)+":"+(event.text?event.text:""));}
	bool PointInSelMargin(Point point)const{Read(13,static_cast<ptrdiff_t>(point.x));return state.margin;}
	void AddToPopUp(const char *text,int command=0,bool enabled=true){Action(14,command,enabled,text);if(state.mutate)state.empty=!state.empty;}
	void Command(int);void ListNotify(ListBoxEvent *);void MoveImeCarets(ptrdiff_t)noexcept;
	void DrawImeIndicator(int,ptrdiff_t);bool ShouldDisplayPopup(Point)const;void ContextMenu(Point);
	void CancelModes();void ButtonDownWithModifiers(Point,unsigned int,KeyMod);void RightButtonDownWithModifiers(Point,unsigned int,KeyMod);
	void Finalise();void AutoCompleteSelection();void NotifyStyleToNeeded(ptrdiff_t);LexState *DocumentLexState();
};
bool Document::CanUndo()const{host.Read(15);return host.state.undo;}
bool Document::CanRedo()const{host.Read(16);return host.state.redo;}
void Document::DecorationSetCurrentIndicator(int indicator){host.Action(17,indicator);}
void Document::DecorationFillRange(ptrdiff_t position,int value,ptrdiff_t length){host.Action(18,position,length,std::to_string(value));if(host.state.mutate&&!host.state.grew){host.state.grew=true;host.sel.ranges.emplace_back(77);}}
LexInterface *Document::GetLexInterface(){host.Read(19);return lexer.get();}
void Document::SetLexInterface(std::unique_ptr<LexInterface> incoming){host.Action(20);lexer=std::move(incoming);}
ptrdiff_t Document::GetEndStyled(){host.Read(21);return 37;}
ptrdiff_t Document::LineStartPosition(ptrdiff_t position){host.Read(22,position);return 32;}
bool LexState::UseContainerLexing(){document->host.Read(23);return document->host.state.container;}
void LexState::Colourise(ptrdiff_t start,ptrdiff_t end){document->host.Action(24,start,end);}
