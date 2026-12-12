// Oracle for the Rust port of Scintilla's EditView and MarginView (src/sci/edit_view.rs
// and its modules, src/sci/margin_view.rs). EditView.cxx, MarginView.cxx, EditModel.cxx
// and ContractionState.cxx are compiled unchanged into the view oracle archive with
// everything native_sci_view_oracle.cxx already drives there. Only the way MinGW builds
// start layout threads differs, see native_sci_edit_view_original.cxx.
//
// A script is a list of operations on one document, view style, model, EditView and
// MarginView: some set state the way Editor does, others ask for positions, wrap, paint
// or print. tests/sci_edit_view_oracle_reference.rs runs the same scripts on the Rust
// port and compares the logs bit for bit. Both sides draw on the recording surface of
// the view oracle, so every surface call and its arguments is part of the log. Keep the
// two in step.
//
// Scintilla is Copyright 1998-2024 by Neil Hodgson <neilh@scintilla.org>; its
// License.txt describes the conditions under which it may be distributed.

#include "native_sci_view_oracle.cxx"

#include "ScintillaStructures.h"

#include "scintilla/src/EditModel.h"
#include "scintilla/src/MarginView.h"
#include "scintilla/src/EditView.h"

namespace {

unsigned int surfaceFeatures = ~0U;
bool quietMeasuring = false;

// A platform's layout of a screen line: left to right, but ranges longer than two bytes
// are reported as two intervals with the later one first, as reordered text would be.
class FakeScreenLineLayout : public IScreenLineLayout {
	std::vector<XYPOSITION> x;
public:
	explicit FakeScreenLineLayout(const IScreenLine *screenLine) {
		const std::string_view text = screenLine->Text();
		LText(text); LI(static_cast<int64_t>(screenLine->Length())); LI(static_cast<int64_t>(screenLine->RepresentationCount()));
		L(screenLine->Width()); L(screenLine->Height()); L(screenLine->TabWidth()); L(screenLine->TabWidthMinimumPixels());
		x.push_back(0.0);
		for (size_t i = 0; i < text.size(); i++) {
			const XYPOSITION width = screenLine->RepresentationWidth(i);
			const Font *font = screenLine->FontOfPosition(i);
			L(width); L(FontId(font));
			if (width > 0.0)
				x.push_back(x.back() + width);
			else if (text[i] == '\t')
				x.push_back(screenLine->TabPositionAfter(x.back()));
			else
				x.push_back(x.back() + ByteWidth(MetricsOf(font), static_cast<unsigned char>(text[i])));
		}
	}
	size_t PositionFromX(XYPOSITION xDistance, bool charPosition) override {
		L(17); L(xDistance); LI(charPosition);
		for (size_t i = 0; i + 1 < x.size(); i++) {
			if (xDistance < (charPosition ? x[i + 1] : (x[i] + x[i + 1]) / 2.0))
				return i;
		}
		return x.size() - 1;
	}
	XYPOSITION XFromPosition(size_t caretPosition) override {
		L(18); LI(static_cast<int64_t>(caretPosition));
		return x[std::min(caretPosition, x.size() - 1)];
	}
	std::vector<Interval> FindRangeIntervals(size_t start, size_t end) override {
		L(19); LI(static_cast<int64_t>(start)); LI(static_cast<int64_t>(end));
		const size_t first = std::min(start, x.size() - 1);
		const size_t last = std::min(end, x.size() - 1);
		if (last > first + 2) {
			const size_t middle = (first + last) / 2;
			return { Interval{ x[middle], x[last] }, Interval{ x[first], x[middle] } };
		}
		return { Interval{ x[first], x[last] } };
	}
};

class EditViewSurface : public RecordingSurface {
public:
	std::unique_ptr<Surface> AllocatePixMap(int width, int height) override {
		L(102); LI(width); LI(height);
		return std::make_unique<EditViewSurface>();
	}
	int SupportsFeature(Supports feature) noexcept override {
		if (!quietMeasuring) {	// Asked by each thread that lays out
			L(105); LI(static_cast<int>(feature));
		}
		return (surfaceFeatures >> static_cast<int>(feature)) & 1;
	}
	std::unique_ptr<IScreenLineLayout> Layout(const IScreenLine *screenLine) override {
		L(16);
		return std::make_unique<FakeScreenLineLayout>(screenLine);
	}
	// With several layout threads the order of these calls is not determined, so they
	// are left out of the log, which is not shared between threads.
	static void MeasureQuietly(const Font *font_, std::string_view text, XYPOSITION *positions) {
		const Metrics m = MetricsOf(font_);
		double x = 0.0;
		for (size_t i = 0; i < text.size(); i++) {
			x += ByteWidth(m, static_cast<unsigned char>(text[i]));
			positions[i] = x;
		}
	}
	void MeasureWidths(const Font *font_, std::string_view text, XYPOSITION *positions) override {
		if (quietMeasuring)
			MeasureQuietly(font_, text, positions);
		else
			Measure(23, font_, text, positions);
	}
	void MeasureWidthsUTF8(const Font *font_, std::string_view text, XYPOSITION *positions) override {
		if (quietMeasuring)
			MeasureQuietly(font_, text, positions);
		else
			Measure(28, font_, text, positions);
	}
};

void CustomTabArrow(Surface *, PRectangle rcTab, int ymid, const ViewStyle &vsDraw, Stroke stroke) {
	L(200); LRect(rcTab); LI(ymid); LI(vsDraw.lineHeight); LColour(stroke.colour); L(stroke.width);
}

void CustomWrapMarker(Surface *, PRectangle rcPlace, bool isEndMarker, ColourRGBA wrapColour) {
	L(201); LRect(rcPlace); LI(isEndMarker); LColour(wrapColour);
}

class OracleModel : public EditModel {
public:
	Sci::Line topLine = 0;
	Point origin;
	Sci::Line linesOnScreen = 10;
	Sci::Line TopLineOfMain() const noexcept override { return topLine; }
	Point GetVisibleOriginInMain() const override { return origin; }
	Sci::Line LinesOnScreen() const override { return linesOnScreen; }
};

void LSelectionPosition(SelectionPosition sp) { LI(sp.Position()); LI(sp.VirtualSpace()); }

class EditViewRun {
	Script &s;
	OracleModel model;
	ViewStyle vs;
	EditView view;
	MarginView marginView;
	EditViewSurface surfaceWindow;
	bool nullSurface = false;

