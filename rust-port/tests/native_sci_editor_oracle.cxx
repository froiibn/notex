// Oracle for the Rust port of Scintilla's Editor (src/sci/editor). Editor.cxx and
// KeyMap.cxx are compiled unchanged into the view oracle archive, over the originals that
// the edit view oracle already drives there. Two things around them differ: how MinGW
// builds start layout threads (native_sci_run_threads.h) and the clock
// (native_sci_fake_clock.h).
//
// This file is the platform layer: OracleEditor implements the pure virtual functions and
// windows and surfaces that log. Every function that reaches the platform or the
// application is passed to one function of tests/sci_editor_oracle_reference.rs, which
// plays the application for both sides: it logs the call, answers it and may send
// messages back. The Rust port has the same platform layer there. Keep the two in step.
//
// Scintilla is Copyright 1998-2024 by Neil Hodgson <neilh@scintilla.org>; its
// License.txt describes the conditions under which it may be distributed.

#include "native_sci_edit_view_oracle.cxx"

#include "ScintillaStructures.h"
#include "scintilla/src/Editor.h"

namespace {

// Calls to the application, numbered as `Call` in sci_editor_oracle_reference.rs.
enum class Call {
	SetHorizontalScrollPos, ModifyScrollBars, Copy, Paste, ClaimSelection, NotifyChange, NotifyParent, CopyToClipboard,
	SetMouseCapture, HaveMouseCapture, DefWndProc, RedrawRect, Redraw, ScrollText, NotifyCaretMove, UpdateSystemCaret,
	SetVerticalScrollPos, ReconfigureScrollBars, SetScrollBars, NotifyFocus, SetCtrlID, NotifyDoubleClick, KeyDefault,
	DisplayCursor, StartDrag, TickerRunning, TickerStart, TickerCancel, SetIdle, QueueIdleWork, UpdateBaseElements, AbandonPaint,
	ValidCodePage, WindowInvalidateAll, WindowInvalidateRectangle, WindowSetCursor,
};

using CallBack = int64_t (*)(int editor, int call, const int64_t *ints, size_t nInts, const char *text, size_t nText, const void *notification);
CallBack callBack;

int64_t ToHost(int editor, Call call, std::initializer_list<int64_t> ints = {}, std::string_view text = {}, const NotificationData *notification = nullptr) {
	return callBack(editor, static_cast<int>(call), ints.begin(), ints.size(), text.data(), text.size(), notification);
}

bool quietFonts = false;

// Leaves the questions about fonts out of the log when the fonts have several names: the
// original then asks them in an order that depends on the addresses of the names.
class OracleSurface : public EditViewSurface {
	template <typename Func>
	static auto Quietly(Func func) {
		const size_t before = logValues.size();
		const auto result = func();
		if (quietFonts)
			logValues.resize(before);
		return result;
	}
public:
	std::unique_ptr<Surface> AllocatePixMap(int width, int height) override {
		L(102); LI(width); LI(height);
		return std::make_unique<OracleSurface>();
	}
	int DeviceHeightFont(int points) override { return Quietly([&]() { return EditViewSurface::DeviceHeightFont(points); }); }
	XYPOSITION WidthText(const Font *font_, std::string_view text) override { return Quietly([&]() { return EditViewSurface::WidthText(font_, text); }); }
	XYPOSITION WidthTextUTF8(const Font *font_, std::string_view text) override { return Quietly([&]() { return EditViewSurface::WidthTextUTF8(font_, text); }); }
	void MeasureWidthsUTF8(const Font *font_, std::string_view text, XYPOSITION *positions) override {
		// Whether a font is monospaced is also asked in that order
		if (quietFonts && text.substr(0, 6) == "Ayfi !")
			MeasureQuietly(font_, text, positions);
		else
			EditViewSurface::MeasureWidthsUTF8(font_, text, positions);
	}
	XYPOSITION Ascent(const Font *font_) override { return Quietly([&]() { return EditViewSurface::Ascent(font_); }); }
	XYPOSITION Descent(const Font *font_) override { return Quietly([&]() { return EditViewSurface::Descent(font_); }); }
	XYPOSITION InternalLeading(const Font *font_) override { return Quietly([&]() { return EditViewSurface::InternalLeading(font_); }); }
	XYPOSITION Height(const Font *font_) override { return Quietly([&]() { return EditViewSurface::Height(font_); }); }
	XYPOSITION AverageCharWidth(const Font *font_) override { return Quietly([&]() { return EditViewSurface::AverageCharWidth(font_); }); }
};

double clockNow;
double clockStep;
PRectangle clientRectangle;

template <typename T>
int64_t N(T value) { return static_cast<int64_t>(value); }

void LB(bool v) { LI(v); }
void LPoint(Point pt) { L(pt.x); L(pt.y); }
void LSP(SelectionPosition sp) { LI(sp.Position()); LI(sp.VirtualSpace()); }
void LRange(const SelectionRange &range) { LSP(range.caret); LSP(range.anchor); }

void LHash(std::string_view bytes) {
	LI(static_cast<int64_t>(bytes.size()));
	LI(Fnv(reinterpret_cast<const unsigned char *>(bytes.data()), bytes.size()));
}

int WindowNumber(WindowID wid) { return static_cast<int>(reinterpret_cast<intptr_t>(wid)); }

// The encoding of the platform: every byte that is not ASCII is one character.
std::string ToUTF8(std::string_view encoded) {
	std::string result;
	for (const unsigned char ch : encoded) {
		if (ch < 0x80) {
			result.push_back(static_cast<char>(ch));
		} else {
			result.push_back(static_cast<char>(0xC0 | (ch >> 6)));
			result.push_back(static_cast<char>(0x80 | (ch & 0x3F)));
		}
	}
	return result;
}

std::string FromUTF8(std::string_view utf8) {
	std::string result;
	for (size_t i = 0; i < utf8.size(); i++) {
		const unsigned char ch = utf8[i];
		if ((ch & 0xFE) == 0xC2 && i + 1 < utf8.size()) {
			result.push_back(static_cast<char>((ch << 6) | (utf8[i + 1] & 0x3F)));
			i++;
		} else {
			result.push_back(static_cast<char>(ch));
		}
	}
	return result;
}

class OracleEditor : public Editor {
	int number;
public:
	std::string clipboard;
	bool clipboardRectangular = false;
	bool clipboardLine = false;

