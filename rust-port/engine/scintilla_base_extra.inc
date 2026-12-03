namespace {
using NotexBaseCallback = bool (*)(void *, unsigned int, ptrdiff_t, ptrdiff_t, ptrdiff_t *) noexcept;
extern "C" ptrdiff_t notex_scintilla_base_extra_policy(void *, NotexBaseCallback, unsigned int, ptrdiff_t) noexcept;
template<class Function>
ptrdiff_t RunNotexBaseExtraPolicy(Function &function, unsigned int kind, ptrdiff_t parameter = 0) {
	struct Context { Function &function; std::exception_ptr error; } context{function, {}};
	const auto callback = +[](void *opaque, unsigned int operation, ptrdiff_t first, ptrdiff_t second, ptrdiff_t *result) noexcept {
		auto &context = *static_cast<Context *>(opaque);
		try { *result = context.function(operation, first, second); return true; }
		catch (...) { context.error = std::current_exception(); return false; }
	};
	const auto result = notex_scintilla_base_extra_policy(&context, callback, kind, parameter);
	if (context.error) std::rethrow_exception(context.error);
	return result;
}
}

void ScintillaBase::AutoCompleteInsert(Sci::Position start, Sci::Position remove, std::string_view text) {
	static_assert(static_cast<int>(MultiAutoComplete::Once)==0);
	UndoGroup undo(pdoc);
	auto native = [&](unsigned int op, ptrdiff_t first, ptrdiff_t second) -> ptrdiff_t {
		switch(op) {
		case 0:return static_cast<int>(multiAutoCMode);
		case 1:return remove;
		case 2:pdoc->DeleteChars(first,second);break;
		case 3:return pdoc->InsertString(first,text);
		case 4:SetEmptySelection(first);break;
		case 5:return sel.Count();
		case 6:return RangeContainsProtected(sel.Range(static_cast<size_t>(first)));
		case 7:return RealizeVirtualSpace(sel.Range(static_cast<size_t>(first)).Start()).Position();
		case 8:sel.Range(static_cast<size_t>(first))=SelectionRange(second);break;
		case 9:sel.Range(static_cast<size_t>(first)).ClearVirtualSpace();break;
		}
		return 0;
	};
	RunNotexBaseExtraPolicy(native,6,start);
}
void ScintillaBase::AutoCompleteCompleted(char ch, CompletionMethods method) {
	std::string selected;
	auto native = [&](unsigned int op, ptrdiff_t first, ptrdiff_t second) -> ptrdiff_t {
		switch(op) {
		case 0:return ac.GetSelection();
		case 1:AutoCompleteCancel();break;
		case 2:selected=ac.GetValue(static_cast<int>(first));break;
		case 3:ac.Show(false);break;
		case 4:return listType;
		case 5:return ac.posStart;
		case 6:return ac.startLen;
		case 7:case 8:{
			NotificationData scn{};scn.nmhdr.code=op==7?Notification::AutoCSelection:Notification::UserListSelection;
			scn.message=static_cast<Message>(0);scn.ch=ch;scn.listCompletionMethod=method;
			scn.wParam=listType;scn.listType=listType;scn.position=first;scn.lParam=first;scn.text=selected.c_str();NotifyParent(scn);break;
		}
		case 9:return ac.Active();
		case 10:ac.Cancel();break;
		case 11:return sel.MainCaret();
		case 12:return ac.dropRestOfWord;
		case 13:return pdoc->ExtendWordSelect(first,1,true);
		case 14:AutoCompleteInsert(first,second,selected);break;
		case 15:SetLastXChosen();break;
		case 16:AutoCompleteNotifyCompleted(ch,method,first,selected.c_str());break;
		}
		return 0;
	};
	RunNotexBaseExtraPolicy(native,7);
}
int ScintillaBase::AutoCompleteGetCurrentText(char *buffer) const {
	std::string selected;
	auto native = [&](unsigned int op, ptrdiff_t first, ptrdiff_t) -> ptrdiff_t {
		switch(op) {
		case 0:return ac.Active();
		case 1:return ac.GetSelection();
		case 2:selected=ac.GetValue(static_cast<int>(first));return selected.length();
		case 3:std::memcpy(buffer,selected.c_str(),selected.length()+1);break;
		case 4:*buffer='\0';break;
		}
		return 0;
	};
	return static_cast<int>(RunNotexBaseExtraPolicy(native,8,buffer!=nullptr));
}
int ScintillaBase::AutoCompleteGetCurrent() const {
	auto native = [&](unsigned int op, ptrdiff_t, ptrdiff_t) -> ptrdiff_t { return op==0?ac.Active():ac.GetSelection(); };
	return static_cast<int>(RunNotexBaseExtraPolicy(native,9));
}
