namespace {
using NotexBaseCallback = bool (*)(void *, unsigned int, ptrdiff_t, ptrdiff_t, ptrdiff_t *) noexcept;
extern "C" ptrdiff_t notex_scintilla_base_policy(void *, NotexBaseCallback, unsigned int, ptrdiff_t) noexcept;
template<class Function>
ptrdiff_t RunNotexBasePolicy(Function &function, unsigned int kind, ptrdiff_t parameter = 0) {
	struct Context { Function &function; std::exception_ptr error; } context{function, {}};
	const auto callback = +[](void *opaque, unsigned int operation, ptrdiff_t first, ptrdiff_t second, ptrdiff_t *result) noexcept {
		auto &context = *static_cast<Context *>(opaque);
		try { *result = context.function(operation, first, second); return true; }
		catch (...) { context.error = std::current_exception(); return false; }
	};
	const auto result = notex_scintilla_base_policy(&context, callback, kind, parameter);
	if (context.error) std::rethrow_exception(context.error);
	return result;
}
}

int ScintillaBase::KeyCommand(Message message) {
	static_assert(static_cast<int>(Message::LineDown)==2300 && static_cast<int>(Message::LineUp)==2302 && static_cast<int>(Message::PageDown)==2322 && static_cast<int>(Message::PageUp)==2320 && static_cast<int>(Message::VCHome)==2331 && static_cast<int>(Message::LineEnd)==2314);
	static_assert(static_cast<int>(Message::DeleteBack)==2326 && static_cast<int>(Message::DeleteBackNotLine)==2344 && static_cast<int>(Message::Tab)==2327 && static_cast<int>(Message::NewLine)==2329);
	static_assert(static_cast<int>(Message::CharLeft)==2304 && static_cast<int>(Message::CharLeftExtend)==2305 && static_cast<int>(Message::CharRight)==2306 && static_cast<int>(Message::CharRightExtend)==2307 && static_cast<int>(Message::EditToggleOvertype)==2324);
	static_assert(static_cast<int>(CompletionMethods::Tab)==3 && static_cast<int>(CompletionMethods::Newline)==4);
	auto native = [&](unsigned int op, ptrdiff_t value, ptrdiff_t) -> ptrdiff_t {
		switch (op) {
		case 0: return ac.Active();
		case 1: return ac.lb->GetVisibleRows();
		case 2: AutoCompleteMove(static_cast<int>(value)); break;
		case 3: DelCharBack(value != 0); break;
		case 4: AutoCompleteCharacterDeleted(); break;
		case 5: EnsureCaretVisible(); break;
		case 6: AutoCompleteCompleted(0, static_cast<CompletionMethods>(value)); break;
		case 7: AutoCompleteCancel(); break;
		case 8: return ct.inCallTipMode;
		case 9: ct.CallTipCancel(); break;
		case 10: return sel.MainCaret();
		case 11: return ct.posStartCallTip;
		case 12: return Editor::KeyCommand(static_cast<Message>(value));
		}
		return 0;
	};
	return static_cast<int>(RunNotexBasePolicy(native, 0, static_cast<int>(message)));
}
void ScintillaBase::InsertCharacter(std::string_view text, CharacterSource source) {
	auto native = [&](unsigned int op, ptrdiff_t, ptrdiff_t) -> ptrdiff_t {
		switch (op) {
		case 0: return ac.Active();
		case 1: return ac.IsFillUpChar(text[0]);
		case 2: Editor::InsertCharacter(text, source); break;
		case 3: AutoCompleteCharacterAdded(text[0]); break;
		}
		return 0;
	};
	RunNotexBasePolicy(native, 1);
}
void ScintillaBase::AutoCompleteCancel() {
	auto native = [&](unsigned int op, ptrdiff_t, ptrdiff_t) -> ptrdiff_t {
		switch (op) {
		case 0: return ac.Active();
		case 1: { NotificationData scn{}; scn.nmhdr.code=Notification::AutoCCancelled; scn.wParam=0; scn.listType=0; NotifyParent(scn); break; }
		case 2: ac.Cancel(); break;
		}
		return 0;
	};
	RunNotexBasePolicy(native, 2);
}
void ScintillaBase::AutoCompleteCharacterAdded(char ch) {
	auto native = [&](unsigned int op, ptrdiff_t, ptrdiff_t) -> ptrdiff_t {
		switch (op) {
		case 0: return ac.IsFillUpChar(ch);
		case 1: return ac.IsStopChar(ch);
		case 2: AutoCompleteCompleted(ch, CompletionMethods::FillUp); break;
		case 3: AutoCompleteCancel(); break;
		case 4: AutoCompleteMoveToCurrentWord(); break;
		}
		return 0;
	};
	RunNotexBasePolicy(native, 3);
}
void ScintillaBase::AutoCompleteCharacterDeleted() {
	auto native = [&](unsigned int op, ptrdiff_t, ptrdiff_t) -> ptrdiff_t {
		switch (op) {
		case 0: return sel.MainCaret();
		case 1: return ac.posStart;
		case 2: return ac.startLen;
		case 3: return ac.cancelAtStartPos;
		case 4: AutoCompleteCancel(); break;
		case 5: AutoCompleteMoveToCurrentWord(); break;
		case 6: { NotificationData scn{}; scn.nmhdr.code=Notification::AutoCCharDeleted; scn.wParam=0; scn.listType=0; NotifyParent(scn); break; }
		}
		return 0;
	};
	RunNotexBasePolicy(native, 4);
}
void ScintillaBase::AutoCompleteMoveToCurrentWord() {
	std::string word;
	auto native = [&](unsigned int op, ptrdiff_t first, ptrdiff_t second) -> ptrdiff_t {
		switch (op) {
		case 0: return FlagSet(ac.options, AutoCompleteOption::SelectFirstItem);
		case 1: return ac.posStart;
		case 2: return ac.startLen;
		case 3: return sel.MainCaret();
		case 4: word = RangeText(first, second); break;
		case 5: ac.Select(word.c_str()); break;
		}
		return 0;
	};
	RunNotexBasePolicy(native, 5);
}