	explicit OracleEditor(int number_) : number(number_) {
		wMain = reinterpret_cast<WindowID>(static_cast<intptr_t>(number + 1));
	}
	~OracleEditor() override {
		wMain = nullptr;
	}

	int64_t Ask(Call call, std::initializer_list<int64_t> ints = {}, std::string_view text = {}) const {
		return ToHost(number, call, ints, text);
	}

	void Initialise() override {}

	void SetHorizontalScrollPos() override { Ask(Call::SetHorizontalScrollPos, { xOffset }); }
	bool ModifyScrollBars(Sci::Line nMax, Sci::Line nPage) override { return Ask(Call::ModifyScrollBars, { nMax, nPage }) != 0; }
	void Copy() override {
		Ask(Call::Copy);
		if (!sel.Empty()) {
			SelectionText selectedText;
			CopySelectionRange(&selectedText);
			CopyToClipboard(selectedText);
		}
	}
	void Paste() override {
		Ask(Call::Paste);
		const bool isLine = SelectionEmpty() && clipboardLine;
		const std::string text = clipboard;
		{
			UndoGroup ug(pdoc);
			const PasteShape shape = clipboardRectangular ? PasteShape::rectangular : (isLine ? PasteShape::line : PasteShape::stream);
			ClearSelection(multiPasteMode == MultiPaste::Each);
			InsertPasteShape(text, shape);
		}
		Redraw();
	}
	void ClaimSelection() override { Ask(Call::ClaimSelection); }
	void NotifyChange() override { Ask(Call::NotifyChange); }
	void NotifyParent(NotificationData scn) override { ToHost(number, Call::NotifyParent, {}, {}, &scn); }
	void CopyToClipboard(const SelectionText &selectedText) override {
		clipboard.assign(selectedText.Data(), selectedText.Length());
		clipboardRectangular = selectedText.rectangular;
		clipboardLine = selectedText.lineCopy;
		Ask(Call::CopyToClipboard, { selectedText.rectangular, selectedText.lineCopy, selectedText.codePage, N(selectedText.characterSet) }, clipboard);
	}
	void SetMouseCapture(bool on) override { Ask(Call::SetMouseCapture, { on }); }
	bool HaveMouseCapture() override { return Ask(Call::HaveMouseCapture) != 0; }
	std::string UTF8FromEncoded(std::string_view encoded) const override { return IsUnicodeMode() ? std::string(encoded) : ToUTF8(encoded); }
	std::string EncodedFromUTF8(std::string_view utf8) const override { return IsUnicodeMode() ? std::string(utf8) : FromUTF8(utf8); }
	sptr_t DefWndProc(Message iMessage, uptr_t wParam, sptr_t) override { return Ask(Call::DefWndProc, { N(iMessage), N(wParam) }); }