	// As Editor::InvalidateStyleData with the pixmaps dropped.
	void InvalidateStyleData() {
		view.DropGraphics();
		marginView.DropGraphics();
		view.llc.Invalidate(LineLayout::ValidLevel::invalid);
		view.posCache->Clear();
	}
	void TextChanged() {
		view.llc.Invalidate(LineLayout::ValidLevel::checkTextAndStyle);
	}
	// As Editor::NotifyModified for changes in the number of lines.
	void LinesChanged(Sci::Position position, Sci::Line linesAdded) {
		if (linesAdded == 0)
			return;
		Sci::Line lineOfPos = model.pdoc->SciLineFromPosition(position);
		if (position > model.pdoc->LineStart(lineOfPos))
			lineOfPos++;
		if (linesAdded > 0)
			model.pcs->InsertLines(lineOfPos, linesAdded);
		else
			model.pcs->DeleteLines(lineOfPos, -linesAdded);
		view.LinesAddedOrRemoved(lineOfPos, linesAdded);
	}
	Surface *Window() {
		return nullSurface ? nullptr : &surfaceWindow;
	}

	void SetStyle(int op) {
		switch (op) {
		case 0: {
			Style &style = vs.styles[s.Int()];
			style.size = s.Int();
			style.weight = static_cast<FontWeight>(s.Int());
			style.italic = s.B();
			style.fore = s.Colour();
			style.back = s.Colour();
			style.eolFilled = s.B();
			style.underline = s.B();
			style.caseForce = static_cast<Style::CaseForce>(s.Int());
			style.visible = s.B();
			style.hotspot = s.B();
			style.checkMonospaced = s.B();
			const std::string representation(s.T());
			memset(style.invisibleRepresentation, 0, sizeof(style.invisibleRepresentation));
			memcpy(style.invisibleRepresentation, representation.data(), std::min(representation.size(), sizeof(style.invisibleRepresentation) - 1));
			break;
		}
		case 1: {
			const int index = s.Int();
			const std::string name(s.T());
			vs.SetStyleFontName(index, name.c_str());
			break;
		}
		case 2: {
			MarginStyle &margin = vs.ms[s.Int()];
			margin.style = static_cast<MarginType>(s.Int());
			margin.width = s.Int();
			margin.mask = s.Int();
			margin.back = s.Colour();
			break;
		}
		case 3: {
			LineMarker &marker = vs.markers[s.Int()];
			marker.markType = static_cast<MarkerSymbol>(s.Int());
			marker.fore = s.Colour();
			marker.back = s.Colour();
			marker.backSelected = s.Colour();
			marker.layer = static_cast<Layer>(s.Int());
			marker.alpha = static_cast<Alpha>(s.Int());
			marker.strokeWidth = s.R();
			break;
		}
		case 4: {
			Indicator &indicator = vs.indicators[s.Int()];
			indicator.sacNormal.style = static_cast<IndicatorStyle>(s.Int());
			indicator.sacNormal.fore = s.Colour();
			indicator.sacHover.style = static_cast<IndicatorStyle>(s.Int());
			indicator.sacHover.fore = s.Colour();
			indicator.under = s.B();
			indicator.fillAlpha = s.Int();
			indicator.outlineAlpha = s.Int();
			indicator.attributes = static_cast<IndicFlag>(s.Int());
			indicator.strokeWidth = s.R();
			break;
		}
		case 5: {
			const Element element = static_cast<Element>(s.Int());
			vs.SetElementColour(element, s.Colour());
			break;
		}
		case 6: vs.ResetElement(static_cast<Element>(s.Int())); break;
		case 7:
			vs.selection.visible = s.B();
			vs.selection.layer = static_cast<Layer>(s.Int());
			vs.selection.eolFilled = s.B();
			break;
		case 8:
			vs.caret.style = static_cast<CaretStyle>(s.Int());
			vs.caret.width = s.Int();
			vs.caretLine.layer = static_cast<Layer>(s.Int());
			vs.caretLine.alwaysShow = s.B();
			vs.caretLine.subLine = s.B();
			vs.caretLine.frame = s.Int();
			break;
		case 9:
			vs.viewWhitespace = static_cast<WhiteSpace>(s.Int());
			vs.tabDrawMode = static_cast<TabDrawMode>(s.Int());
			vs.whitespaceSize = s.Int();
			vs.viewIndentationGuides = static_cast<IndentView>(s.Int());
			vs.viewEOL = s.B();
			break;
		case 10:
			vs.SetWrapState(static_cast<Wrap>(s.Int()));
			vs.SetWrapVisualFlags(static_cast<WrapVisualFlag>(s.Int()));
			vs.SetWrapVisualFlagsLocation(static_cast<WrapVisualLocation>(s.Int()));
			vs.SetWrapVisualStartIndent(s.Int());
			vs.SetWrapIndentMode(static_cast<WrapIndentMode>(s.Int()));
			break;
		case 11: {
			vs.edgeState = static_cast<EdgeVisualStyle>(s.Int());
			vs.theEdge.column = s.Int();
			vs.theEdge.colour = s.Colour();
			vs.theMultiEdge.clear();
			const int edges = s.Int();
			for (int i = 0; i < edges; i++) {
				const int column = s.Int();
				vs.AddMultiEdge(column, s.Colour());
			}
			break;
		}
		case 12:
			vs.annotationVisible = static_cast<AnnotationVisible>(s.Int());
			vs.annotationStyleOffset = s.Int();
			vs.eolAnnotationVisible = static_cast<EOLAnnotationVisible>(s.Int());
			vs.eolAnnotationStyleOffset = s.Int();
			vs.marginStyleOffset = s.Int();
			break;
		case 13:
			vs.braceHighlightIndicatorSet = s.B();
			vs.braceHighlightIndicator = s.Int();
			vs.braceBadLightIndicatorSet = s.B();
			vs.braceBadLightIndicator = s.Int();
			break;
		case 14:
			vs.extraAscent = s.Int();
			vs.extraDescent = s.Int();
			vs.zoomLevel = s.Int();
			vs.marginNumberPadding = s.Int();
			vs.ctrlCharPadding = s.Int();
			vs.lastSegItalicsOffset = s.Int();
			vs.controlCharSymbol = s.Int();
			break;
		case 15:
			vs.marginInside = s.B();
			vs.leftMarginWidth = s.Int();
			vs.rightMarginWidth = s.Int();
			break;
		case 16: {
			const bool colourSet = s.B();
			const ColourRGBA colour = s.Colour();
			const bool highlightSet = s.B();
			const ColourRGBA highlight = s.Colour();
			vs.foldmarginColour.reset();
			vs.foldmarginHighlightColour.reset();
			if (colourSet)
				vs.foldmarginColour = colour;
			if (highlightSet)
				vs.foldmarginHighlightColour = highlight;
			vs.hotspotUnderline = s.B();
			break;
		}
		case 17: {
			// Refresh realises fonts in the order of its font map, which the original keys
			// by name address, so only its result is compared here.
			const size_t before = logValues.size();
			InvalidateStyleData();
			NameNamelessStyles(vs);
			vs.Refresh(surfaceWindow, model.pdoc->tabInChars);
			logValues.resize(before);
			LI(vs.lineHeight); LI(vs.fixedColumnWidth); LI(vs.textStart); LI(vs.maskInLine);
			break;
		}
		default:
			break;
		}
	}

