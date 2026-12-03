using namespace Scintilla;
struct Editor {
	BaseInput state;
	std::array<BaseEvent, 512> trace{};
	size_t used=0;
	int actionCount=0;
	explicit Editor(const BaseInput &input) : state(input) {}
	void Read(int op, ptrdiff_t first=0, ptrdiff_t second=0) { trace[used++]={op,first,second}; }
	void Action(int op, ptrdiff_t first=0, ptrdiff_t second=0) {
		Read(op,first,second);
		if (actionCount++==state.failure) throw std::runtime_error("injected base action");
	}
	int KeyCommand(Message message) { Action(100,static_cast<int>(message)); return 19; }
	void InsertCharacter(std::string_view text, CharacterSource source) {
		Action(101,text.empty() ? -1 : static_cast<unsigned char>(text.front()),static_cast<int>(source));
		if(state.deactivateOnInsert) state.active=false;
		if(state.activateOnInsert) state.active=true;
	}
};
struct ScintillaBase : Editor {
	struct List {
		ScintillaBase &host;
		int GetVisibleRows() { host.Read(2); return host.state.rows; }
	};
	struct Completion {
		ScintillaBase &host; List list; List *lb;
		ptrdiff_t &posStart, &startLen;
		bool &cancelAtStartPos;
		AutoCompleteOption options;
		explicit Completion(ScintillaBase &host) : host(host),list{host},lb(&list),posStart(host.state.start),startLen(host.state.entered),cancelAtStartPos(host.state.cancelAtStart),options(host.state.selectFirst ? AutoCompleteOption::SelectFirstItem : AutoCompleteOption::Normal) {}
		bool Active() { host.Read(1); return host.state.active; }
		bool IsFillUpChar(char ch) { host.Read(3,static_cast<unsigned char>(ch)); return host.state.fill; }
		bool IsStopChar(char ch) { host.Read(4,static_cast<unsigned char>(ch)); return host.state.stop; }
		void Cancel() { host.Action(5); host.state.active=false; }
		void Select(const char *text) { host.Action(6, std::strlen(text)); }
	} ac;
	struct Tip {
		ScintillaBase &host; bool &inCallTipMode; ptrdiff_t &posStartCallTip;
		explicit Tip(ScintillaBase &host) : host(host),inCallTipMode(host.state.tip),posStartCallTip(host.state.tipStart) {}
		void CallTipCancel() { host.Action(7); host.state.tip=false; }
	} ct;
	struct Selection {
		ScintillaBase &host;
		ptrdiff_t MainCaret() { host.Read(8); return host.state.caret; }
	} sel;
	explicit ScintillaBase(const BaseInput &input) : Editor(input),ac(*this),ct(*this),sel{*this} {}
	void AutoCompleteMove(int delta) { Action(9,delta); }
	void DelCharBack(bool line) { Action(10,line); --state.caret; }
	void EnsureCaretVisible() { Action(11); }
	void AutoCompleteCompleted(char ch, CompletionMethods method) {
		Action(12,static_cast<unsigned char>(ch),static_cast<int>(method));
		if (state.completeDeactivates) state.active=false;
	}
	void NotifyParent(NotificationData notification) {
		Action(13,static_cast<int>(notification.nmhdr.code),notification.listType);
		if(state.activateOnNotify) state.active=true;
		if(state.toggleTipOnNotify) state.tip=!state.tip;
	}
	std::string RangeText(ptrdiff_t start, ptrdiff_t end) { Action(14,start,end); return "completion"; }
	int KeyCommand(Message);
	void InsertCharacter(std::string_view,CharacterSource);
	void AutoCompleteCancel();
	void AutoCompleteCharacterAdded(char);
	void AutoCompleteCharacterDeleted();
	void AutoCompleteMoveToCurrentWord();
};