	void RedrawRect(PRectangle rc) override {
		Ask(Call::RedrawRect, { N(rc.left), N(rc.top), N(rc.right), N(rc.bottom) });
		Editor::RedrawRect(rc);
	}
	void Redraw() override { Ask(Call::Redraw); Editor::Redraw(); }
	void ScrollText(Sci::Line linesToMove) override { Ask(Call::ScrollText, { linesToMove }); Editor::ScrollText(linesToMove); }
	void NotifyCaretMove() override { Ask(Call::NotifyCaretMove); Editor::NotifyCaretMove(); }
	void UpdateSystemCaret() override { Ask(Call::UpdateSystemCaret); Editor::UpdateSystemCaret(); }
	void SetVerticalScrollPos() override { Ask(Call::SetVerticalScrollPos, { topLine }); Editor::SetVerticalScrollPos(); }
	void ReconfigureScrollBars() override { Ask(Call::ReconfigureScrollBars); Editor::ReconfigureScrollBars(); }
	void SetScrollBars() override { Ask(Call::SetScrollBars); Editor::SetScrollBars(); }
	void NotifyFocus(bool focus) override { Ask(Call::NotifyFocus, { focus }); Editor::NotifyFocus(focus); }
	void SetCtrlID(int identifier) override { Ask(Call::SetCtrlID, { identifier }); Editor::SetCtrlID(identifier); }
	void NotifyDoubleClick(Point pt, KeyMod modifiers) override {
		Ask(Call::NotifyDoubleClick, { N(pt.x), N(pt.y), N(modifiers) });
		Editor::NotifyDoubleClick(pt, modifiers);
	}
	int KeyDefault(Keys key, KeyMod modifiers) override {
		Ask(Call::KeyDefault, { N(key), N(modifiers) });
		return Editor::KeyDefault(key, modifiers);
	}
	void DisplayCursor(Window::Cursor c) override { const int number = static_cast<int>(c); Ask(Call::DisplayCursor, { (number < 0 || number > 8) ? 0 : number }); Editor::DisplayCursor(c); }
	void StartDrag() override {
		inDragDrop = DragDrop::dragging;
		dropWentOutside = true;
		const int64_t effect = Ask(Call::StartDrag, { N(drag.Length()), drag.rectangular });
		if (effect == 2)
			return;	// The mouse button going up ends it, as on GTK
		if (effect == 1 && dropWentOutside)
			ClearSelection();
		inDragDrop = DragDrop::none;
		SetDragPosition(SelectionPosition(Sci::invalidPosition));
	}
	bool FineTickerRunning(TickReason reason) override { return Ask(Call::TickerRunning, { N(reason) }) != 0; }
	void FineTickerStart(TickReason reason, int millis, int tolerance) override { Ask(Call::TickerStart, { N(reason), millis, tolerance }); }
	void FineTickerCancel(TickReason reason) override { Ask(Call::TickerCancel, { N(reason) }); }
	bool SetIdle(bool on) override { return Ask(Call::SetIdle, { on }) != 0; }
	void QueueIdleWork(WorkItems items, Sci::Position upTo) override {
		Ask(Call::QueueIdleWork, { N(items), upTo });
		Editor::QueueIdleWork(items, upTo);
	}
	void UpdateBaseElements() override { Ask(Call::UpdateBaseElements); Editor::UpdateBaseElements(); }
	bool AbandonPaint() override { Ask(Call::AbandonPaint); return Editor::AbandonPaint(); }
	bool ValidCodePage(int codePage) const override { return Ask(Call::ValidCodePage, { codePage }) != 0; }