	void ChangeDocument(int op) {
		Document *pdoc = model.pdoc;
		switch (op) {
		case 30: {
			const Sci::Position position = s.I();
			const std::string_view text = s.T();
			const Sci::Line lines = pdoc->LinesTotal();
			pdoc->InsertString(position, text);
			LinesChanged(position, pdoc->LinesTotal() - lines);
			break;
		}
		case 31: {
			const Sci::Position position = s.I();
			const Sci::Position length = s.I();
			const Sci::Line lines = pdoc->LinesTotal();
			pdoc->DeleteChars(position, length);
			LinesChanged(position, pdoc->LinesTotal() - lines);
			break;
		}
		case 32: {
			pdoc->StartStyling(s.I());
			const std::string_view styles = s.T();
			pdoc->SetStyles(styles.size(), styles.data());
			break;
		}
		case 33: { const Sci::Line line = s.I(); pdoc->SetLevel(line, s.Int()); break; }
		case 34: { const Sci::Line line = s.I(); pdoc->AddMark(line, s.Int()); break; }
		case 35:
		case 37: {
			const Sci::Line line = s.I();
			const std::string text(s.T());
			const int kind = s.Int();
			const int style = s.Int();
			const std::string_view styles = s.T();
			const unsigned char *bytes = reinterpret_cast<const unsigned char *>(styles.data());
			if (op == 35) {
				pdoc->AnnotationSetText(line, text.c_str());
				if (kind == 1)
					pdoc->AnnotationSetStyle(line, style);
				else if (kind == 2)
					pdoc->AnnotationSetStyles(line, bytes);
			} else {
				pdoc->MarginSetText(line, text.c_str());
				if (kind == 1)
					pdoc->MarginSetStyle(line, style);
				else if (kind == 2)
					pdoc->MarginSetStyles(line, bytes);
			}
			break;
		}
		case 36: {
			const Sci::Line line = s.I();
			const std::string text(s.T());
			pdoc->EOLAnnotationSetText(line, text.c_str());
			pdoc->EOLAnnotationSetStyle(line, s.Int());
			break;
		}
		case 38: {
			pdoc->DecorationSetCurrentIndicator(s.Int());
			const Sci::Position position = s.I();
			const int value = s.Int();
			pdoc->DecorationFillRange(position, value, s.I());
			break;
		}
		case 39: { const Sci::Line line = s.I(); pdoc->SetLineState(line, s.Int()); break; }
		case 40:
			switch (s.Int()) {
			case 0: pdoc->SetUndoCollection(s.B()); break;
			case 1: pdoc->ChangeHistorySet(s.B()); break;
			case 2: pdoc->SetSavePoint(); break;
			case 3:
				pdoc->Undo();
				model.pcs->Clear();
				model.pcs->InsertLines(0, pdoc->LinesTotal() - 1);
				view.ClearAllTabstops();
				break;
			case 4: pdoc->BeginUndoAction(); break;
			case 5: pdoc->EndUndoAction(); break;
			case 6: pdoc->DeleteUndoHistory(); break;
			default: break;
			}
			break;
		case 41:
			pdoc->tabInChars = s.Int();
			pdoc->indentInChars = s.Int();
			break;
		case 42:
			pdoc->SetDBCSCodePage(s.Int());
			pdoc->SetLineEndTypesAllowed(static_cast<LineEndType>(s.Int()));
			model.reprs->SetDefaultRepresentations(pdoc->dbcsCodePage);
			break;
		default:
			break;
		}
		TextChanged();
	}

