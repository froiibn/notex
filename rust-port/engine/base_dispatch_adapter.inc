namespace {
using NotexBaseDispatchCallback=bool (*)(void *,unsigned int,ptrdiff_t,ptrdiff_t *) noexcept;
extern "C" ptrdiff_t notex_base_dispatch(void *,NotexBaseDispatchCallback,int,uintptr_t,ptrdiff_t) noexcept;
float NotexBaseFloatFromBits(unsigned int bits) noexcept {float value;std::memcpy(&value,&bits,sizeof(value));return value;}
unsigned int NotexBaseFloatBits(float value) noexcept {unsigned int bits;std::memcpy(&bits,&value,sizeof(bits));return bits;}
}
sptr_t ScintillaBase::WndProc(Message iMessage,uptr_t wParam,sptr_t lParam){
 std::exception_ptr error;
 auto native=[&](unsigned int operation,ptrdiff_t argument)->ptrdiff_t {
  switch(operation){
case 0:{
#ifdef INCLUDE_DEPRECATED_FEATURES
return 1;
#else
return 0;
#endif
}
case 1:{return Editor::WndProc(iMessage,wParam,lParam);}
case 2:{listType = 0;return 0;}
case 3:{AutoCompleteStart(PositionFromUPtr(wParam), ConstCharPtrFromSPtr(lParam));return 0;}
case 4:{ac.Cancel();return 0;}
case 5:{return ac.Active();}
case 6:{return ac.posStart;}
case 7:{AutoCompleteCompleted(0, CompletionMethods::Command);return 0;}
case 8:{ac.SetSeparator(static_cast<char>(wParam));return 0;}
case 9:{return ac.GetSeparator();}
case 10:{ac.SetStopChars(ConstCharPtrFromSPtr(lParam));return 0;}
case 11:{ac.Select(ConstCharPtrFromSPtr(lParam));return 0;}
case 12:{return AutoCompleteGetCurrent();}
case 13:{return AutoCompleteGetCurrentText(CharPtrFromSPtr(lParam));}
case 14:{ac.cancelAtStartPos = static_cast<bool>(argument);return 0;}
case 15:{return ac.cancelAtStartPos;}
case 16:{ac.SetFillUpChars(ConstCharPtrFromSPtr(lParam));return 0;}
case 17:{ac.chooseSingle = static_cast<bool>(argument);return 0;}
case 18:{return ac.chooseSingle;}
case 19:{ac.ignoreCase = static_cast<bool>(argument);return 0;}
case 20:{return ac.ignoreCase;}
case 21:{ac.ignoreCaseBehaviour = static_cast<CaseInsensitiveBehaviour>(wParam);return 0;}
case 22:{return static_cast<sptr_t>(ac.ignoreCaseBehaviour);}
case 23:{multiAutoCMode = static_cast<MultiAutoComplete>(wParam);return 0;}
case 24:{return static_cast<sptr_t>(multiAutoCMode);}
case 25:{ac.autoSort = static_cast<Ordering>(wParam);return 0;}
case 26:{return static_cast<sptr_t>(ac.autoSort);}
case 27:{listType = static_cast<int>(wParam);return 0;}
case 28:{AutoCompleteStart(0, ConstCharPtrFromSPtr(lParam));return 0;}
case 29:{ac.autoHide = static_cast<bool>(argument);return 0;}
case 30:{return ac.autoHide;}
case 31:{ac.options = static_cast<AutoCompleteOption>(wParam);return 0;}
case 32:{return static_cast<sptr_t>(ac.options);}
case 33:{ac.dropRestOfWord = static_cast<bool>(argument);return 0;}
case 34:{return ac.dropRestOfWord;}
case 35:{ac.lb->SetVisibleRows(static_cast<int>(wParam));return 0;}
case 36:{return ac.lb->GetVisibleRows();}
case 37:{maxListWidth = static_cast<int>(wParam);return 0;}
case 38:{return maxListWidth;}
case 39:{vs.autocStyle = static_cast<int>(wParam);return 0;}
case 40:{InvalidateStyleRedraw();return 0;}
case 41:{return vs.autocStyle;}
case 42:{ac.imageScale=NotexBaseFloatFromBits(static_cast<unsigned int>(argument));return 0;}
case 43:{return NotexBaseFloatBits(ac.imageScale);}
case 44:{ac.lb->RegisterImage(static_cast<int>(wParam), ConstCharPtrFromSPtr(lParam));return 0;}
case 45:{ac.lb->RegisterRGBAImage(static_cast<int>(wParam), static_cast<int>(sizeRGBAImage.x), static_cast<int>(sizeRGBAImage.y),
			ConstUCharPtrFromSPtr(lParam));return 0;}
case 46:{ac.lb->ClearRegisteredImages();return 0;}
case 47:{ac.SetTypesep(static_cast<char>(wParam));return 0;}
case 48:{return ac.GetTypesep();}
case 49:{CallTipShow(LocationFromPosition(wParam),
			ConstCharPtrFromSPtr(lParam));return 0;}
case 50:{ct.CallTipCancel();return 0;}
case 51:{return ct.inCallTipMode;}
case 52:{return ct.posStartCallTip;}
case 53:{ct.posStartCallTip = wParam;return 0;}
case 54:{ct.SetHighlight(wParam, lParam);return 0;}
case 55:{ct.colourBG = ColourRGBA::FromIpRGB(SPtrFromUPtr(wParam));return 0;}
case 56:{vs.styles[StyleCallTip].back = ct.colourBG;return 0;}
case 57:{InvalidateStyleRedraw();return 0;}
case 58:{ct.colourUnSel = ColourRGBA::FromIpRGB(SPtrFromUPtr(wParam));return 0;}
case 59:{vs.styles[StyleCallTip].fore = ct.colourUnSel;return 0;}
case 60:{InvalidateStyleRedraw();return 0;}
case 61:{ct.colourSel = ColourRGBA::FromIpRGB(SPtrFromUPtr(wParam));return 0;}
case 62:{InvalidateStyleRedraw();return 0;}
case 63:{ct.SetTabSize(static_cast<int>(wParam));return 0;}
case 64:{InvalidateStyleRedraw();return 0;}
case 65:{ct.SetPosition(static_cast<bool>(argument));return 0;}
case 66:{InvalidateStyleRedraw();return 0;}
case 67:{displayPopupMenu = static_cast<PopUp>(wParam);return 0;}
case 68:{return DocumentLexState()->GetIdentifier();}
case 69:{DocumentLexState()->SetInstance(static_cast<ILexer5 *>(PtrFromSPtr(lParam)));return 0;}
case 70:{return DocumentLexState()->UseContainerLexing();}
case 71:{pdoc->ModifiedAt(PositionFromUPtr(wParam));return 0;}
case 72:{return pdoc->Length();}
case 73:{NotifyStyleToNeeded(argument);return 0;}
case 74:{DocumentLexState()->Colourise(PositionFromUPtr(wParam),lParam);return 0;}
case 75:{Redraw();return 0;}
case 76:{DocumentLexState()->PropSet(ConstCharPtrFromUPtr(wParam),
		          ConstCharPtrFromSPtr(lParam));return 0;}
case 77:{return StringResult(lParam, DocumentLexState()->PropGet(ConstCharPtrFromUPtr(wParam)));}
case 78:{return StringResult(lParam, DocumentLexState()->PropGet(ConstCharPtrFromUPtr(wParam)));}
case 79:{return DocumentLexState()->PropGetInt(ConstCharPtrFromUPtr(wParam), static_cast<int>(lParam));}
case 80:{DocumentLexState()->SetWordList(static_cast<int>(wParam), ConstCharPtrFromSPtr(lParam));return 0;}
case 81:{return StringResult(lParam, DocumentLexState()->GetName());}
case 82:{return reinterpret_cast<sptr_t>(
			DocumentLexState()->PrivateCall(static_cast<int>(wParam), PtrFromSPtr(lParam)));}
case 83:{return StringResult(lParam, DocumentLexState()->PropertyNames());}
case 84:{return static_cast<sptr_t>(DocumentLexState()->PropertyType(ConstCharPtrFromUPtr(wParam)));}
case 85:{return StringResult(lParam,
				    DocumentLexState()->DescribeProperty(ConstCharPtrFromUPtr(wParam)));}
case 86:{return StringResult(lParam, DocumentLexState()->DescribeWordListSets());}
case 87:{return static_cast<sptr_t>(DocumentLexState()->LineEndTypesSupported());}
case 88:{return DocumentLexState()->AllocateSubStyles(static_cast<int>(wParam), static_cast<int>(lParam));}
case 89:{return DocumentLexState()->SubStylesStart(static_cast<int>(wParam));}
case 90:{return DocumentLexState()->SubStylesLength(static_cast<int>(wParam));}
case 91:{return DocumentLexState()->StyleFromSubStyle(static_cast<int>(wParam));}
case 92:{return DocumentLexState()->PrimaryStyleFromStyle(static_cast<int>(wParam));}
case 93:{DocumentLexState()->FreeSubStyles();return 0;}
case 94:{DocumentLexState()->SetIdentifiers(static_cast<int>(wParam),
						   ConstCharPtrFromSPtr(lParam));return 0;}
case 95:{return DocumentLexState()->DistanceToSecondaryStyles();}
case 96:{return StringResult(lParam, DocumentLexState()->GetSubStyleBases());}
case 97:{return DocumentLexState()->NamedStyles();}
case 98:{return StringResult(lParam, DocumentLexState()->
				    NameOfStyle(static_cast<int>(wParam)));}
case 99:{return StringResult(lParam, DocumentLexState()->
				    TagsOfStyle(static_cast<int>(wParam)));}
case 100:{return StringResult(lParam, DocumentLexState()->
				    DescriptionOfStyle(static_cast<int>(wParam)));}
  }return 0;
 };
 struct Context{decltype(native) &callback;std::exception_ptr &error;}context{native,error};
 const auto callback=+[](void *opaque,unsigned int operation,ptrdiff_t argument,ptrdiff_t *result) noexcept {
  auto &context=*static_cast<Context *>(opaque);try{*result=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}
 };
 const auto result=notex_base_dispatch(&context,callback,static_cast<int>(iMessage),wParam,lParam);
 if(error)std::rethrow_exception(error);return result;
}