	void WindowPaint(PRectangle rc, bool everything) {
		OracleSurface surface;
		paintState = PaintState::painting;
		rcPaint = rc;
		paintingAllText = everything;
		Paint(&surface, rc);
		if (paintState == PaintState::abandoned) {
			// Painting area was insufficient to cover new styling or brace highlight positions
			LI(-77);
			paintState = PaintState::painting;
			rcPaint = GetClientRectangle();
			paintingAllText = true;
			Paint(&surface, rcPaint);
		}
		paintState = PaintState::notPainting;
	}

	// What applications and platforms do to an editor other than with messages.
	int64_t Operate(int op, const int64_t *i, const double *r, std::string_view text) {
		const Point pt(r[0], r[1]);
		const PRectangle rc(r[0], r[1], r[2], r[3]);
		switch (op) {
		case 1: WindowPaint(rc, i[0] != 0); break;
		case 2: {
			bool consumed = false;
			const int result = KeyDownWithModifiers(static_cast<Keys>(i[0]), static_cast<KeyMod>(i[1]), &consumed);
			return result * 2 + consumed;
		}
		case 3: ButtonDownWithModifiers(pt, static_cast<unsigned int>(i[0]), static_cast<KeyMod>(i[1])); break;
		case 4: RightButtonDownWithModifiers(pt, static_cast<unsigned int>(i[0]), static_cast<KeyMod>(i[1])); break;
		case 5: ButtonMoveWithModifiers(pt, static_cast<unsigned int>(i[0]), static_cast<KeyMod>(i[1])); break;
		case 6: ButtonUpWithModifiers(pt, static_cast<unsigned int>(i[0]), static_cast<KeyMod>(i[1])); break;
		case 7: MouseLeave(); break;
		case 8: TickFor(static_cast<TickReason>(i[0])); break;
		case 9: return Idle();
		case 10: SetFocusState(i[0] != 0); break;
		case 11: DropAt(SelectionPosition(i[0], i[1]), text, i[2] != 0, i[3] != 0); break;
		case 12: SetDragPosition(SelectionPosition(i[0], i[1])); break;
		case 13: clientRectangle = rc; ChangeSize(); break;
		case 14: InsertCharacter(text, static_cast<CharacterSource>(i[0])); break;
		case 15: DwellEnd(i[0] != 0); break;
		case 16: InsertPasteShape(text, static_cast<PasteShape>(i[0])); break;
		case 17: IdleWork(); break;
		case 18: CancelModes(); break;
		// As an input method composes text
		case 19: ClearBeforeTentativeStart(); pdoc->TentativeStart(); InsertCharacter(text, CharacterSource::TentativeInput); break;
		case 20: if (pdoc->TentativeActive()) pdoc->TentativeUndo(); break;
		case 21: pdoc->TentativeCommit(); break;
		case 22: HorizontalScrollTo(static_cast<int>(i[0])); break;
		case 23: ScrollTo(i[0], i[1] != 0); break;
		case 24: {
			SelectionText selectedText;
			const bool allowLine = i[0] != 0;
			CopySelectionRange(&selectedText, allowLine);
			LB(selectedText.Length() > 0);
			if (selectedText.Length() > 0) {
				LText(std::string_view(selectedText.Data(), selectedText.Length()));
				LB(selectedText.rectangular); LB(selectedText.lineCopy); LI(selectedText.codePage); LI(N(selectedText.characterSet));
			}
			break;
		}
		case 25: LB(PointInSelection(pt)); LB(PointInSelMargin(pt)); { const int cursor = static_cast<int>(GetMarginCursor(pt)); LI((cursor < 0 || cursor > 8) ? 0 : cursor); } LI(LineFromLocation(pt)); break;
		case 26: Finalise(); break;
		default: break;
		}
		return 0;
	}