	void ChangeModel(int op) {
		switch (op) {
		case 60:
			model.inOverstrike = s.B();
			model.xOffset = s.Int();
			model.caret.active = s.B();
			model.caret.on = s.B();
			model.hasFocus = s.B();
			model.primarySelection = s.B();
			model.trackLineWidth = s.B();
			break;
		case 61: { const Sci::Position position = s.I(); model.posDrag = SelectionPosition(position, s.I()); break; }
		case 62:
			model.braces[0] = s.I();
			model.braces[1] = s.I();
			model.bracesMatchStyle = s.Int();
			model.highlightGuideColumn = s.Int();
			break;
		case 63: {
			const Selection::SelTypes selType = static_cast<Selection::SelTypes>(s.Int());
			const SelectionFromScript selection(s);
			model.sel = selection.sel;
			model.sel.selType = selType;
			break;
		}
		case 64:
			model.bidirectional = static_cast<Bidirectional>(s.Int());
			InvalidateStyleData();
			break;
		case 65: {
			model.foldFlags = static_cast<FoldFlag>(s.Int());
			model.foldDisplayTextStyle = static_cast<FoldDisplayTextStyle>(s.Int());
			const std::string text(s.T());
			model.SetDefaultFoldDisplayText(text.c_str());
			break;
		}
		case 66: {
			const int kind = s.Int();
			const Sci::Line line = s.I();
			if (kind == 0) {
				const Sci::Line lineEnd = s.I();
				model.pcs->SetVisible(line, lineEnd, s.B());
			} else if (kind == 1) {
				model.pcs->SetExpanded(line, s.B());
			} else if (kind == 2) {
				const std::string text(s.T());
				model.pcs->SetFoldDisplayText(line, text.c_str());
			} else if (kind == 3) {
				model.pcs->SetHeight(line, s.Int());
			} else {
				model.pcs->ShowAll();
			}
			break;
		}
		case 67: {
			const Sci::Position start = s.I();
			model.hotspot = ForwardRange(start, s.I());
			model.hotspotSingleLine = s.B();
			model.hoverIndicatorPos = s.I();
			model.changeHistoryOption = static_cast<ChangeHistoryOption>(s.Int());
			break;
		}
		case 68:
			model.wrapWidth = s.Int();
			view.llc.Invalidate(LineLayout::ValidLevel::positions);
			break;
		case 69: {
			const int kind = s.Int();
			const std::string_view bytes = s.T();
			if (kind == 0)
				model.reprs->SetRepresentation(bytes, s.T());
			else if (kind == 1)
				model.reprs->SetRepresentationAppearance(bytes, static_cast<RepresentationAppearance>(s.Int()));
			else if (kind == 2)
				model.reprs->SetRepresentationColour(bytes, s.Colour());
			else if (kind == 3)
				model.reprs->ClearRepresentation(bytes);
			else
				model.reprs->SetDefaultRepresentations(model.pdoc->dbcsCodePage);
			InvalidateStyleData();
			break;
		}
		case 70: {
			model.topLine = s.I();
			const double x = s.R();
			model.origin = Point(x, s.R());
			model.linesOnScreen = s.I();
			break;
		}
		default:
			break;
		}
	}

