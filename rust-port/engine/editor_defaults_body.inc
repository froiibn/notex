
 std::array<int64_t,64>defaults;notex_editor_defaults(defaults.data());
static_assert(static_cast<int64_t>(Technology::Default)==0);
static_assert(static_cast<int64_t>(CursorShape::Normal)==-1);
static_assert(static_cast<int64_t>(Status::Ok)==0);
static_assert(static_cast<int64_t>(TimeForever)==10000000);
static_assert(static_cast<int64_t>(DragDrop::none)==0);
static_assert(static_cast<int64_t>(Sci::invalidPosition)==-1);
static_assert(static_cast<int64_t>(TextUnit::character)==0);
static_assert(static_cast<int>(CaretPolicy::Slop|CaretPolicy::Even)==9&&static_cast<int>(CaretPolicy::Even)==8);
static_assert(static_cast<int64_t>(CaretSticky::Off)==0);
static_assert(static_cast<int64_t>(MarginOption::None)==0);
static_assert(static_cast<int64_t>(MultiPaste::Once)==0);
static_assert(static_cast<int64_t>(VirtualSpace::None)==0);
static_assert(static_cast<int64_t>(FindOption::None)==0);
static_assert(static_cast<int64_t>(Update::None)==0);
static_assert(static_cast<int64_t>(PaintState::notPainting)==0);
static_assert(static_cast<int64_t>(IdleStyling::None)==0);
static_assert(static_cast<int64_t>(ModificationFlags::EventMaskAll)==8388607);
static_assert(static_cast<int64_t>(AutomaticFold::None)==0);

	ctrlID=static_cast<decltype(ctrlID)>(defaults[0]);

	stylesValid=static_cast<decltype(stylesValid)>(defaults[1]);
	technology=static_cast<decltype(technology)>(defaults[2]);
	scaleRGBAImage=static_cast<decltype(scaleRGBAImage)>(defaults[3]);

	cursorMode=static_cast<decltype(cursorMode)>(defaults[4]);

	errorStatus=static_cast<decltype(errorStatus)>(defaults[5]);
	mouseDownCaptures=static_cast<decltype(mouseDownCaptures)>(defaults[6]);
	mouseWheelCaptures=static_cast<decltype(mouseWheelCaptures)>(defaults[7]);

	lastClickTime=static_cast<decltype(lastClickTime)>(defaults[8]);
	doubleClickCloseThreshold=Point(defaults[9],defaults[10]);
	dwellDelay=static_cast<decltype(dwellDelay)>(defaults[11]);
	ticksToDwell=static_cast<decltype(ticksToDwell)>(defaults[12]);
	dwelling=static_cast<decltype(dwelling)>(defaults[13]);
	ptMouseLast.x=static_cast<decltype(ptMouseLast.x)>(defaults[14]);
	ptMouseLast.y=static_cast<decltype(ptMouseLast.y)>(defaults[15]);
	dragDropEnabled=static_cast<decltype(dragDropEnabled)>(defaults[16]);
	inDragDrop=static_cast<decltype(inDragDrop)>(defaults[17]);
	dropWentOutside=static_cast<decltype(dropWentOutside)>(defaults[18]);
	posDrop=SelectionPosition(defaults[19]);
	hotSpotClickPos=static_cast<decltype(hotSpotClickPos)>(defaults[20]);
	selectionUnit=static_cast<decltype(selectionUnit)>(defaults[21]);

	lastXChosen=static_cast<decltype(lastXChosen)>(defaults[22]);
	lineAnchorPos=static_cast<decltype(lineAnchorPos)>(defaults[23]);
	originalAnchorPos=static_cast<decltype(originalAnchorPos)>(defaults[24]);
	wordSelectAnchorStartPos=static_cast<decltype(wordSelectAnchorStartPos)>(defaults[25]);
	wordSelectAnchorEndPos=static_cast<decltype(wordSelectAnchorEndPos)>(defaults[26]);
	wordSelectInitialCaretPos=static_cast<decltype(wordSelectInitialCaretPos)>(defaults[27]);

	caretPolicies.x={static_cast<Scintilla::CaretPolicy>(defaults[28]),defaults[29]};
	caretPolicies.y={static_cast<Scintilla::CaretPolicy>(defaults[30]),defaults[31]};

	visiblePolicy={static_cast<uintptr_t>(defaults[32]),defaults[33]};

	searchAnchor=static_cast<decltype(searchAnchor)>(defaults[34]);

	xCaretMargin=static_cast<decltype(xCaretMargin)>(defaults[35]);
	horizontalScrollBarVisible=static_cast<decltype(horizontalScrollBarVisible)>(defaults[36]);
	scrollWidth=static_cast<decltype(scrollWidth)>(defaults[37]);
	verticalScrollBarVisible=static_cast<decltype(verticalScrollBarVisible)>(defaults[38]);
	endAtLastLine=static_cast<decltype(endAtLastLine)>(defaults[39]);
	caretSticky=static_cast<decltype(caretSticky)>(defaults[40]);
	marginOptions=static_cast<decltype(marginOptions)>(defaults[41]);
	mouseSelectionRectangularSwitch=static_cast<decltype(mouseSelectionRectangularSwitch)>(defaults[42]);
	multipleSelection=static_cast<decltype(multipleSelection)>(defaults[43]);
	additionalSelectionTyping=static_cast<decltype(additionalSelectionTyping)>(defaults[44]);
	multiPasteMode=static_cast<decltype(multiPasteMode)>(defaults[45]);
	virtualSpaceOptions=static_cast<decltype(virtualSpaceOptions)>(defaults[46]);

	targetRange = SelectionSegment();
	searchFlags=static_cast<decltype(searchFlags)>(defaults[47]);

	topLine=static_cast<decltype(topLine)>(defaults[48]);
	posTopLine=static_cast<decltype(posTopLine)>(defaults[49]);

	lengthForEncode=static_cast<decltype(lengthForEncode)>(defaults[50]);

	needUpdateUI=static_cast<decltype(needUpdateUI)>(defaults[51]);
	ContainerNeedsUpdate(Update::Content);

	paintState=static_cast<decltype(paintState)>(defaults[52]);
	paintAbandonedByStyling=static_cast<decltype(paintAbandonedByStyling)>(defaults[53]);
	paintingAllText=static_cast<decltype(paintingAllText)>(defaults[54]);
	willRedrawAll=static_cast<decltype(willRedrawAll)>(defaults[55]);
	idleStyling=static_cast<decltype(idleStyling)>(defaults[56]);
	needIdleStyling=static_cast<decltype(needIdleStyling)>(defaults[57]);

	modEventMask=static_cast<decltype(modEventMask)>(defaults[58]);
	commandEvents=static_cast<decltype(commandEvents)>(defaults[59]);

	pdoc->AddWatcher(this, nullptr);

	recordingMacro=static_cast<decltype(recordingMacro)>(defaults[60]);
	foldAutomatic=static_cast<decltype(foldAutomatic)>(defaults[61]);

	insideWrapScroll=static_cast<decltype(insideWrapScroll)>(defaults[62]);

	convertPastes=static_cast<decltype(convertPastes)>(defaults[63]);

	SetRepresentations();