	void LogState() {
		LB(inOverstrike); LI(xOffset); LB(trackLineWidth);
		LB(caret.active); LB(caret.on); LI(caret.period);
		LSP(posDrag); LI(braces[0]); LI(braces[1]); LI(bracesMatchStyle); LI(highlightGuideColumn); LB(hasFocus);
		LI(static_cast<int64_t>(sel.Count())); LI(static_cast<int64_t>(sel.Main())); LI(N(sel.selType)); LB(sel.MoveExtends());
		for (size_t range = 0; range < sel.Count(); range++)
			LRange(sel.Range(range));
		LRange(sel.Rectangular());
		{ const Range spot = static_cast<Range>(hotspot); LI(spot.start); LI(spot.end); } LI(hoverIndicatorPos); LI(wrapWidth);
		LI(N(changeHistoryOption)); LI(N(undoSelectionHistoryOption)); LB(needRedoRemembered);
		LI(-1);
		LB(stylesValid); LI(N(technology)); LI(N(cursorMode));
		LB(horizontalScrollBarVisible); LI(scrollWidth); LB(verticalScrollBarVisible); LB(endAtLastLine);
		LPoint(lastClick); LI(lastClickTime); LI(dwellDelay); LI(ticksToDwell); LB(dwelling); LI(N(selectionUnit)); LPoint(ptMouseLast);
		LI(N(inDragDrop)); LB(dropWentOutside); LSP(posDrop); LI(lastXChosen);
		LSP(targetRange.start); LSP(targetRange.end); LI(N(searchFlags)); LI(topLine);
		LI(N(paintState)); LB(redrawPendingText); LB(redrawPendingMargin);
		LI(N(errorStatus)); LI(ctrlID); LI(view.lineWidthMaxSeen);
		LText(std::string_view(drag.Data(), drag.Length()));
		LI(-2);
		// The private state, as Editor::private_state
		LPoint(sizeRGBAImage); L(scaleRGBAImage);
		LI(hotSpotClickPos); LI(lineAnchorPos); LI(originalAnchorPos);
		LI(wordSelectAnchorStartPos); LI(wordSelectAnchorEndPos); LI(wordSelectInitialCaretPos); LI(posTopLine);
		LI(N(needUpdateUI)); LI(updateTextStart); LB(paintAbandonedByStyling); LB(willRedrawAll);
		LI(N(workNeeded.items)); LI(workNeeded.upTo); LB(needIdleStyling); LI(searchAnchor);
		LI(wrapPending.start); LI(wrapPending.end); L(durationWrapOneByte.Duration()); LB(insideWrapScroll); LB(scrollToAfterWrap.has_value());
		LI(-3);
		LI(vs.lineHeight); LI(vs.maxAscent); LI(vs.maxDescent); LI(vs.fixedColumnWidth); LI(vs.textStart); LI(N(vs.ms.size())); LI(N(vs.styles.size()));
		LI(vs.maskInLine); LI(vs.maskDrawInText); LI(vs.zoomLevel); L(vs.spaceWidth); L(vs.tabWidth);
		LI(-4);
		const Sci::Position length = pdoc->Length();
		const Sci::Line lines = pdoc->LinesTotal();
		std::string bytes(length, '\0');
		pdoc->GetCharRange(bytes.data(), 0, length);
		LHash(bytes);
		std::string styles(length, '\0');
		pdoc->GetStyleRange(reinterpret_cast<unsigned char *>(styles.data()), 0, length);
		LHash(styles);
		LI(pdoc->GetEndStyled()); LI(pdoc->dbcsCodePage); LI(N(pdoc->eolMode)); LB(pdoc->IsReadOnly()); LB(pdoc->CanUndo()); LB(pdoc->CanRedo());
		LB(pdoc->IsSavePoint()); LI(pdoc->UndoCurrent()); LI(pdoc->UndoActions()); LB(pdoc->TentativeActive()); LI(pdoc->UndoSequenceDepth());
		L(pdoc->durationStyleOneByte.Duration());
		LI(-5);
		LI(lines); LI(pcs->LinesInDoc()); LI(pcs->LinesDisplayed()); LB(pcs->HiddenLines());
		for (Sci::Line line = 0; line < lines; line++) {
			LI(pdoc->LineStart(line)); LI(N(pdoc->GetLevel(line))); LI(pdoc->GetMark(line, false)); LI(pdoc->GetLineState(line));
			LB(pcs->GetVisible(line)); LB(pcs->GetExpanded(line)); LI(pcs->GetHeight(line));
			LI(pdoc->AnnotationLines(line)); LI(pdoc->MarginStyledText(line).length); LI(pdoc->EOLAnnotationStyledText(line).length);
		}
		LI(-6);
		for (const auto &deco : pdoc->decorations->View()) {
			LI(deco->Indicator());
			for (Sci::Position pos = 0; pos < length;) {
				const Sci::Position end = deco->EndRun(pos);
				LI(end); LI(deco->ValueAt(pos));
				if (end <= pos)
					break;
				pos = end;
			}
		}
	}
};

std::array<std::unique_ptr<OracleEditor>, 2> editors;

// As ScintillaWin::WndProc: no exception leaves it.
template <typename Func>
int64_t Guarded(OracleEditor &editor, Func func) {
	try {
		return func();
	} catch (std::bad_alloc &) {
		editor.errorStatus = Status::BadAlloc;
	} catch (const Failure &failure) {
		editor.errorStatus = failure.status;
	} catch (...) {
		editor.errorStatus = Status::Failure;
	}
	LI(-99);
	return 0;
}

}