	void ChangeView(int op) {
		switch (op) {
		case 80: {
			LI(view.SetPhasesDraw(s.Int()));
			view.bufferedDraw = s.B();
			const int threads = s.Int();
			view.SetLayoutThreads(threads);
			quietMeasuring = threads > 1;
			view.additionalCaretsBlink = s.B();
			view.additionalCaretsVisible = s.B();
			view.imeCaretBlockOverride = s.B();
			view.drawOverstrikeCaret = s.B();
			LI(view.LinesOverlap());
			break;
		}
		case 81: {
			const int kind = s.Int();
			const Sci::Line line = s.I();
			const int x = s.Int();
			if (kind == 0)
				LI(view.AddTabstop(line, x));
			else if (kind == 1)
				LI(view.ClearTabstops(line));
			else if (kind == 2)
				view.ClearAllTabstops();
			LI(view.GetNextTabstop(line, x));
			L(view.NextTabstopPos(line, x * 0.75, 37.5));
			view.llc.Invalidate(LineLayout::ValidLevel::positions);
			break;
		}
		case 82:
			view.llc.SetLevel(static_cast<LineCache>(s.Int()));
			view.posCache->SetSize(static_cast<size_t>(s.I()));
			if (s.B())
				view.InvalidateSingles();
			break;
		case 83:
			view.printParameters.magnification = s.Int();
			view.printParameters.colourMode = static_cast<PrintOption>(s.Int());
			view.printParameters.wrapState = static_cast<Wrap>(s.Int());
			break;
		case 84:
			view.customDrawTabArrow = s.B() ? CustomTabArrow : nullptr;
			view.customDrawWrapMarker = s.B() ? CustomWrapMarker : nullptr;
			marginView.customDrawWrapMarker = s.B() ? CustomWrapMarker : nullptr;
			view.tabArrowHeight = s.Int();
			view.tabWidthMinimumPixels = s.Int();
			surfaceFeatures = static_cast<unsigned int>(s.I());
			pixelDivisions = s.Int();
			break;
		case 85:
			marginView.highlightDelimiter.SetEnabled(s.B());
			marginView.wrapMarkerPaddingRight = s.Int();
			break;
		case 86: nullSurface = s.B(); break;
		case 87: view.LinesAddedOrRemoved(s.I(), s.I()); break;
		default:
			break;
		}
	}

