// The platform layer of the editor oracle, see native_sci_editor_oracle.cxx. It is included
// there twice: with ORACLE_CLASS and ORACLE_BASE for a class over Editor, and for one over
// ScintillaBase with ORACLE_POPUPS too.

class ORACLE_CLASS final : public ORACLE_BASE, public OracleView {
	int number;
public:
	std::string clipboard;
	bool clipboardRectangular = false;
	bool clipboardLine = false;

	explicit ORACLE_CLASS(int number_) : number(number_) {
		wMain = WindowOf(WindowKind::Main, number);
	}
	~ORACLE_CLASS() override {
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
		ORACLE_BASE::RedrawRect(rc);
	}
	void Redraw() override { Ask(Call::Redraw); ORACLE_BASE::Redraw(); }
	void ScrollText(Sci::Line linesToMove) override { Ask(Call::ScrollText, { linesToMove }); ORACLE_BASE::ScrollText(linesToMove); }
	void NotifyCaretMove() override { Ask(Call::NotifyCaretMove); ORACLE_BASE::NotifyCaretMove(); }
	void UpdateSystemCaret() override { Ask(Call::UpdateSystemCaret); ORACLE_BASE::UpdateSystemCaret(); }
	void SetVerticalScrollPos() override { Ask(Call::SetVerticalScrollPos, { topLine }); ORACLE_BASE::SetVerticalScrollPos(); }
	void ReconfigureScrollBars() override { Ask(Call::ReconfigureScrollBars); ORACLE_BASE::ReconfigureScrollBars(); }
	void SetScrollBars() override { Ask(Call::SetScrollBars); ORACLE_BASE::SetScrollBars(); }
	void NotifyFocus(bool focus) override { Ask(Call::NotifyFocus, { focus }); ORACLE_BASE::NotifyFocus(focus); }
	void SetCtrlID(int identifier) override { Ask(Call::SetCtrlID, { identifier }); ORACLE_BASE::SetCtrlID(identifier); }
	void NotifyDoubleClick(Point pt, KeyMod modifiers) override {
		Ask(Call::NotifyDoubleClick, { N(pt.x), N(pt.y), N(modifiers) });
		ORACLE_BASE::NotifyDoubleClick(pt, modifiers);
	}
	int KeyDefault(Keys key, KeyMod modifiers) override {
		Ask(Call::KeyDefault, { N(key), N(modifiers) });
		return ORACLE_BASE::KeyDefault(key, modifiers);
	}
	void DisplayCursor(Window::Cursor c) override { const int number = static_cast<int>(c); Ask(Call::DisplayCursor, { (number < 0 || number > 8) ? 0 : number }); ORACLE_BASE::DisplayCursor(c); }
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
		ORACLE_BASE::QueueIdleWork(items, upTo);
	}
	void UpdateBaseElements() override { Ask(Call::UpdateBaseElements); ORACLE_BASE::UpdateBaseElements(); }
	bool AbandonPaint() override { Ask(Call::AbandonPaint); return ORACLE_BASE::AbandonPaint(); }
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
	int64_t Operate(int op, const int64_t *i, const double *r, std::string_view text) override {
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
#ifdef ORACLE_POPUPS
		case 27: Command(static_cast<int>(i[0])); break;
		case 28: LB(ShouldDisplayPopup(pt)); ContextMenu(pt); break;
		case 29: MoveImeCarets(i[0]); break;
		case 30: DrawImeIndicator(static_cast<int>(i[0]), i[1]); break;
		// As a click in the list, or two
		case 31: if (ac.Active()) ac.lb->Select(static_cast<int>(i[0])); break;
		case 32:
			// ListBoxX lets no exception out of its window procedure. The port sets the status.
			try {
				static_cast<OracleListBox *>(ac.lb.get())->DoubleClick();
			} catch (const Failure &failure) {
				errorStatus = failure.status;
			} catch (...) {
				errorStatus = Status::Failure;
			}
			break;
		case 33: ct.MouseClick(pt); CallTipClick(); break;
		case 34: {
			OracleSurface surface;
			ct.PaintCT(&surface);
			break;
		}
		case 35: return KeyCommand(static_cast<Message>(i[0]));
		case 36:
			monitorRectangle = rc;
			wMargin = i[0] ? WindowOf(WindowKind::Margin, number) : WindowID{};
			visibleOrigin = Point(static_cast<XYPOSITION>(i[1]), static_cast<XYPOSITION>(i[2]));
			break;
#endif
		default: break;
		}
		return 0;
	}

	sptr_t Send(Message iMessage, uptr_t wParam, sptr_t lParam) override { return WndProc(iMessage, wParam, lParam); }
	void SetStatus(Status status) override { errorStatus = status; }

#ifdef ORACLE_POPUPS
	Point GetVisibleOriginInMain() const override { return wMargin.Created() ? visibleOrigin : Point(); }

	void CreateCallTipWindow(PRectangle rc) override {
		Ask(Call::CreateCallTipWindow, { N(rc.left), N(rc.top), N(rc.right), N(rc.bottom) });
		if (!ct.wCallTip.Created())
			ct.wCallTip = WindowOf(WindowKind::CallTip, number);
	}

	void AddToPopUp(const char *label, int cmd, bool enabled) override { L(400); LText(label); LI(cmd); LB(enabled); LB(popup.GetID() != nullptr); }

	void LogPopups() {
		LI(-7);
		LI(N(displayPopupMenu)); LB(popup.GetID() != nullptr); LI(listType); LI(maxListWidth); LI(N(multiAutoCMode)); LI(vs.autocStyle);
		LB(ac.Active()); LI(ac.GetSeparator()); LI(ac.GetTypesep());
		LB(ac.ignoreCase); LB(ac.chooseSingle); LI(N(ac.options)); L(ac.imageScale);
		LI(ac.posStart); LI(ac.startLen); LB(ac.cancelAtStartPos); LB(ac.autoHide); LB(ac.dropRestOfWord);
		LI(N(ac.ignoreCaseBehaviour)); LI(N(ac.autoSort));
		const OracleListBox *list = static_cast<const OracleListBox *>(ac.lb.get());
		LB(list->Created()); LI(N(list->items.size())); LI(list->selection);
		LB(ct.inCallTipMode); LB(ct.wCallTip.Created()); LI(ct.posStartCallTip); LI(ct.clickPlace); LI(ct.codePage); LB(ct.UseStyleCallTip());
		LColour(ct.colourBG); LColour(ct.colourUnSel); LColour(ct.colourSel);
		const LexInterface *lexer = pdoc->GetLexInterface();
		LB(lexer != nullptr); LB(lexer && lexer->UseContainerLexing());
	}
#endif

	void LogState() override {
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
		// The private state, as ORACLE_BASE::private_state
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
#ifdef ORACLE_POPUPS
		LogPopups();
#endif
	}
};