double NotexOracleClock() noexcept {
	const double now = clockNow;
	clockNow += clockStep;
	return now;
}

namespace Scintilla::Internal {

std::unique_ptr<Surface> Surface::Allocate(Technology technology) {
	L(110); LI(N(technology));
	return std::make_unique<OracleSurface>();
}

Window::~Window() noexcept = default;
void Window::Destroy() noexcept { wid = nullptr; }
PRectangle Window::GetPosition() const { return clientRectangle; }
void Window::SetPosition(PRectangle) {}
void Window::SetPositionRelative(PRectangle, const Window *) {}
PRectangle Window::GetClientPosition() const { return clientRectangle; }
void Window::Show(bool) {}
void Window::InvalidateAll() { ToHost(WindowNumber(wid) - 1, Call::WindowInvalidateAll); }
void Window::InvalidateRectangle(PRectangle rc) {
	ToHost(WindowNumber(wid) - 1, Call::WindowInvalidateRectangle, { N(rc.left), N(rc.top), N(rc.right), N(rc.bottom) });
}
void Window::SetCursor(Cursor curs) { ToHost(WindowNumber(wid) - 1, Call::WindowSetCursor, { (static_cast<int>(curs) < 0 || static_cast<int>(curs) > 8) ? 0 : N(curs) }); }
PRectangle Window::GetMonitorRect(Point) { return clientRectangle; }

}

extern "C" {

// Makes both editors anew, or with a null function only removes them.
void notex_editor_oracle_start(CallBack callBack_, double now, double step, unsigned int features, int quietMeasuring_, int quietFonts_, int divisions) {
	if (callBack_) {
		callBack = callBack_;
		defaultFontName = "Verdana";
		defaultFontSize = 8;
		pixelDivisions = divisions;
		surfaceFeatures = features;
		quietMeasuring = quietMeasuring_ != 0;
		quietFonts = quietFonts_ != 0;
		clockNow = now;
		clockStep = step;
		clientRectangle = PRectangle(0, 0, 300, 200);
		logValues.clear();
		for (size_t i = 0; i < editors.size(); i++)
			editors[i] = std::make_unique<OracleEditor>(static_cast<int>(i));
	} else {
		for (std::unique_ptr<OracleEditor> &editor : editors)
			editor.reset();
	}
}

intptr_t notex_editor_oracle_send(int editor, unsigned int message, uintptr_t wParam, intptr_t lParam) {
	OracleEditor &ed = *editors[editor];
	return Guarded(ed, [&]() { return ed.WndProc(static_cast<Message>(message), wParam, lParam); });
}

int64_t notex_editor_oracle_operate(int editor, int op, const int64_t *ints, const double *reals, const char *text, size_t length) {
	OracleEditor &ed = *editors[editor];
	return Guarded(ed, [&]() { return ed.Operate(op, ints, reals, std::string_view(text, length)); });
}

void notex_editor_oracle_state(int editor) {
	editors[editor]->LogState();
}

void notex_editor_oracle_push(double value) {
	logValues.push_back(value);
}

// The log since the last call, valid until something is logged again.
const double *notex_editor_oracle_take(size_t *length) {
	static std::vector<double> taken;
	taken.swap(logValues);
	logValues.clear();
	*length = taken.size();
	return taken.data();
}

// Loads a document through the interface that applications use, on either side.
void *notex_editor_oracle_load(void *loader, const char *data, size_t length) {
	ILoader *pload = static_cast<ILoader *>(loader);
	const size_t half = length / 2;
	if (pload->AddData(data, half) != 0 || pload->AddData(data + half, length - half) != 0) {
		pload->Release();
		return nullptr;
	}
	return pload->ConvertToDocument();
}

}