	void LogLineLayout(Sci::Line line, int width) {
		std::shared_ptr<LineLayout> ll = view.RetrieveLineLayout(line, model);
		view.LayoutLine(model, &surfaceWindow, vs, ll.get(), width);
		LI(static_cast<int>(ll->validity)); LI(ll->lines); LI(ll->numCharsInLine); LI(ll->numCharsBeforeEOL);
		LI(ll->widthLine); L(ll->wrapIndent); LI(ll->xHighlightGuide); LI(ll->edgeColumn);
		for (int i = 0; i <= ll->numCharsInLine; i++) {
			L(ll->GetPosition(i)); LI(static_cast<unsigned char>(ll->chars[i])); LI(ll->styles[i]);
		}
		for (int i = 0; i <= ll->lines; i++)
			LI(ll->LineStart(i));
	}

	// As Editor::WrapOneLine for every line.
	void WrapAll() {
		for (Sci::Line line = 0; line < model.pdoc->LinesTotal(); line++) {
			std::shared_ptr<LineLayout> ll = view.RetrieveLineLayout(line, model);
			view.LayoutLine(model, &surfaceWindow, vs, ll.get(), model.wrapWidth);
			int height = ll->lines;
			if (vs.annotationVisible != AnnotationVisible::Hidden)
				height += model.pdoc->AnnotationLines(line);
			LI(height);
			LI(model.pcs->SetHeight(line, height));
		}
		LI(model.pcs->LinesDisplayed());
	}

