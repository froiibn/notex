using namespace Scintilla;
struct SelectionPosition {
	ptrdiff_t byte=0,space=0;
	ptrdiff_t Position() const {return byte;}
};
struct SelectionRange {
	ptrdiff_t byte=0,space=0;
	bool protectedRange=false;
	SelectionRange()=default;
	explicit SelectionRange(ptrdiff_t byte):byte(byte){}
	SelectionPosition Start() const {return {byte,space};}
	void ClearVirtualSpace(){space=0;}
	bool operator==(const SelectionRange &other)const{return byte==other.byte&&space==other.space&&protectedRange==other.protectedRange;}
};
struct ScintillaBase {
	ExtraInput state;
	std::array<ExtraEvent,512> events{};
	mutable size_t used=0;
	int steps=0,listType=0;
	bool grew=false;
	MultiAutoComplete multiAutoCMode;
	void Read(int operation,ptrdiff_t a=0,ptrdiff_t b=0,ptrdiff_t c=0) const {const_cast<ScintillaBase *>(this)->events[used++]={operation,a,b,c};}
	void Action(int operation,ptrdiff_t a=0,ptrdiff_t b=0,ptrdiff_t c=0){Read(operation,a,b,c);if(steps++==state.failure)throw std::runtime_error("completion native failure");}
	struct Completion {
		ScintillaBase &host;
		ptrdiff_t posStart=0,startLen=0;
		bool dropRestOfWord=false;
		bool Active()const{host.Read(1);return host.state.active;}
		int GetSelection()const{host.Read(2);return host.state.item;}
		std::string GetValue(int item)const{host.Action(3,item);return "selection";}
		void Show(bool show){host.Action(4,show);if(host.state.deactivateOnShow)host.state.active=false;}
		void Cancel(){host.Action(5);host.state.active=false;if(host.state.changeTypeOnCancel)host.listType=host.state.nextType;}
	} ac;
	struct Selection {
		ScintillaBase &host;
		std::vector<SelectionRange> ranges;
		size_t Count()const{host.Read(6);return ranges.size();}
		SelectionRange &Range(size_t index){return ranges[index];}
		ptrdiff_t MainCaret()const{host.Read(7);return host.state.caret;}
	} sel;
	struct Document {
		ScintillaBase &host;
		void DeleteChars(ptrdiff_t position,ptrdiff_t length){host.Action(8,position,length);}
		ptrdiff_t InsertString(ptrdiff_t position,std::string_view text){
			host.Action(9,position,text.size());
			if(host.state.growRanges&&!host.grew){host.grew=true;host.sel.ranges.push_back(SelectionRange(20));}
			return host.state.inserted;
		}
		ptrdiff_t ExtendWordSelect(ptrdiff_t end,int direction,bool spaces){host.Action(10,end,direction,spaces);return end+host.state.wordExtra;}
	} document;
	Document *pdoc;
	explicit ScintillaBase(const ExtraInput &input):state(input),listType(input.listType),multiAutoCMode(input.each?MultiAutoComplete::Each:MultiAutoComplete::Once),ac{*this,input.start,input.entered,input.drop},sel{*this,{}},document{*this},pdoc(&document){
		for(int index=0;index<input.ranges;++index){SelectionRange range(index*6-2);range.space=index%3;range.protectedRange=input.protectedRange&&index%2==0;sel.ranges.push_back(range);}
	}
	bool RangeContainsProtected(const SelectionRange &range){Read(11,range.byte);return range.protectedRange;}
	SelectionPosition RealizeVirtualSpace(SelectionPosition position){Action(12,position.byte,position.space);return {position.byte+position.space,0};}
	void SetEmptySelection(ptrdiff_t position){Action(13,position);state.caret=position;}
	void AutoCompleteCancel(){Action(14);state.active=false;}
	void NotifyParent(NotificationData notification){
		Action(15,static_cast<int>(notification.nmhdr.code),notification.position,notification.listType);
		if(state.deactivateOnNotify)state.active=false;
		if(state.changeTypeOnNotify)listType=state.nextType;
		if(state.changeStartOnNotify){ac.posStart+=100;ac.startLen+=10;}
	}
	void SetLastXChosen(){Action(16);}
	void AutoCompleteNotifyCompleted(char ch,CompletionMethods method,ptrdiff_t position,const char *text){Action(17,position,static_cast<int>(method),std::strlen(text));}
	void AutoCompleteInsert(ptrdiff_t,ptrdiff_t,std::string_view);
	void AutoCompleteCompleted(char,CompletionMethods);
	int AutoCompleteGetCurrentText(char *)const;
	int AutoCompleteGetCurrent()const;
};
struct UndoGroup {
	ScintillaBase::Document *document;
	explicit UndoGroup(ScintillaBase::Document *document):document(document){document->host.Action(18);}
	~UndoGroup(){document->host.Read(19);}
};
