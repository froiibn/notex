// Native class/container ownership and calls only. Decisions are Rust policy.
// This fragment is also compiled with independent original-method fixtures.
extern "C" {
ptrdiff_t notex_edit_model_plan(unsigned int, ptrdiff_t, ptrdiff_t) noexcept;
bool notex_edit_model_has_text(const char *) noexcept;
const char *notex_edit_model_choose_text(const char *, const char *) noexcept;
using NotexTruncateModel = void (*)(void *, unsigned int, int) noexcept;
void notex_edit_model_truncate(void *, int, NotexTruncateModel) noexcept;
}
static_assert(static_cast<int>(Bidirectional::Disabled) == 0 && static_cast<int>(Bidirectional::R2L) == 2);
static_assert(static_cast<int>(FoldDisplayTextStyle::Hidden) == 0);
static_assert(static_cast<int>(UndoSelectionHistoryOption::Disabled) == 0);
static_assert(static_cast<int>(UndoRedo::undo) == 0 && CpUtf8 == 65001);

void ModelState::RememberSelectionForUndo(int index, const Selection &sel) {
	historyForUndo.indexCurrent = index;
	historyForUndo.ssCurrent = sel.ToString();
}
void ModelState::ForgetSelectionForUndo() noexcept { historyForUndo.indexCurrent = -1; }
void ModelState::RememberSelectionOntoStack(int index, Sci::Line topLine) {
	if (notex_edit_model_plan(0, historyForUndo.indexCurrent, index)) historyForUndo.stack[index] = {historyForUndo.ssCurrent, topLine};
}
void ModelState::RememberSelectionForRedoOntoStack(int index, const Selection &sel, Sci::Line topLine) {
	historyForRedo.stack[index] = {sel.ToString(), topLine};
}
SelectionWithScroll ModelState::SelectionFromStack(int index, UndoRedo history) const {
	const SelectionHistory &selected = notex_edit_model_plan(1, static_cast<int>(history), 0) ? historyForUndo : historyForRedo;
	const auto found = selected.stack.find(index);
	return found == selected.stack.end() ? SelectionWithScroll{} : found->second;
}
static void TruncateModelHistory(void *context, unsigned int history, int index) noexcept {
	auto &model = *static_cast<ModelState *>(context);
	auto &stack = notex_edit_model_plan(1, history, 0) ? model.historyForUndo.stack : model.historyForRedo.stack;
	stack.erase(stack.find(index), stack.end());
}
void ModelState::TruncateUndo(int index) { notex_edit_model_truncate(this, index, TruncateModelHistory); }

bool EditModel::BidirectionalEnabled() const noexcept {
	if (!notex_edit_model_plan(2, static_cast<int>(bidirectional), 0)) return false;
	return notex_edit_model_plan(3, pdoc->dbcsCodePage, 0) != 0;
}
bool EditModel::BidirectionalR2L() const noexcept { return notex_edit_model_plan(4, static_cast<int>(bidirectional), 0) != 0; }
SurfaceMode EditModel::CurrentSurfaceMode() const noexcept { return SurfaceMode(pdoc->dbcsCodePage, BidirectionalR2L()); }
void EditModel::SetDefaultFoldDisplayText(const char *text) { defaultFoldDisplayText = notex_edit_model_has_text(text) ? UniqueStringCopy(text) : UniqueString(); }
const char *EditModel::GetDefaultFoldDisplayText() const noexcept { return defaultFoldDisplayText.get(); }
const char *EditModel::GetFoldDisplayText(Sci::Line lineDoc) const noexcept {
	if (!notex_edit_model_plan(5, static_cast<int>(foldDisplayTextStyle), 0)) return nullptr;
	if (!notex_edit_model_plan(6, pcs->GetExpanded(lineDoc), 0)) return nullptr;
	return notex_edit_model_choose_text(pcs->GetFoldDisplayText(lineDoc), defaultFoldDisplayText.get());
}
InSelection EditModel::LineEndInSelection(Sci::Line lineDoc) const { return sel.InSelectionForEOL(pdoc->LineStart(notex_edit_model_plan(7, lineDoc, 0))); }
Sci::Position EditModel::VirtualSpaceForLine(Sci::Line lineDoc) const { return sel.VirtualSpaceFor(pdoc->LineEnd(lineDoc)); }
int EditModel::GetMark(Sci::Line line) const { return pdoc->GetMark(line, notex_edit_model_plan(8, static_cast<int>(changeHistoryOption), static_cast<int>(ChangeHistoryOption::Markers)) != 0); }
void EditModel::EnsureModelState() {
	if (!notex_edit_model_plan(9, static_cast<bool>(modelState), static_cast<int>(undoSelectionHistoryOption))) return;
	ViewStateShared existing = pdoc->GetViewState(this);
	if (notex_edit_model_plan(10, static_cast<bool>(existing), 0)) modelState = std::dynamic_pointer_cast<ModelState>(existing);
	else { modelState = std::make_shared<ModelState>(); pdoc->SetViewState(this, std::static_pointer_cast<ViewState>(modelState)); }
}
void EditModel::ChangeUndoSelectionHistory(Scintilla::UndoSelectionHistoryOption option) {
	undoSelectionHistoryOption = option;
	if (notex_edit_model_plan(11, static_cast<int>(option), 0)) { modelState.reset(); pdoc->SetViewState(this, {}); }
}
