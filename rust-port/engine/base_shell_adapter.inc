namespace {
using NotexBaseShellCallback=bool (*)(void *,unsigned int,ptrdiff_t,ptrdiff_t,ptrdiff_t *) noexcept;
extern "C" ptrdiff_t notex_base_shell(void *,NotexBaseShellCallback,unsigned int,ptrdiff_t,ptrdiff_t) noexcept;
template<class Function>
ptrdiff_t RunNotexBaseShell(Function &function,unsigned int kind,ptrdiff_t first=0,ptrdiff_t second=0){
	struct Context{Function &function;std::exception_ptr error;}context{function,{}};
	const auto callback=+[](void *opaque,unsigned int op,ptrdiff_t first,ptrdiff_t second,ptrdiff_t *result) noexcept {
		auto &context=*static_cast<Context *>(opaque);
		try{*result=context.function(op,first,second);return true;}catch(...){context.error=std::current_exception();return false;}
	};
	const auto result=notex_base_shell(&context,callback,kind,first,second);
	if(context.error)std::rethrow_exception(context.error);return result;
}
}
void ScintillaBase::Command(int command){
	static_assert(idcmdUndo==10&&idcmdRedo==11&&idcmdCut==12&&idcmdCopy==13&&idcmdPaste==14&&idcmdDelete==15&&idcmdSelectAll==16);
	auto native=[&](unsigned int,ptrdiff_t message,ptrdiff_t)->ptrdiff_t{return WndProc(static_cast<Message>(message),0,0);};RunNotexBaseShell(native,0,command);
}
void ScintillaBase::ListNotify(ListBoxEvent *event){
	static_assert(static_cast<int>(ListBoxEvent::EventType::selectionChange)==0&&static_cast<int>(ListBoxEvent::EventType::doubleClick)==1);
	auto native=[&](unsigned int op,ptrdiff_t,ptrdiff_t)->ptrdiff_t{switch(op){case 0:AutoCompleteSelection();break;case 1:AutoCompleteCompleted(0,CompletionMethods::DoubleClick);break;}return 0;};RunNotexBaseShell(native,1,static_cast<int>(event->event));
}
void ScintillaBase::MoveImeCarets(Sci::Position offset) noexcept {
	auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t second)->ptrdiff_t{switch(op){case 0:return sel.Count();case 1:return sel.Range(first).Start().Position();case 2:sel.Range(first)=SelectionRange(second);break;}return 0;};RunNotexBaseShell(native,2,offset);
}
void ScintillaBase::DrawImeIndicator(int indicator,Sci::Position length){
	auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t second)->ptrdiff_t{
		switch(op){case 0:return static_cast<int>(IndicatorNumbers::Container);case 1:return static_cast<int>(IndicatorNumbers::Max);case 2:pdoc->DecorationSetCurrentIndicator(static_cast<int>(first));break;case 3:return sel.Count();case 4:return sel.Range(first).Start().Position();case 5:pdoc->DecorationFillRange(first,1,second);break;}return 0;
	};RunNotexBaseShell(native,3,indicator,length);
}
bool ScintillaBase::ShouldDisplayPopup(Point point)const{
	static_assert(static_cast<int>(PopUp::Never)==0&&static_cast<int>(PopUp::All)==1&&static_cast<int>(PopUp::Text)==2);
	auto native=[&](unsigned int op,ptrdiff_t,ptrdiff_t)->ptrdiff_t{switch(op){case 0:return static_cast<int>(displayPopupMenu);case 1:return PointInSelMargin(point);}return 0;};return RunNotexBaseShell(native,4)!=0;
}
void ScintillaBase::ContextMenu(Point point){
	struct Item{const char *label;int command;};
	static constexpr Item items[]{{"Undo",idcmdUndo},{"Redo",idcmdRedo},{"",0},{"Cut",idcmdCut},{"Copy",idcmdCopy},{"Paste",idcmdPaste},{"Delete",idcmdDelete},{"Select All",idcmdSelectAll}};
	auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t second)->ptrdiff_t{
		switch(op){case 0:return static_cast<int>(displayPopupMenu);case 1:return WndProc(Message::GetReadOnly,0,0);case 2:popup.CreatePopUp();break;case 3:return pdoc->CanUndo();case 4:return pdoc->CanRedo();case 5:return sel.Empty();case 6:AddToPopUp(items[first].label,items[first].command,second!=0);break;case 7:return WndProc(Message::CanPaste,0,0);case 8:popup.Show(point,wMain);break;}return 0;
	};RunNotexBaseShell(native,5);
}
void ScintillaBase::CancelModes(){
	auto native=[&](unsigned int op,ptrdiff_t,ptrdiff_t)->ptrdiff_t{switch(op){case 0:AutoCompleteCancel();break;case 1:ct.CallTipCancel();break;case 2:Editor::CancelModes();break;}return 0;};RunNotexBaseShell(native,6);
}
void ScintillaBase::ButtonDownWithModifiers(Point point,unsigned int time,KeyMod modifiers){
	auto native=[&](unsigned int op,ptrdiff_t,ptrdiff_t)->ptrdiff_t{switch(op){case 0:CancelModes();break;case 1:Editor::ButtonDownWithModifiers(point,time,modifiers);break;}return 0;};RunNotexBaseShell(native,7);
}
void ScintillaBase::RightButtonDownWithModifiers(Point point,unsigned int time,KeyMod modifiers){
	auto native=[&](unsigned int op,ptrdiff_t,ptrdiff_t)->ptrdiff_t{switch(op){case 0:CancelModes();break;case 1:Editor::RightButtonDownWithModifiers(point,time,modifiers);break;}return 0;};RunNotexBaseShell(native,8);
}
void ScintillaBase::Finalise(){
	auto native=[&](unsigned int op,ptrdiff_t,ptrdiff_t)->ptrdiff_t{switch(op){case 0:Editor::Finalise();break;case 1:popup.Destroy();break;}return 0;};RunNotexBaseShell(native,9);
}
void ScintillaBase::AutoCompleteSelection(){
	std::string selected;
	auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t{
		switch(op){case 0:return ac.GetSelection();case 1:selected=ac.GetValue(static_cast<int>(first));break;case 2:return ac.posStart;case 3:return ac.startLen;
		case 4:{NotificationData event{};event.nmhdr.code=Notification::AutoCSelectionChange;event.message=static_cast<Message>(0);event.wParam=listType;event.listType=listType;event.position=first;event.lParam=first;event.text=selected.c_str();NotifyParent(event);break;}}
		return 0;
	};RunNotexBaseShell(native,10);
}
void ScintillaBase::NotifyStyleToNeeded(Sci::Position end){
	auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t second)->ptrdiff_t{switch(op){case 0:return DocumentLexState()->UseContainerLexing();case 1:return pdoc->LineStartPosition(pdoc->GetEndStyled());case 2:DocumentLexState()->Colourise(first,second);break;case 3:Editor::NotifyStyleToNeeded(first);break;}return 0;};RunNotexBaseShell(native,11,end);
}
LexState *ScintillaBase::DocumentLexState(){
	auto native=[&](unsigned int op,ptrdiff_t,ptrdiff_t)->ptrdiff_t{switch(op){case 0:return pdoc->GetLexInterface()!=nullptr;case 1:pdoc->SetLexInterface(std::make_unique<LexState>(pdoc));break;case 2:return reinterpret_cast<ptrdiff_t>(dynamic_cast<LexState *>(pdoc->GetLexInterface()));}return 0;};return reinterpret_cast<LexState *>(RunNotexBaseShell(native,12));
}