	void Ask(int op) {
		switch (op) {
		case 100: WrapAll(); break;
		case 101: {
			const Sci::Position position = s.I();
			const SelectionPosition pos(position, s.I());
			const Sci::Line topLine = s.I();
			const PointEnd pe = static_cast<PointEnd>(s.Int());
			const Point pt = view.LocationFromPosition(Window(), model, pos, topLine, vs, pe, s.Rect());
			L(pt.x); L(pt.y);
			break;
		}
		case 102: {
			const Range range = view.RangeDisplayLine(Window(), model, s.I(), vs);
			LI(range.start); LI(range.end);
			break;
		}
		case 103: {
			const double x = s.R();
			const PointDocument pt(x, s.R());
			const bool canReturnInvalid = s.B();
			const bool charPosition = s.B();
			const bool virtualSpace = s.B();
			LSelectionPosition(view.SPositionFromLocation(Window(), model, pt, canReturnInvalid, charPosition, virtualSpace, vs, s.Rect()));
			break;
		}
		case 104: {
			const Sci::Line line = s.I();
			LSelectionPosition(view.SPositionFromLineX(Window(), model, line, s.Int(), vs));
			break;
		}
		case 105: LI(view.DisplayFromPosition(Window(), model, s.I(), vs)); break;
		case 106: {
			const Sci::Position position = s.I();
			LI(view.StartEndDisplayLine(Window(), model, position, s.B(), vs));
			break;
		}
		case 107: {
			const PRectangle rcArea = s.Rect();
			const PRectangle rcClient = s.Rect();
			view.RefreshPixMaps(&surfaceWindow, vs);
			if (view.bufferedDraw && !view.pixmapLine)
				view.pixmapLine = surfaceWindow.AllocatePixMap(static_cast<int>(rcClient.Width()), vs.lineHeight);
			view.PaintText(&surfaceWindow, model, vs, rcArea, rcClient);
			LI(view.lineWidthMaxSeen); LI(view.pixmapLine != nullptr);
			break;
		}
		case 108: {
			const Sci::Line topLine = s.I();
			const PRectangle rc = s.Rect();
			const PRectangle rcMargin = s.Rect();
			marginView.RefreshPixMaps(&surfaceWindow, vs);
			marginView.PaintMargin(&surfaceWindow, topLine, rc, rcMargin, model, vs);
			break;
		}
		case 109: {
			const bool draw = s.B();
			CharacterRangeFull chrg {};
			chrg.cpMin = static_cast<Sci_Position>(s.I());
			chrg.cpMax = static_cast<Sci_Position>(s.I());
			Rectangle rc {};
			rc.left = s.Int(); rc.top = s.Int(); rc.right = s.Int(); rc.bottom = s.Int();
			EditViewSurface surface;
			EditViewSurface surfaceMeasure;
			LI(view.FormatRange(draw, chrg, rc, &surface, &surfaceMeasure, model, vs));
			break;
		}
		case 110: { const Sci::Line line = s.I(); LogLineLayout(line, s.Int()); break; }
		case 111: {
			// The styled text helpers on their own.
			const std::string_view text = s.T();
			const bool multiple = s.B();
			const int style = s.Int();
			const std::string_view styles = s.T();
			const StyledText st(text.size(), text.data(), multiple, style, reinterpret_cast<const unsigned char *>(styles.data()));
			const int offset = s.Int();
			const bool valid = ValidStyledText(vs, offset, st);
			LI(valid);
			const DrawPhase phase = static_cast<DrawPhase>(s.Int());
			const PRectangle rc = s.Rect();
			const size_t start = static_cast<size_t>(s.I());
			const size_t length = static_cast<size_t>(s.I());
			if (valid) {
				LI(WidestLineWidth(&surfaceWindow, vs, offset, st));
				DrawStyledText(&surfaceWindow, vs, offset, rc, st, start, length, phase);
			}
			DrawTextNoClipPhase(&surfaceWindow, rc, vs.styles[style], rc.top + 3.5, text, phase);
			break;
		}
		default:
			break;
		}
	}

public:
	explicit EditViewRun(Script &s_) : s(s_) {
		model.reprs->SetDefaultRepresentations(model.pdoc->dbcsCodePage);
	}

	void Run() {
		while (s.iInt < s.nInts) {
			const int op = s.Int();
			LI(-1000 - op);
			if (op < 30)
				SetStyle(op);
			else if (op < 60)
				ChangeDocument(op);
			else if (op < 80)
				ChangeModel(op);
			else if (op < 100)
				ChangeView(op);
			else
				Ask(op);
		}
	}
};

}

extern "C" {

// Runs one script and returns 0, or 1 when the original threw. The log is read with
// notex_view_oracle_log.
int notex_edit_view_oracle_run(const int64_t *ints, size_t nInts, const double *reals, size_t nReals, const char *text, size_t nText) {
	logValues.clear();
	allocations.clear();
	defaultFontName = "Verdana";
	defaultFontSize = 8;
	pixelDivisions = 1;
	surfaceFeatures = ~0U;
	quietMeasuring = false;
	Script s { ints, nInts, 0, reals, nReals, 0, text, nText, 0 };
	try {
		EditViewRun run(s);
		run.Run();
	} catch (const std::exception &) {
		return 1;
	}
	allocations = SortedAllocations();
	return 0;
}

}
