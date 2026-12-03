// Native bindings for the policy oracle. Storage is real C++ map/string/shared_ptr;
// document and contraction calls are recorded without allocating in noexcept code.
using namespace Scintilla;
enum class UndoRedo { undo, redo };
enum class InSelection { none, main, additional };
struct Trace {
	std::array<std::pair<int, ptrdiff_t>, 128> entries{};
	size_t size = 0;
	void Add(int operation, ptrdiff_t argument=0) noexcept { if (size < entries.size()) entries[size++] = {operation, argument}; }
};
struct Selection {
	std::string text{};
	Trace *trace = nullptr;
	bool fail = false;
	std::string ToString() const { if (trace) trace->Add(20); if (fail) throw std::runtime_error("selection"); return text; }
	InSelection InSelectionForEOL(Sci::Position position) const { if (trace) trace->Add(3, position); return static_cast<InSelection>((position % 3 + 3) % 3); }
	Sci::Position VirtualSpaceFor(Sci::Position position) const { if (trace) trace->Add(4, position); return position % 7; }
};
struct SelectionWithScroll { std::string selection; Sci::Line topLine = 0; };
using SelectionStack = std::map<int, SelectionWithScroll>;
struct SelectionHistory { int indexCurrent = 0; std::string ssCurrent; SelectionStack stack; };
struct ViewState { virtual ~ViewState() noexcept = default; virtual void TruncateUndo(int) = 0; };
using ViewStateShared = std::shared_ptr<ViewState>;
struct ModelState : ViewState {
	SelectionHistory historyForUndo, historyForRedo;
	void RememberSelectionForUndo(int, const Selection &);
	void ForgetSelectionForUndo() noexcept;
	void RememberSelectionOntoStack(int, Sci::Line);
	void RememberSelectionForRedoOntoStack(int, const Selection &, Sci::Line);
	SelectionWithScroll SelectionFromStack(int, UndoRedo) const;
	void TruncateUndo(int) final;
};
using ModelStateShared = std::shared_ptr<ModelState>;
struct OtherState : ViewState { void TruncateUndo(int) final {} };
struct MockDocument {
	int dbcsCodePage = 0;
	mutable Trace trace;
	std::map<void *, ViewStateShared> views;
	bool failSet = false;
	Sci::Position LineStart(Sci::Line line) const { trace.Add(1, line); return line * 13 + 2; }
	Sci::Position LineEnd(Sci::Line line) const { trace.Add(2, line); return line * 13 + 11; }
	int GetMark(Sci::Line line, bool history) const { trace.Add(5, line); trace.Add(50, history); return static_cast<int>(line) + (history ? 1000 : 0); }
	ViewStateShared GetViewState(void *key) const noexcept { trace.Add(8); const auto found = views.find(key); return found == views.end() ? ViewStateShared{} : found->second; }
	void SetViewState(void *key, ViewStateShared value) { trace.Add(9, static_cast<bool>(value)); if (failSet) throw std::runtime_error("view state"); if (value) views[key] = std::move(value); else views.erase(key); }
};
struct MockContraction {
	Trace *trace = nullptr;
	bool expanded = false;
	std::optional<std::string> text;
	bool GetExpanded(Sci::Line line) const noexcept { if (trace) trace->Add(6, line); return expanded; }
	const char *GetFoldDisplayText(Sci::Line line) const noexcept { if (trace) trace->Add(7, line); return text ? text->c_str() : nullptr; }
};
struct SurfaceMode { int codePage; bool bidiR2L; SurfaceMode(int codePage_, bool bidiR2L_) noexcept : codePage(codePage_), bidiR2L(bidiR2L_) {} };
using UniqueString = std::unique_ptr<const char[]>;
constexpr bool IsNullOrEmpty(const char *text) noexcept { return !text || !*text; }
UniqueString UniqueStringCopy(const char *text) { const size_t length = std::strlen(text) + 1; auto owned = std::make_unique<char[]>(length); std::memcpy(owned.get(), text, length); return owned; }
class EditModel {
public:
	Bidirectional bidirectional = Bidirectional::Disabled;
	FoldDisplayTextStyle foldDisplayTextStyle = FoldDisplayTextStyle::Hidden;
	ChangeHistoryOption changeHistoryOption = ChangeHistoryOption::Disabled;
	UndoSelectionHistoryOption undoSelectionHistoryOption = UndoSelectionHistoryOption::Disabled;
	UniqueString defaultFoldDisplayText;
	MockDocument *pdoc = nullptr;
	std::unique_ptr<MockContraction> pcs = std::make_unique<MockContraction>();
	Selection sel;
	ModelStateShared modelState;
	bool BidirectionalEnabled() const noexcept;
	bool BidirectionalR2L() const noexcept;
	SurfaceMode CurrentSurfaceMode() const noexcept;
	void SetDefaultFoldDisplayText(const char *);
	const char *GetDefaultFoldDisplayText() const noexcept;
	const char *GetFoldDisplayText(Sci::Line) const noexcept;
	InSelection LineEndInSelection(Sci::Line) const;
	Sci::Position VirtualSpaceForLine(Sci::Line) const;
	int GetMark(Sci::Line) const;
	void EnsureModelState();
	void ChangeUndoSelectionHistory(Scintilla::UndoSelectionHistoryOption);
};
