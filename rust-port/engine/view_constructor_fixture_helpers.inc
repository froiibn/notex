MarginStyle::MarginStyle(MarginType style_, int width_, int mask_) noexcept :
	style(style_), width(width_), mask(mask_) {
}
void ViewStyle::ResetDefaultStyle() {
	styles[StyleDefault] = Style(fontNames.Save(Platform::DefaultFont()));
}
void ViewStyle::CalculateMarginWidthAndMask() noexcept {
	fixedColumnWidth = marginInside ? leftMarginWidth : 0;
	maskInLine = UINT32_MAX;
	int maskDefinedMarkers = 0;
	for (const MarginStyle &m : ms) {
		fixedColumnWidth += m.width;
		if (m.width > 0)
			maskInLine &= ~m.mask;
		maskDefinedMarkers |= m.mask;
	}
	maskDrawInText = 0;
	for (int markBit = 0; markBit <= MarkerMax; markBit++) {
		const int maskBit = 1U << markBit;
		switch (markers[markBit].markType) {
		case MarkerSymbol::Empty:
			maskInLine &= ~maskBit;
			break;
		case MarkerSymbol::Background:
		case MarkerSymbol::Underline:
			maskInLine &= ~maskBit;
			maskDrawInText |= maskDefinedMarkers & maskBit;
			break;
		default:	// Other marker types do not affect the masks
			break;
		}
	}
	maskDrawWrapped = 0;
	for (int markBit = 0; markBit <= MarkerMax; markBit++) {
		const int maskBit = 1U << markBit;
		switch (markers[markBit].markType) {
		case MarkerSymbol::Bar:
			maskDrawWrapped |= maskBit;
			break;
		default:	// Other marker types do not affect the masks
			break;
		}
	}
}
ViewStyle::~ViewStyle()=default;
void ViewStyle::Initialize(){


	StatementTouch(0);nextExtendedStyle = startExtendedStyles;
	StatementTouch(1);ResetDefaultStyle();

	// There are no image markers by default, so no need for calling CalcLargestMarkerHeight()
	StatementTouch(2);largestMarkerHeight = 0;

	StatementTouch(3);indicators[0] = Indicator(IndicatorStyle::Squiggle, ColourRGBA(0, half, 0));	// Green
	StatementTouch(4);indicators[1] = Indicator(IndicatorStyle::TT, ColourRGBA(0, 0, maximumByte));	// Blue
	StatementTouch(5);indicators[2] = Indicator(IndicatorStyle::Plain, ColourRGBA(maximumByte, 0, 0));	// Red

	// Reverted to origin
	constexpr ColourRGBA revertedToOrigin(0x40, 0xA0, 0xBF);
	// Saved
	constexpr ColourRGBA saved(0x0, 0xA0, 0x0);
	// Modified
	constexpr ColourRGBA modified(0xFF, 0x80, 0x0);
	// Reverted to change
	constexpr ColourRGBA revertedToChange(0xA0, 0xC0, 0x0);

	// Edition indicators
	constexpr size_t indexHistory = static_cast<size_t>(IndicatorNumbers::HistoryRevertedToOriginInsertion);

	// Default indicators are moderately intense so they don't overwhelm text
	constexpr int alphaFill = 30;
	constexpr int alphaOutline = 50;
	StatementTouch(6);indicators[indexHistory+0] = Indicator(IndicatorStyle::CompositionThick, revertedToOrigin, false, alphaFill, alphaOutline);
	StatementTouch(7);indicators[indexHistory+1] = Indicator(IndicatorStyle::Point, revertedToOrigin);
	StatementTouch(8);indicators[indexHistory+2] = Indicator(IndicatorStyle::CompositionThick, saved, false, alphaFill, alphaOutline);
	StatementTouch(9);indicators[indexHistory+3] = Indicator(IndicatorStyle::Point, saved);
	StatementTouch(10);indicators[indexHistory+4] = Indicator(IndicatorStyle::CompositionThick, modified, false, alphaFill, alphaOutline);
	StatementTouch(11);indicators[indexHistory+5] = Indicator(IndicatorStyle::PointTop, modified);
	StatementTouch(12);indicators[indexHistory+6] = Indicator(IndicatorStyle::CompositionThick, revertedToChange, false, alphaFill, alphaOutline);
	StatementTouch(13);indicators[indexHistory+7] = Indicator(IndicatorStyle::Point, revertedToChange);

	// Edition markers
	// Reverted to origin
	constexpr size_t indexHistoryRevertedToOrigin = static_cast<size_t>(MarkerOutline::HistoryRevertedToOrigin);
	StatementTouch(14);markers[indexHistoryRevertedToOrigin].back = revertedToOrigin;
	StatementTouch(15);markers[indexHistoryRevertedToOrigin].fore = revertedToOrigin;
	StatementTouch(16);markers[indexHistoryRevertedToOrigin].markType = MarkerSymbol::Bar;
	// Saved
	constexpr size_t indexHistorySaved = static_cast<size_t>(MarkerOutline::HistorySaved);
	StatementTouch(17);markers[indexHistorySaved].back = saved;
	StatementTouch(18);markers[indexHistorySaved].fore = saved;
	StatementTouch(19);markers[indexHistorySaved].markType = MarkerSymbol::Bar;
	// Modified
	constexpr size_t indexHistoryModified = static_cast<size_t>(MarkerOutline::HistoryModified);
	StatementTouch(20);markers[indexHistoryModified].back = Platform::Chrome();
	StatementTouch(21);markers[indexHistoryModified].fore = modified;
	StatementTouch(22);markers[indexHistoryModified].markType = MarkerSymbol::Bar;
	// Reverted to change
	constexpr size_t indexHistoryRevertedToModified = static_cast<size_t>(MarkerOutline::HistoryRevertedToModified);
	StatementTouch(23);markers[indexHistoryRevertedToModified].back = revertedToChange;
	StatementTouch(24);markers[indexHistoryRevertedToModified].fore = revertedToChange;
	StatementTouch(25);markers[indexHistoryRevertedToModified].markType = MarkerSymbol::Bar;

	StatementTouch(26);technology = Technology::Default;
	StatementTouch(27);indicatorsDynamic = false;
	StatementTouch(28);indicatorsSetFore = false;
	StatementTouch(29);lineHeight = 1;
	StatementTouch(30);lineOverlap = 0;
	StatementTouch(31);maxAscent = 1;
	StatementTouch(32);maxDescent = 1;
	constexpr XYPOSITION defaultWidthChar = 8.F;	// Reasonable initial approximation
	StatementTouch(33);aveCharWidth = defaultWidthChar;
	StatementTouch(34);spaceWidth = defaultWidthChar;
	constexpr int defaultTabSpaces = 8;
	StatementTouch(35);tabWidth = spaceWidth * defaultTabSpaces;

	// Default is for no selection foregrounds
	// Shades of grey for selection backgrounds
	StatementTouch(36);elementBaseColours[Element::SelectionBack] = ColourRGBA::Grey(light);
	constexpr unsigned int veryLight = 0xd7U;
	StatementTouch(37);elementBaseColours[Element::SelectionAdditionalBack] = ColourRGBA::Grey(veryLight);
	constexpr unsigned int halfLight = 0xb0;
	StatementTouch(38);elementBaseColours[Element::SelectionSecondaryBack] = ColourRGBA::Grey(halfLight);
	StatementTouch(39);elementBaseColours[Element::SelectionInactiveBack] = ColourRGBA::Grey(mid, quarter);
	StatementTouch(40);elementAllowsTranslucent.insert({
		Element::SelectionText,
		Element::SelectionBack,
		Element::SelectionAdditionalText,
		Element::SelectionAdditionalBack,
		Element::SelectionSecondaryText,
		Element::SelectionSecondaryBack,
		Element::SelectionInactiveText,
		Element::SelectionInactiveBack,
		Element::SelectionInactiveAdditionalText,
		Element::SelectionInactiveAdditionalBack,
		});

	StatementTouch(41);controlCharSymbol = 0;	/* Draw the control characters */
	StatementTouch(42);controlCharWidth = 0;
	StatementTouch(43);selbar = Platform::Chrome();
	StatementTouch(44);selbarlight = Platform::ChromeHighlight();
	StatementTouch(45);styles[StyleLineNumber].fore = black;
	StatementTouch(46);styles[StyleLineNumber].back = Platform::Chrome();

	StatementTouch(47);elementBaseColours[Element::Caret] = black;
	StatementTouch(48);elementBaseColours[Element::CaretAdditional] = ColourRGBA::Grey(half);
	StatementTouch(49);elementAllowsTranslucent.insert({
		Element::Caret,
		Element::CaretAdditional,
		});

	StatementTouch(50);elementAllowsTranslucent.insert(Element::CaretLineBack);

	StatementTouch(51);someStylesProtected = false;
	StatementTouch(52);someStylesForceCase = false;

	StatementTouch(53);hotspotUnderline = true;
	StatementTouch(54);elementAllowsTranslucent.insert(Element::HotSpotActive);

	StatementTouch(55);leftMarginWidth = 1;
	StatementTouch(56);rightMarginWidth = 1;
	StatementTouch(57);ms[0] = MarginStyle(MarginType::Number);
	constexpr int widthMarks = 16;
	StatementTouch(58);ms[1] = MarginStyle(MarginType::Symbol, widthMarks, ~MaskFolders);
	StatementTouch(59);ms[2] = MarginStyle(MarginType::Symbol);
	StatementTouch(60);marginInside = true;
	StatementTouch(61);CalculateMarginWidthAndMask();
	StatementTouch(62);textStart = marginInside ? fixedColumnWidth : leftMarginWidth;
	StatementTouch(63);zoomLevel = 0;
	StatementTouch(64);viewWhitespace = WhiteSpace::Invisible;
	StatementTouch(65);tabDrawMode = TabDrawMode::LongArrow;
	StatementTouch(66);whitespaceSize = 1;
	StatementTouch(67);elementAllowsTranslucent.insert(Element::WhiteSpace);

	StatementTouch(68);viewIndentationGuides = IndentView::None;
	StatementTouch(69);viewEOL = false;
	StatementTouch(70);extraFontFlag = FontQuality::QualityDefault;
	StatementTouch(71);extraAscent = 0;
	StatementTouch(72);extraDescent = 0;
	StatementTouch(73);marginStyleOffset = 0;
	StatementTouch(74);annotationVisible = AnnotationVisible::Hidden;
	StatementTouch(75);annotationStyleOffset = 0;
	StatementTouch(76);eolAnnotationVisible = EOLAnnotationVisible::Hidden;
	StatementTouch(77);eolAnnotationStyleOffset = 0;
	StatementTouch(78);braceHighlightIndicatorSet = false;
	StatementTouch(79);braceHighlightIndicator = 0;
	StatementTouch(80);braceBadLightIndicatorSet = false;
	StatementTouch(81);braceBadLightIndicator = 0;

	StatementTouch(82);edgeState = EdgeVisualStyle::None;
	StatementTouch(83);theEdge = EdgeProperties(0, ColourRGBA::Grey(light));

	StatementTouch(84);marginNumberPadding = 3;
	StatementTouch(85);ctrlCharPadding = 3; // +3 For a blank on front and rounded edge each side
	StatementTouch(86);lastSegItalicsOffset = 2;

	StatementTouch(87);autocStyle = StyleDefault;

	StatementTouch(88);localeName = localeNameDefault;

}
