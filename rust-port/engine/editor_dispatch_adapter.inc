// Typed Editor operations. Rust owns message and handler control flow;
// scoped native objects preserve allocation, alias and destructor semantics.
namespace {
struct NotexEditorDispatchResponse{ptrdiff_t value;unsigned int returned;};
using NotexEditorDispatchCallback=bool (*)(void *,unsigned int,ptrdiff_t,NotexEditorDispatchResponse *) noexcept;
extern "C" ptrdiff_t notex_editor_dispatch(void *,NotexEditorDispatchCallback,int,uintptr_t,ptrdiff_t) noexcept;
extern "C" NotexEditorDispatchResponse notex_editor_dispatch_scoped(void *,NotexEditorDispatchCallback,unsigned int,uintptr_t,ptrdiff_t) noexcept;
}
sptr_t Editor::WndProc(Message iMessage,uptr_t wParam,sptr_t lParam){
 std::exception_ptr error;
 auto native=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{
  switch(operation){
case 0:{return {static_cast<sptr_t>(recordingMacro),0};}
case 1:{NotifyMacroRecord(iMessage,wParam,lParam);return {0,0};}
case 2:{RememberCurrentSelectionForRedoOntoStack();return {0,0};}
case 3:{return {DefWndProc(iMessage,wParam,lParam),0};}
case 4:{
#ifdef INCLUDE_DEPRECATED_FEATURES
return {1,0};
#else
return {0,0};
#endif
}
case 5:{
#ifdef INCLUDE_DEPRECATED_FEATURES
return {static_cast<sptr_t>(view.phasesDraw),0};
#else
return {0,0};
#endif
}
case 6:{
#ifdef INCLUDE_DEPRECATED_FEATURES
return {view.SetTwoPhaseDraw(wParam!=0),0};
#else
return {0,0};
#endif
}
case 7:{vs.EnsureStyle(0xff);return {0,0};}
case 8:{InvalidateStyleRedraw();return {0,0};}
case 9:{struct Local{}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{return {static_cast<sptr_t>(pdoc->Length()),0};}
case 1:{return {static_cast<sptr_t>(pdoc->Length()),0};}
case 2:{pdoc->GetCharRange(CharPtrFromSPtr(lParam),0,argument);return {0,0};}
case 3:{CharPtrFromSPtr(lParam)[argument]='\0';return {0,0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,0,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 10:{struct Local{std::optional<UndoGroup> undo{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{local.undo.emplace(pdoc);return {0,0};}
case 1:{pdoc->DeleteChars(0,pdoc->Length());return {0,0};}
case 2:{SetEmptySelection(0);return {0,0};}
case 3:{pdoc->InsertString(0,ConstCharPtrFromSPtr(lParam),strlen(ConstCharPtrFromSPtr(lParam)));return {0,0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,1,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 11:{return {static_cast<sptr_t>(pdoc->Length()),0};}
case 12:{Cut();return {0,0};}
case 13:{SetLastXChosen();return {0,0};}
case 14:{Copy();return {0,0};}
case 15:{CopyAllowLine();return {0,0};}
case 16:{CutAllowLine();return {0,0};}
case 17:{SetLastXChosen();return {0,0};}
case 18:{return {static_cast<sptr_t>(StringResult(lParam, copySeparator.c_str())),0};}
case 19:{copySeparator = ConstCharPtrFromSPtr(lParam);return {0,0};}
case 20:{VerticalCentreCaret();return {0,0};}
case 21:{MoveSelectedLinesUp();return {0,0};}
case 22:{MoveSelectedLinesDown();return {0,0};}
case 23:{CopyRangeToClipboard(PositionFromUPtr(wParam), lParam);return {0,0};}
case 24:{CopyText(wParam, ConstCharPtrFromSPtr(lParam));return {0,0};}
case 25:{Paste();return {0,0};}
case 26:{return {static_cast<sptr_t>(caretSticky),0};}
case 27:{return {static_cast<sptr_t>(CaretSticky::Off),0};}
case 28:{return {static_cast<sptr_t>(CaretSticky::WhiteSpace),0};}
case 29:{SetLastXChosen();return {0,0};}
case 30:{EnsureCaretVisible();return {0,0};}
case 31:{struct Local{std::optional<UndoGroup> undo{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{local.undo.emplace(pdoc);return {0,0};}
case 1:{return {static_cast<sptr_t>(sel.Empty()),0};}
case 2:{ClearSelection();return {0,0};}
case 3:{InsertPasteShape(std::string_view(ConstCharPtrFromSPtr(lParam),PositionFromUPtr(wParam)),PasteShape::rectangular);return {0,0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,2,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 32:{Clear();return {0,0};}
case 33:{SetLastXChosen();return {0,0};}
case 34:{EnsureCaretVisible();return {0,0};}
case 35:{Undo();return {0,0};}
case 36:{SetLastXChosen();return {0,0};}
case 37:{return {static_cast<sptr_t>(pdoc->CanUndo()),0};}
case 38:{return {static_cast<sptr_t>(pdoc->IsReadOnly()),0};}
case 39:{pdoc->DeleteUndoHistory();return {0,0};}
case 40:{return {static_cast<sptr_t>(0),0};}
case 41:{return {static_cast<sptr_t>(topLine),0};}
case 42:{ScrollTo(LineFromUPtr(wParam));return {0,0};}
case 43:{struct Local{Sci::Position start{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{return {static_cast<sptr_t>(pdoc->LineStart(LineFromUPtr(wParam))),0};}
case 1:{return {static_cast<sptr_t>(pdoc->LineStart(LineFromUPtr(wParam+1))),0};}
case 2:{local.start=static_cast<decltype(local.start)>(argument);return {0,0};}
case 3:{pdoc->GetCharRange(CharPtrFromSPtr(lParam),local.start,argument);return {0,0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,3,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 44:{return {static_cast<sptr_t>(pdoc->LinesTotal()),0};}
case 45:{return {static_cast<sptr_t>(pdoc->LinesTotal()),0};}
case 46:{pdoc->AllocateLines(wParam);return {0,0};}
case 47:{return {static_cast<sptr_t>(!pdoc->IsSavePoint()),0};}
case 48:{struct Local{Sci::Position start{};Sci::Position end{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{return {static_cast<sptr_t>(pdoc->Length()),0};}
case 1:{local.start=static_cast<decltype(local.start)>(argument);return {0,0};}
case 2:{local.end=static_cast<decltype(local.end)>(argument);return {0,0};}
case 3:{InvalidateSelection(SelectionRange(local.start,local.end));return {0,0};}
case 4:{sel.Clear();return {0,0};}
case 5:{sel.selType=Selection::SelTypes::stream;return {0,0};}
case 6:{SetSelection(local.end,local.start);return {0,0};}
case 7:{EnsureCaretVisible();return {0,0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,4,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 49:{struct Local{std::optional<SelectionText> selected{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{local.selected.emplace();return {0,0};}
case 1:{CopySelectionRange(&*local.selected);return {0,0};}
case 2:{return {static_cast<sptr_t>(local.selected->Length()),0};}
case 3:{memcpy(CharPtrFromSPtr(lParam),local.selected->Data(),argument);return {0,0};}
case 4:{CharPtrFromSPtr(lParam)[argument]='\0';return {0,0};}
case 5:{return {static_cast<sptr_t>(local.selected->Length()),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,5,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 50:{return {static_cast<sptr_t>(PositionFromUPtr(wParam)),0};}
case 51:{return {static_cast<sptr_t>(pdoc->LineFromPosition(PositionFromUPtr(wParam))),0};}
case 52:{return {static_cast<sptr_t>(LineFromUPtr(wParam)),0};}
case 53:{wParam = pdoc->LineFromPosition(SelectionStart().Position());return {0,0};}
case 54:{return {static_cast<sptr_t>(LineFromUPtr(wParam)),0};}
case 55:{return {static_cast<sptr_t>(pdoc->LinesTotal()),0};}
case 56:{return {static_cast<sptr_t>(pdoc->LineStart(LineFromUPtr(wParam))),0};}
case 57:{return {static_cast<sptr_t>(LineFromUPtr(wParam)),0};}
case 58:{return {static_cast<sptr_t>(LineFromUPtr(wParam)),0};}
case 59:{return {static_cast<sptr_t>(pdoc->LinesTotal()),0};}
case 60:{return {static_cast<sptr_t>(pdoc->LineLength(LineFromUPtr(wParam))),0};}
case 61:{struct Local{std::optional<UndoGroup> undo{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{local.undo.emplace(pdoc);return {0,0};}
case 1:{ClearSelection();return {0,0};}
case 2:{return {static_cast<sptr_t>(pdoc->InsertString(sel.MainCaret(),ConstCharPtrFromSPtr(lParam),strlen(ConstCharPtrFromSPtr(lParam)))),0};}
case 3:{return {static_cast<sptr_t>(sel.MainCaret()),0};}
case 4:{SetEmptySelection(argument);return {0,0};}
case 5:{SetLastXChosen();return {0,0};}
case 6:{EnsureCaretVisible();return {0,0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,6,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 62:{targetRange.start.SetPosition(PositionFromUPtr(wParam));return {0,0};}
case 63:{return {static_cast<sptr_t>(targetRange.start.Position()),0};}
case 64:{targetRange.start.SetVirtualSpace(PositionFromUPtr(wParam));return {0,0};}
case 65:{return {static_cast<sptr_t>(targetRange.start.VirtualSpace()),0};}
case 66:{targetRange.end.SetPosition(PositionFromUPtr(wParam));return {0,0};}
case 67:{return {static_cast<sptr_t>(targetRange.end.Position()),0};}
case 68:{targetRange.end.SetVirtualSpace(PositionFromUPtr(wParam));return {0,0};}
case 69:{return {static_cast<sptr_t>(targetRange.end.VirtualSpace()),0};}
case 70:{targetRange.start.SetPosition(PositionFromUPtr(wParam));return {0,0};}
case 71:{targetRange.end.SetPosition(lParam);return {0,0};}
case 72:{targetRange.start.SetPosition(0);return {0,0};}
case 73:{targetRange.end.SetPosition(pdoc->Length());return {0,0};}
case 74:{targetRange.start = sel.RangeMain().Start();return {0,0};}
case 75:{targetRange.end = sel.RangeMain().End();return {0,0};}
case 76:{struct Local{std::optional<std::string> text{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{local.text.emplace(RangeText(targetRange.start.Position(),targetRange.end.Position()));return {0,0};}
case 1:{return {static_cast<sptr_t>(BytesResult(lParam,*local.text)),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,7,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 77:{PLATFORM_ASSERT(lParam);return {0,0};}
case 78:{return {static_cast<sptr_t>(ReplaceTarget(ReplaceType::basic, ViewFromParams(lParam, wParam))),0};}
case 79:{PLATFORM_ASSERT(lParam);return {0,0};}
case 80:{return {static_cast<sptr_t>(ReplaceTarget(ReplaceType::patterns, ViewFromParams(lParam, wParam))),0};}
case 81:{PLATFORM_ASSERT(lParam);return {0,0};}
case 82:{return {static_cast<sptr_t>(ReplaceTarget(ReplaceType::minimal, ViewFromParams(lParam, wParam))),0};}
case 83:{PLATFORM_ASSERT(lParam);return {0,0};}
case 84:{return {static_cast<sptr_t>(SearchInTarget(ConstCharPtrFromSPtr(lParam), PositionFromUPtr(wParam))),0};}
case 85:{searchFlags = static_cast<FindOption>(wParam);return {0,0};}
case 86:{return {static_cast<sptr_t>(static_cast<sptr_t>(searchFlags)),0};}
case 87:{return {static_cast<sptr_t>(GetTag(CharPtrFromSPtr(lParam), static_cast<int>(wParam))),0};}
case 88:{return {static_cast<sptr_t>(pdoc->MovePositionOutsideChar(PositionFromUPtr(wParam) - 1, -1, true)),0};}
case 89:{return {static_cast<sptr_t>(pdoc->MovePositionOutsideChar(PositionFromUPtr(wParam) + 1, 1, true)),0};}
case 90:{struct Local{}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{return {static_cast<sptr_t>(pdoc->GetRelativePosition(PositionFromUPtr(wParam),lParam)),0};}
case 1:{return {static_cast<sptr_t>(pdoc->Length()),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,8,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 91:{struct Local{}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{return {static_cast<sptr_t>(pdoc->GetRelativePositionUTF16(PositionFromUPtr(wParam),lParam)),0};}
case 1:{return {static_cast<sptr_t>(pdoc->Length()),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,9,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 92:{ScrollTo(topLine + lParam);return {0,0};}
case 93:{HorizontalScrollTo(xOffset + static_cast<int>(static_cast<int>(wParam) * vs.spaceWidth));return {0,0};}
case 94:{return {static_cast<sptr_t>(1),0};}
case 95:{return {static_cast<sptr_t>(Wrapping()),0};}
case 96:{scrollToAfterWrap = { LineFromUPtr(wParam), lParam };return {0,0};}
case 97:{scrollToAfterWrap.reset();return {0,0};}
case 98:{ScrollTo(pcs->DisplayFromDocSub(LineFromUPtr(wParam), lParam));return {0,0};}
case 99:{xOffset = static_cast<int>(wParam);return {0,0};}
case 100:{ContainerNeedsUpdate(Update::HScroll);return {0,0};}
case 101:{SetHorizontalScrollPos();return {0,0};}
case 102:{Redraw();return {0,0};}
case 103:{return {static_cast<sptr_t>(xOffset),0};}
case 104:{SetLastXChosen();return {0,0};}
case 105:{EnsureCaretVisible();return {0,0};}
case 106:{pdoc->SetReadOnly(static_cast<bool>(argument));return {0,0};}
case 107:{return {static_cast<sptr_t>(1),0};}
case 108:{return {static_cast<sptr_t>(pdoc->IsReadOnly()),0};}
case 109:{return {static_cast<sptr_t>(CanPaste()),0};}
case 110:{struct Local{Point point{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{local.point=LocationFromPosition(lParam);return {0,0};}
case 1:{return {static_cast<sptr_t>(static_cast<int>(local.point.x)),0};}
case 2:{return {static_cast<sptr_t>(vs.textStart),0};}
case 3:{return {static_cast<sptr_t>(vs.fixedColumnWidth),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,10,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 111:{struct Local{Point point{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{local.point=LocationFromPosition(lParam);return {0,0};}
case 1:{return {static_cast<sptr_t>(static_cast<int>(local.point.y)),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,11,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 112:{return {static_cast<sptr_t>(FindText(wParam, lParam)),0};}
case 113:{return {static_cast<sptr_t>(FindTextFull(wParam, lParam)),0};}
case 114:{struct Local{}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{return {static_cast<sptr_t>(GetTextRange(static_cast<TextRange*>(PtrFromSPtr(lParam))->lpstrText,static_cast<TextRange*>(PtrFromSPtr(lParam))->chrg.cpMin,static_cast<TextRange*>(PtrFromSPtr(lParam))->chrg.cpMax)),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,12,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 115:{struct Local{}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{return {static_cast<sptr_t>(GetTextRange(static_cast<TextRangeFull*>(PtrFromSPtr(lParam))->lpstrText,static_cast<TextRangeFull*>(PtrFromSPtr(lParam))->chrg.cpMin,static_cast<TextRangeFull*>(PtrFromSPtr(lParam))->chrg.cpMax)),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,13,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 116:{vs.selection.visible = wParam == 0;return {0,0};}
case 117:{Redraw();return {0,0};}
case 118:{return {static_cast<sptr_t>(!vs.selection.visible),0};}
case 119:{return {static_cast<sptr_t>(FormatRange(iMessage, wParam, lParam)),0};}
case 120:{return {static_cast<sptr_t>(vs.leftMarginWidth),0};}
case 121:{return {static_cast<sptr_t>(vs.rightMarginWidth),0};}
case 122:{lastXChosen += static_cast<int>(lParam) - vs.leftMarginWidth;return {0,0};}
case 123:{vs.leftMarginWidth = static_cast<int>(lParam);return {0,0};}
case 124:{InvalidateStyleRedraw();return {0,0};}
case 125:{vs.rightMarginWidth = static_cast<int>(lParam);return {0,0};}
case 126:{InvalidateStyleRedraw();return {0,0};}
case 127:{struct Local{}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{return {static_cast<sptr_t>(pdoc->InsertString(CurrentPosition(),ConstCharPtrFromSPtr(lParam),PositionFromUPtr(wParam))),0};}
case 1:{return {static_cast<sptr_t>(sel.MainCaret()),0};}
case 2:{SetEmptySelection(argument);return {0,0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,14,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 128:{AddStyledText(ConstCharPtrFromSPtr(lParam), PositionFromUPtr(wParam));return {0,0};}
case 129:{struct Local{}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{return {static_cast<sptr_t>(CurrentPosition()),0};}
case 1:{pdoc->CheckPosition(argument);return {0,0};}
case 2:{return {static_cast<sptr_t>(CurrentPosition()),0};}
case 3:{return {static_cast<sptr_t>(pdoc->InsertString(argument,ConstCharPtrFromSPtr(lParam),strlen(ConstCharPtrFromSPtr(lParam)))),0};}
case 4:{SetEmptySelection(argument);return {0,0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,15,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 130:{PLATFORM_ASSERT(lParam);return {0,0};}
case 131:{pdoc->ChangeInsertion(ConstCharPtrFromSPtr(lParam), PositionFromUPtr(wParam));return {0,0};}
case 132:{return {static_cast<sptr_t>(0),0};}
case 133:{pdoc->InsertString(pdoc->Length(),
			ConstCharPtrFromSPtr(lParam), PositionFromUPtr(wParam));return {0,0};}
case 134:{return {static_cast<sptr_t>(0),0};}
case 135:{ClearAll();return {0,0};}
case 136:{return {static_cast<sptr_t>(0),0};}
case 137:{pdoc->DeleteChars(PositionFromUPtr(wParam), lParam);return {0,0};}
case 138:{return {static_cast<sptr_t>(0),0};}
case 139:{ClearDocumentStyle();return {0,0};}
case 140:{return {static_cast<sptr_t>(0),0};}
case 141:{pdoc->SetUndoCollection(static_cast<bool>(argument));return {0,0};}
case 142:{return {static_cast<sptr_t>(0),0};}
case 143:{return {static_cast<sptr_t>(pdoc->IsCollectingUndo()),0};}
case 144:{pdoc->BeginUndoAction();return {0,0};}
case 145:{return {static_cast<sptr_t>(0),0};}
case 146:{pdoc->EndUndoAction();return {0,0};}
case 147:{return {static_cast<sptr_t>(0),0};}
case 148:{return {static_cast<sptr_t>(pdoc->UndoSequenceDepth()),0};}
case 149:{return {static_cast<sptr_t>(pdoc->UndoActions()),0};}
case 150:{pdoc->SetUndoSavePoint(static_cast<int>(wParam));return {0,0};}
case 151:{return {static_cast<sptr_t>(pdoc->UndoSavePoint()),0};}
case 152:{pdoc->SetUndoDetach(static_cast<int>(wParam));return {0,0};}
case 153:{return {static_cast<sptr_t>(pdoc->UndoDetach()),0};}
case 154:{pdoc->SetUndoTentative(static_cast<int>(wParam));return {0,0};}
case 155:{return {static_cast<sptr_t>(pdoc->UndoTentative()),0};}
case 156:{pdoc->SetUndoCurrent(static_cast<int>(wParam));return {0,0};}
case 157:{return {static_cast<sptr_t>(pdoc->UndoCurrent()),0};}
case 158:{return {static_cast<sptr_t>(pdoc->UndoActionType(static_cast<int>(wParam))),0};}
case 159:{return {static_cast<sptr_t>(pdoc->UndoActionPosition(static_cast<int>(wParam))),0};}
case 160:{struct Local{std::optional<std::string_view> text{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{local.text.emplace(pdoc->UndoActionText(static_cast<int>(wParam)));return {0,0};}
case 1:{return {static_cast<sptr_t>(BytesResult(lParam,*local.text)),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,16,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 161:{pdoc->PushUndoActionType(static_cast<int>(wParam), lParam);return {0,0};}
case 162:{pdoc->ChangeLastUndoActionText(wParam, CharPtrFromSPtr(lParam));return {0,0};}
case 163:{return {static_cast<sptr_t>(caret.period),0};}
case 164:{CaretSetPeriod(static_cast<int>(wParam));return {0,0};}
case 165:{return {static_cast<sptr_t>(pdoc->GetCharsOfClass(CharacterClass::word, UCharPtrFromSPtr(lParam))),0};}
case 166:{pdoc->SetDefaultCharClasses(false);return {0,0};}
case 167:{pdoc->SetCharClasses(ConstUCharPtrFromSPtr(lParam), CharacterClass::word);return {0,0};}
case 168:{return {static_cast<sptr_t>(pdoc->GetCharsOfClass(CharacterClass::space, UCharPtrFromSPtr(lParam))),0};}
case 169:{pdoc->SetCharClasses(ConstUCharPtrFromSPtr(lParam), CharacterClass::space);return {0,0};}
case 170:{return {static_cast<sptr_t>(pdoc->GetCharsOfClass(CharacterClass::punctuation, UCharPtrFromSPtr(lParam))),0};}
case 171:{pdoc->SetCharClasses(ConstUCharPtrFromSPtr(lParam), CharacterClass::punctuation);return {0,0};}
case 172:{pdoc->SetDefaultCharClasses(true);return {0,0};}
case 173:{pdoc->SetCharacterCategoryOptimization(static_cast<int>(wParam));return {0,0};}
case 174:{return {static_cast<sptr_t>(pdoc->CharacterCategoryOptimization()),0};}
case 175:{return {static_cast<sptr_t>(pdoc->Length()),0};}
case 176:{pdoc->Allocate(PositionFromUPtr(wParam));return {0,0};}
case 177:{return {static_cast<sptr_t>(pdoc->CharAt(PositionFromUPtr(wParam))),0};}
case 178:{return {static_cast<sptr_t>(sel.IsRectangular()),0};}
case 179:{sel.Rectangular().caret.SetPosition(PositionFromUPtr(wParam));return {0,0};}
case 180:{SetRectangularRange();return {0,0};}
case 181:{Redraw();return {0,0};}
case 182:{SetSelection(PositionFromUPtr(wParam), sel.MainAnchor());return {0,0};}
case 183:{return {static_cast<sptr_t>(sel.IsRectangular()),0};}
case 184:{return {static_cast<sptr_t>(sel.Rectangular().caret.Position()),0};}
case 185:{return {static_cast<sptr_t>(sel.MainCaret()),0};}
case 186:{return {static_cast<sptr_t>(sel.IsRectangular()),0};}
case 187:{sel.Rectangular().anchor.SetPosition(PositionFromUPtr(wParam));return {0,0};}
case 188:{SetRectangularRange();return {0,0};}
case 189:{Redraw();return {0,0};}
case 190:{SetSelection(sel.MainCaret(), PositionFromUPtr(wParam));return {0,0};}
case 191:{return {static_cast<sptr_t>(sel.IsRectangular()),0};}
case 192:{return {static_cast<sptr_t>(sel.Rectangular().anchor.Position()),0};}
case 193:{return {static_cast<sptr_t>(sel.MainAnchor()),0};}
case 194:{struct Local{Sci::Position position{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{return {static_cast<sptr_t>(sel.MainCaret()),0};}
case 1:{local.position=static_cast<decltype(local.position)>(argument);return {0,0};}
case 2:{SetSelection(argument,local.position);return {0,0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,17,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 195:{return {static_cast<sptr_t>(sel.LimitsForRectangularElseMain().start.Position()),0};}
case 196:{struct Local{Sci::Position position{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{return {static_cast<sptr_t>(sel.MainAnchor()),0};}
case 1:{local.position=static_cast<decltype(local.position)>(argument);return {0,0};}
case 2:{SetSelection(local.position,argument);return {0,0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,18,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 197:{return {static_cast<sptr_t>(sel.LimitsForRectangularElseMain().end.Position()),0};}
case 198:{SetEmptySelection(PositionFromUPtr(wParam));return {0,0};}
case 199:{view.printParameters.magnification = static_cast<int>(wParam);return {0,0};}
case 200:{return {static_cast<sptr_t>(view.printParameters.magnification),0};}
case 201:{view.printParameters.colourMode = static_cast<PrintOption>(wParam);return {0,0};}
case 202:{return {static_cast<sptr_t>(static_cast<sptr_t>(view.printParameters.colourMode)),0};}
case 203:{return {static_cast<sptr_t>(static_cast<Wrap>(wParam)),0};}
case 204:{return {static_cast<sptr_t>(Wrap::Word),0};}
case 205:{return {static_cast<sptr_t>(Wrap::Word),0};}
case 206:{return {static_cast<sptr_t>(Wrap::None),0};}
case 207:{view.printParameters.wrapState=static_cast<decltype(view.printParameters.wrapState)>(argument);return {0,0};}
case 208:{return {static_cast<sptr_t>(static_cast<sptr_t>(view.printParameters.wrapState)),0};}
case 209:{return {static_cast<sptr_t>(PositionFromUPtr(wParam)),0};}
case 210:{return {static_cast<sptr_t>(pdoc->Length()),0};}
case 211:{return {static_cast<sptr_t>(pdoc->StyleAt(PositionFromUPtr(wParam))),0};}
case 212:{return {static_cast<sptr_t>(PositionFromUPtr(wParam)),0};}
case 213:{return {static_cast<sptr_t>(pdoc->Length()),0};}
case 214:{return {static_cast<sptr_t>(pdoc->StyleIndexAt(PositionFromUPtr(wParam))),0};}
case 215:{Redo();return {0,0};}
case 216:{SelectAll();return {0,0};}
case 217:{pdoc->SetSavePoint();return {0,0};}
case 218:{struct Local{}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{return {static_cast<sptr_t>(GetStyledText(static_cast<TextRange*>(PtrFromSPtr(lParam))->lpstrText,static_cast<TextRange*>(PtrFromSPtr(lParam))->chrg.cpMin,static_cast<TextRange*>(PtrFromSPtr(lParam))->chrg.cpMax)),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,19,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 219:{struct Local{}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{return {static_cast<sptr_t>(GetStyledText(static_cast<TextRangeFull*>(PtrFromSPtr(lParam))->lpstrText,static_cast<TextRangeFull*>(PtrFromSPtr(lParam))->chrg.cpMin,static_cast<TextRangeFull*>(PtrFromSPtr(lParam))->chrg.cpMax)),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,20,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 220:{return {static_cast<sptr_t>(pdoc->CanRedo()),0};}
case 221:{return {static_cast<sptr_t>(pdoc->IsReadOnly()),0};}
case 222:{return {static_cast<sptr_t>(pdoc->LineFromHandle(static_cast<int>(wParam))),0};}
case 223:{pdoc->DeleteMarkFromHandle(static_cast<int>(wParam));return {0,0};}
case 224:{return {static_cast<sptr_t>(pdoc->MarkerHandleFromLine(LineFromUPtr(wParam), static_cast<int>(lParam))),0};}
case 225:{return {static_cast<sptr_t>(pdoc->MarkerNumberFromLine(LineFromUPtr(wParam), static_cast<int>(lParam))),0};}
case 226:{return {static_cast<sptr_t>(static_cast<sptr_t>(vs.viewWhitespace)),0};}
case 227:{vs.viewWhitespace = static_cast<WhiteSpace>(wParam);return {0,0};}
case 228:{Redraw();return {0,0};}
case 229:{return {static_cast<sptr_t>(static_cast<sptr_t>(vs.tabDrawMode)),0};}
case 230:{SetAppearance(vs.tabDrawMode, static_cast<TabDrawMode>(wParam));return {0,0};}
case 231:{Redraw();return {0,0};}
case 232:{return {static_cast<sptr_t>(vs.whitespaceSize),0};}
case 233:{vs.whitespaceSize = static_cast<int>(wParam);return {0,0};}
case 234:{Redraw();return {0,0};}
case 235:{return {static_cast<sptr_t>(PositionFromLocation(PointFromParameters(wParam, lParam), false, false)),0};}
case 236:{return {static_cast<sptr_t>(PositionFromLocation(PointFromParameters(wParam, lParam), true, false)),0};}
case 237:{return {static_cast<sptr_t>(PositionFromLocation(PointFromParameters(wParam, lParam), false, true)),0};}
case 238:{return {static_cast<sptr_t>(PositionFromLocation(PointFromParameters(wParam, lParam), true, true)),0};}
case 239:{GoToLine(LineFromUPtr(wParam));return {0,0};}
case 240:{SetEmptySelection(PositionFromUPtr(wParam));return {0,0};}
case 241:{EnsureCaretVisible();return {0,0};}
case 242:{struct Local{Sci::Position start{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{return {static_cast<sptr_t>(pdoc->SciLineFromPosition(sel.MainCaret())),0};}
case 1:{return {static_cast<sptr_t>(pdoc->LineStart(argument)),0};}
case 2:{return {static_cast<sptr_t>(pdoc->LineStart(argument)),0};}
case 3:{local.start=static_cast<decltype(local.start)>(argument);return {0,0};}
case 4:{pdoc->GetCharRange(CharPtrFromSPtr(lParam),local.start,argument);return {0,0};}
case 5:{CharPtrFromSPtr(lParam)[argument]='\0';return {0,0};}
case 6:{return {static_cast<sptr_t>(sel.MainCaret()),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,21,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 243:{return {static_cast<sptr_t>(pdoc->GetEndStyled()),0};}
case 244:{return {static_cast<sptr_t>(static_cast<sptr_t>(pdoc->eolMode)),0};}
case 245:{pdoc->eolMode = static_cast<EndOfLine>(wParam);return {0,0};}
case 246:{return {static_cast<sptr_t>(pdoc->SetLineEndTypesAllowed(static_cast<LineEndType>(wParam))),0};}
case 247:{pcs->Clear();return {0,0};}
case 248:{pcs->InsertLines(0, pdoc->LinesTotal() - 1);return {0,0};}
case 249:{SetAnnotationHeights(0, pdoc->LinesTotal());return {0,0};}
case 250:{InvalidateStyleRedraw();return {0,0};}
case 251:{return {static_cast<sptr_t>(static_cast<sptr_t>(pdoc->GetLineEndTypesAllowed())),0};}
case 252:{return {static_cast<sptr_t>(static_cast<sptr_t>(pdoc->GetLineEndTypesActive())),0};}
case 253:{pdoc->StartStyling(PositionFromUPtr(wParam));return {0,0};}
case 254:{return {static_cast<sptr_t>(PositionFromUPtr(wParam)),0};}
case 255:{errorStatus = Status::Failure;return {0,0};}
case 256:{pdoc->SetStyleFor(PositionFromUPtr(wParam), static_cast<char>(lParam));return {0,0};}
case 257:{pdoc->SetStyles(PositionFromUPtr(wParam), ConstCharPtrFromSPtr(lParam));return {0,0};}
case 258:{view.bufferedDraw = static_cast<bool>(argument);return {0,0};}
case 259:{return {static_cast<sptr_t>(view.bufferedDraw),0};}
case 260:{return {static_cast<sptr_t>(dragDropEnabled),0};}
case 261:{dragDropEnabled = static_cast<bool>(argument);return {0,0};}
case 262:{return {static_cast<sptr_t>(static_cast<sptr_t>(view.phasesDraw)),0};}
case 263:{return {static_cast<sptr_t>(view.SetPhasesDraw(static_cast<int>(wParam))),0};}
case 264:{InvalidateStyleRedraw();return {0,0};}
case 265:{SetAppearance(vs.extraFontFlag, static_cast<FontQuality>(
			(static_cast<int>(vs.extraFontFlag) & ~static_cast<int>(FontQuality::QualityMask)) |
			(wParam & static_cast<int>(FontQuality::QualityMask))));return {0,0};}
case 266:{return {static_cast<sptr_t>(static_cast<int>(vs.extraFontFlag) & static_cast<int>(FontQuality::QualityMask)),0};}
case 267:{pdoc->tabInChars = static_cast<int>(wParam);return {0,0};}
case 268:{return {static_cast<sptr_t>(pdoc->indentInChars),0};}
case 269:{pdoc->actualIndentInChars = pdoc->tabInChars;return {0,0};}
case 270:{InvalidateStyleRedraw();return {0,0};}
case 271:{return {static_cast<sptr_t>(pdoc->tabInChars),0};}
case 272:{SetAppearance(view.tabWidthMinimumPixels, static_cast<int>(wParam));return {0,0};}
case 273:{return {static_cast<sptr_t>(view.tabWidthMinimumPixels),0};}
case 274:{struct Local{}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{return {static_cast<sptr_t>(view.ClearTabstops(LineFromUPtr(wParam))),0};}
case 1:{const DocModification modification(ModificationFlags::ChangeTabStops,0,0,0,nullptr,LineFromUPtr(wParam));NotifyModified(pdoc,modification,nullptr);return {0,0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,22,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 275:{struct Local{}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{return {static_cast<sptr_t>(view.AddTabstop(LineFromUPtr(wParam),static_cast<int>(lParam))),0};}
case 1:{const DocModification modification(ModificationFlags::ChangeTabStops,0,0,0,nullptr,LineFromUPtr(wParam));NotifyModified(pdoc,modification,nullptr);return {0,0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,23,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 276:{return {static_cast<sptr_t>(view.GetNextTabstop(LineFromUPtr(wParam), static_cast<int>(lParam))),0};}
case 277:{pdoc->indentInChars = static_cast<int>(wParam);return {0,0};}
case 278:{return {static_cast<sptr_t>(pdoc->indentInChars),0};}
case 279:{pdoc->actualIndentInChars = pdoc->indentInChars;return {0,0};}
case 280:{pdoc->actualIndentInChars = pdoc->tabInChars;return {0,0};}
case 281:{InvalidateStyleRedraw();return {0,0};}
case 282:{return {static_cast<sptr_t>(pdoc->indentInChars),0};}
case 283:{pdoc->useTabs = static_cast<bool>(argument);return {0,0};}
case 284:{return {static_cast<sptr_t>(pdoc->useTabs),0};}
case 285:{pdoc->SetLineIndentation(LineFromUPtr(wParam), lParam);return {0,0};}
case 286:{return {static_cast<sptr_t>(pdoc->GetLineIndentation(LineFromUPtr(wParam))),0};}
case 287:{return {static_cast<sptr_t>(pdoc->GetLineIndentPosition(LineFromUPtr(wParam))),0};}
case 288:{pdoc->tabIndents = static_cast<bool>(argument);return {0,0};}
case 289:{return {static_cast<sptr_t>(pdoc->tabIndents),0};}
case 290:{pdoc->backspaceUnindents = static_cast<bool>(argument);return {0,0};}
case 291:{return {static_cast<sptr_t>(pdoc->backspaceUnindents),0};}
case 292:{dwellDelay = static_cast<int>(wParam);return {0,0};}
case 293:{ticksToDwell = dwellDelay;return {0,0};}
case 294:{return {static_cast<sptr_t>(dwellDelay),0};}
case 295:{return {static_cast<sptr_t>(pdoc->ExtendWordSelect(PositionFromUPtr(wParam), -1, lParam != 0)),0};}
case 296:{return {static_cast<sptr_t>(pdoc->ExtendWordSelect(PositionFromUPtr(wParam), 1, lParam != 0)),0};}
case 297:{return {static_cast<sptr_t>(pdoc->IsWordAt(PositionFromUPtr(wParam), lParam)),0};}
case 298:{idleStyling = static_cast<IdleStyling>(wParam);return {0,0};}
case 299:{return {static_cast<sptr_t>(static_cast<sptr_t>(idleStyling)),0};}
case 300:{return {static_cast<sptr_t>(vs.SetWrapState(static_cast<Wrap>(wParam))),0};}
case 301:{xOffset = 0;return {0,0};}
case 302:{ContainerNeedsUpdate(Update::HScroll);return {0,0};}
case 303:{InvalidateStyleRedraw();return {0,0};}
case 304:{ReconfigureScrollBars();return {0,0};}
case 305:{return {static_cast<sptr_t>(static_cast<sptr_t>(vs.wrap.state)),0};}
case 306:{return {static_cast<sptr_t>(vs.SetWrapVisualFlags(static_cast<WrapVisualFlag>(wParam))),0};}
case 307:{InvalidateStyleRedraw();return {0,0};}
case 308:{ReconfigureScrollBars();return {0,0};}
case 309:{return {static_cast<sptr_t>(static_cast<sptr_t>(vs.wrap.visualFlags)),0};}
case 310:{return {static_cast<sptr_t>(vs.SetWrapVisualFlagsLocation(static_cast<WrapVisualLocation>(wParam))),0};}
case 311:{InvalidateStyleRedraw();return {0,0};}
case 312:{return {static_cast<sptr_t>(static_cast<sptr_t>(vs.wrap.visualFlagsLocation)),0};}
case 313:{return {static_cast<sptr_t>(vs.SetWrapVisualStartIndent(static_cast<int>(wParam))),0};}
case 314:{InvalidateStyleRedraw();return {0,0};}
case 315:{ReconfigureScrollBars();return {0,0};}
case 316:{return {static_cast<sptr_t>(vs.wrap.visualStartIndent),0};}
case 317:{return {static_cast<sptr_t>(vs.SetWrapIndentMode(static_cast<WrapIndentMode>(wParam))),0};}
case 318:{InvalidateStyleRedraw();return {0,0};}
case 319:{ReconfigureScrollBars();return {0,0};}
case 320:{return {static_cast<sptr_t>(static_cast<sptr_t>(vs.wrap.indentMode)),0};}
case 321:{return {static_cast<sptr_t>(static_cast<LineCache>(wParam)),0};}
case 322:{return {static_cast<sptr_t>(LineCache::Document),0};}
case 323:{view.llc.SetLevel(static_cast<LineCache>(wParam));return {0,0};}
case 324:{return {static_cast<sptr_t>(static_cast<sptr_t>(view.llc.GetLevel())),0};}
case 325:{view.posCache->SetSize(wParam);return {0,0};}
case 326:{return {static_cast<sptr_t>(view.posCache->GetSize()),0};}
case 327:{view.SetLayoutThreads(static_cast<unsigned int>(wParam));return {0,0};}
case 328:{return {static_cast<sptr_t>(view.GetLayoutThreads()),0};}
case 329:{PLATFORM_ASSERT(wParam > 0);return {0,0};}
case 330:{return {static_cast<sptr_t>(static_cast<unsigned int>(scrollWidth)),0};}
case 331:{view.lineWidthMaxSeen = 0;return {0,0};}
case 332:{scrollWidth = static_cast<int>(wParam);return {0,0};}
case 333:{SetScrollBars();return {0,0};}
case 334:{return {static_cast<sptr_t>(scrollWidth),0};}
case 335:{trackLineWidth = static_cast<bool>(argument);return {0,0};}
case 336:{return {static_cast<sptr_t>(trackLineWidth),0};}
case 337:{LinesJoin();return {0,0};}
case 338:{LinesSplit(static_cast<int>(wParam));return {0,0};}
case 339:{PLATFORM_ASSERT(wParam < vs.styles.size());return {0,0};}
case 340:{PLATFORM_ASSERT(lParam);return {0,0};}
case 341:{return {static_cast<sptr_t>(TextWidth(wParam, ConstCharPtrFromSPtr(lParam))),0};}
case 342:{RefreshStyleData();return {0,0};}
case 343:{return {static_cast<sptr_t>(vs.lineHeight),0};}
case 344:{PLATFORM_ASSERT((wParam == 0) || (wParam == 1));return {0,0};}
case 345:{return {static_cast<sptr_t>(endAtLastLine),0};}
case 346:{endAtLastLine=static_cast<decltype(endAtLastLine)>(argument);return {0,0};}
case 347:{SetScrollBars();return {0,0};}
case 348:{return {static_cast<sptr_t>(endAtLastLine),0};}
case 349:{PLATFORM_ASSERT(static_cast<CaretSticky>(wParam) <= CaretSticky::WhiteSpace);return {0,0};}
case 350:{return {static_cast<sptr_t>(static_cast<CaretSticky>(wParam)),0};}
case 351:{return {static_cast<sptr_t>(CaretSticky::WhiteSpace),0};}
case 352:{caretSticky = static_cast<CaretSticky>(wParam);return {0,0};}
case 353:{return {static_cast<sptr_t>(static_cast<sptr_t>(caretSticky)),0};}
case 354:{return {static_cast<sptr_t>(caretSticky),0};}
case 355:{return {static_cast<sptr_t>(CaretSticky::Off),0};}
case 356:{return {static_cast<sptr_t>(CaretSticky::On),0};}
case 357:{return {static_cast<sptr_t>(CaretSticky::Off),0};}
case 358:{caretSticky=static_cast<decltype(caretSticky)>(argument);return {0,0};}
case 359:{return {static_cast<sptr_t>(pdoc->GetColumn(PositionFromUPtr(wParam))),0};}
case 360:{return {static_cast<sptr_t>(pdoc->FindColumn(LineFromUPtr(wParam), lParam)),0};}
case 361:{return {static_cast<sptr_t>(horizontalScrollBarVisible),0};}
case 362:{horizontalScrollBarVisible=static_cast<decltype(horizontalScrollBarVisible)>(argument);return {0,0};}
case 363:{SetScrollBars();return {0,0};}
case 364:{ReconfigureScrollBars();return {0,0};}
case 365:{return {static_cast<sptr_t>(horizontalScrollBarVisible),0};}
case 366:{return {static_cast<sptr_t>(verticalScrollBarVisible),0};}
case 367:{verticalScrollBarVisible=static_cast<decltype(verticalScrollBarVisible)>(argument);return {0,0};}
case 368:{SetScrollBars();return {0,0};}
case 369:{ReconfigureScrollBars();return {0,0};}
case 370:{return {static_cast<sptr_t>(verticalScrollBarVisible),0};}
case 371:{SetVerticalScrollPos();return {0,0};}
case 372:{return {static_cast<sptr_t>(verticalScrollBarVisible),0};}
case 373:{vs.viewIndentationGuides = static_cast<IndentView>(wParam);return {0,0};}
case 374:{Redraw();return {0,0};}
case 375:{return {static_cast<sptr_t>(static_cast<sptr_t>(vs.viewIndentationGuides)),0};}
case 376:{return {static_cast<sptr_t>(highlightGuideColumn),0};}
case 377:{return {static_cast<sptr_t>(static_cast<int>(wParam)),0};}
case 378:{highlightGuideColumn = static_cast<int>(wParam);return {0,0};}
case 379:{Redraw();return {0,0};}
case 380:{return {static_cast<sptr_t>(highlightGuideColumn),0};}
case 381:{return {static_cast<sptr_t>(pdoc->LineEnd(LineFromUPtr(wParam))),0};}
case 382:{return {static_cast<sptr_t>(ValidCodePage(static_cast<int>(wParam))),0};}
case 383:{return {static_cast<sptr_t>(pdoc->SetDBCSCodePage(static_cast<int>(wParam))),0};}
case 384:{pcs->Clear();return {0,0};}
case 385:{pcs->InsertLines(0, pdoc->LinesTotal() - 1);return {0,0};}
case 386:{SetAnnotationHeights(0, pdoc->LinesTotal());return {0,0};}
case 387:{InvalidateStyleRedraw();return {0,0};}
case 388:{SetRepresentations();return {0,0};}
case 389:{return {static_cast<sptr_t>(pdoc->dbcsCodePage),0};}
case 390:{imeInteraction = static_cast<IMEInteraction>(wParam);return {0,0};}
case 391:{return {static_cast<sptr_t>(static_cast<sptr_t>(imeInteraction)),0};}
case 392:{return {static_cast<sptr_t>(static_cast<sptr_t>(bidirectional)),0};}
case 393:{return {static_cast<sptr_t>(static_cast<sptr_t>(pdoc->LineCharacterIndex())),0};}
case 394:{pdoc->AllocateLineCharacterIndex(static_cast<LineCharacterIndexType>(wParam));return {0,0};}
case 395:{pdoc->ReleaseLineCharacterIndex(static_cast<LineCharacterIndexType>(wParam));return {0,0};}
case 396:{return {static_cast<sptr_t>(pdoc->LineFromPositionIndex(PositionFromUPtr(wParam), static_cast<LineCharacterIndexType>(lParam))),0};}
case 397:{return {static_cast<sptr_t>(pdoc->IndexLineStart(LineFromUPtr(wParam), static_cast<LineCharacterIndexType>(lParam))),0};}
case 398:{return {static_cast<sptr_t>(MarkerMax),0};}
case 399:{vs.markers[wParam].markType = static_cast<MarkerSymbol>(lParam);return {0,0};}
case 400:{vs.CalcLargestMarkerHeight();return {0,0};}
case 401:{InvalidateStyleData();return {0,0};}
case 402:{RedrawSelMargin();return {0,0};}
case 403:{return {static_cast<sptr_t>(MarkerMax),0};}
case 404:{return {static_cast<sptr_t>(static_cast<sptr_t>(vs.markers[wParam].markType)),0};}
case 405:{return {static_cast<sptr_t>(MarkerMax),0};}
case 406:{vs.markers[wParam].fore = ColourRGBA::FromIpRGB(lParam);return {0,0};}
case 407:{InvalidateStyleData();return {0,0};}
case 408:{RedrawSelMargin();return {0,0};}
case 409:{return {static_cast<sptr_t>(MarkerMax),0};}
case 410:{vs.markers[wParam].back = ColourRGBA::FromIpRGB(lParam);return {0,0};}
case 411:{InvalidateStyleData();return {0,0};}
case 412:{RedrawSelMargin();return {0,0};}
case 413:{return {static_cast<sptr_t>(MarkerMax),0};}
case 414:{vs.markers[wParam].backSelected = ColourRGBA::FromIpRGB(lParam);return {0,0};}
case 415:{InvalidateStyleData();return {0,0};}
case 416:{RedrawSelMargin();return {0,0};}
case 417:{return {static_cast<sptr_t>(MarkerMax),0};}
case 418:{vs.markers[wParam].fore = ColourRGBA(static_cast<int>(lParam));return {0,0};}
case 419:{InvalidateStyleData();return {0,0};}
case 420:{RedrawSelMargin();return {0,0};}
case 421:{return {static_cast<sptr_t>(MarkerMax),0};}
case 422:{vs.markers[wParam].back = ColourRGBA(static_cast<int>(lParam));return {0,0};}
case 423:{InvalidateStyleData();return {0,0};}
case 424:{RedrawSelMargin();return {0,0};}
case 425:{return {static_cast<sptr_t>(MarkerMax),0};}
case 426:{vs.markers[wParam].backSelected = ColourRGBA(static_cast<int>(lParam));return {0,0};}
case 427:{InvalidateStyleData();return {0,0};}
case 428:{RedrawSelMargin();return {0,0};}
case 429:{return {static_cast<sptr_t>(MarkerMax),0};}
case 430:{vs.markers[wParam].strokeWidth = static_cast<XYPOSITION>(lParam) / 100.0f;return {0,0};}
case 431:{InvalidateStyleData();return {0,0};}
case 432:{RedrawSelMargin();return {0,0};}
case 433:{marginView.highlightDelimiter.SetEnabled(wParam == 1);return {0,0};}
case 434:{RedrawSelMargin();return {0,0};}
case 435:{return {static_cast<sptr_t>(MarkerMax),0};}
case 436:{return {static_cast<sptr_t>(static_cast<Alpha>(lParam)),0};}
case 437:{return {static_cast<sptr_t>(Alpha::NoAlpha),0};}
case 438:{SetAppearance(vs.markers[wParam].alpha, Alpha::Opaque);return {0,0};}
case 439:{SetAppearance(vs.markers[wParam].layer, Layer::Base);return {0,0};}
case 440:{SetAppearance(vs.markers[wParam].alpha, static_cast<Alpha>(lParam));return {0,0};}
case 441:{SetAppearance(vs.markers[wParam].layer, Layer::OverText);return {0,0};}
case 442:{return {static_cast<sptr_t>(MarkerMax),0};}
case 443:{SetAppearance(vs.markers[wParam].layer, static_cast<Layer>(lParam));return {0,0};}
case 444:{return {static_cast<sptr_t>(MarkerMax),0};}
case 445:{return {static_cast<sptr_t>(static_cast<sptr_t>(vs.markers[wParam].layer)),0};}
case 446:{struct Local{}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{return {static_cast<sptr_t>(pdoc->AddMark(LineFromUPtr(wParam),static_cast<int>(lParam))),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,24,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 447:{pdoc->AddMarkSet(LineFromUPtr(wParam), static_cast<int>(lParam));return {0,0};}
case 448:{pdoc->DeleteMark(LineFromUPtr(wParam), static_cast<int>(lParam));return {0,0};}
case 449:{pdoc->DeleteAllMarks(static_cast<int>(wParam));return {0,0};}
case 450:{return {static_cast<sptr_t>(GetMark(LineFromUPtr(wParam))),0};}
case 451:{return {static_cast<sptr_t>(pdoc->MarkerNext(LineFromUPtr(wParam), static_cast<int>(lParam))),0};}
case 452:{struct Local{}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{return {static_cast<sptr_t>(GetMark(argument)),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,25,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 453:{return {static_cast<sptr_t>(MarkerMax),0};}
case 454:{vs.markers[wParam].SetXPM(ConstCharPtrFromSPtr(lParam));return {0,0};}
case 455:{vs.CalcLargestMarkerHeight();return {0,0};}
case 456:{InvalidateStyleData();return {0,0};}
case 457:{RedrawSelMargin();return {0,0};}
case 458:{sizeRGBAImage.x = static_cast<XYPOSITION>(wParam);return {0,0};}
case 459:{sizeRGBAImage.y = static_cast<XYPOSITION>(wParam);return {0,0};}
case 460:{scaleRGBAImage = static_cast<float>(wParam);return {0,0};}
case 461:{return {static_cast<sptr_t>(MarkerMax),0};}
case 462:{vs.markers[wParam].SetRGBAImage(sizeRGBAImage, scaleRGBAImage / 100.0f, ConstUCharPtrFromSPtr(lParam));return {0,0};}
case 463:{vs.CalcLargestMarkerHeight();return {0,0};}
case 464:{InvalidateStyleData();return {0,0};}
case 465:{RedrawSelMargin();return {0,0};}
case 466:{return {static_cast<sptr_t>(ValidMargin(wParam)),0};}
case 467:{vs.ms[wParam].style = static_cast<MarginType>(lParam);return {0,0};}
case 468:{InvalidateStyleRedraw();return {0,0};}
case 469:{return {static_cast<sptr_t>(ValidMargin(wParam)),0};}
case 470:{return {static_cast<sptr_t>(static_cast<sptr_t>(vs.ms[wParam].style)),0};}
case 471:{return {static_cast<sptr_t>(ValidMargin(wParam)),0};}
case 472:{return {static_cast<sptr_t>(vs.ms[wParam].width),0};}
case 473:{lastXChosen += static_cast<int>(lParam) - vs.ms[wParam].width;return {0,0};}
case 474:{vs.ms[wParam].width = static_cast<int>(lParam);return {0,0};}
case 475:{InvalidateStyleRedraw();return {0,0};}
case 476:{return {static_cast<sptr_t>(ValidMargin(wParam)),0};}
case 477:{return {static_cast<sptr_t>(vs.ms[wParam].width),0};}
case 478:{return {static_cast<sptr_t>(ValidMargin(wParam)),0};}
case 479:{vs.ms[wParam].mask = static_cast<int>(lParam);return {0,0};}
case 480:{InvalidateStyleRedraw();return {0,0};}
case 481:{return {static_cast<sptr_t>(ValidMargin(wParam)),0};}
case 482:{return {static_cast<sptr_t>(vs.ms[wParam].mask),0};}
case 483:{return {static_cast<sptr_t>(ValidMargin(wParam)),0};}
case 484:{vs.ms[wParam].sensitive=static_cast<decltype(vs.ms[wParam].sensitive)>(argument);return {0,0};}
case 485:{InvalidateStyleRedraw();return {0,0};}
case 486:{return {static_cast<sptr_t>(ValidMargin(wParam)),0};}
case 487:{return {static_cast<sptr_t>(vs.ms[wParam].sensitive),0};}
case 488:{return {static_cast<sptr_t>(ValidMargin(wParam)),0};}
case 489:{vs.ms[wParam].cursor = static_cast<CursorShape>(lParam);return {0,0};}
case 490:{return {static_cast<sptr_t>(ValidMargin(wParam)),0};}
case 491:{return {static_cast<sptr_t>(static_cast<sptr_t>(vs.ms[wParam].cursor)),0};}
case 492:{return {static_cast<sptr_t>(ValidMargin(wParam)),0};}
case 493:{vs.ms[wParam].back = ColourRGBA::FromIpRGB(lParam);return {0,0};}
case 494:{InvalidateStyleRedraw();return {0,0};}
case 495:{return {static_cast<sptr_t>(ValidMargin(wParam)),0};}
case 496:{return {static_cast<sptr_t>(vs.ms[wParam].back.OpaqueRGB()),0};}
case 497:{vs.ms.resize(wParam);return {0,0};}
case 498:{return {static_cast<sptr_t>(vs.ms.size()),0};}
case 499:{vs.ClearStyles();return {0,0};}
case 500:{InvalidateStyleRedraw();return {0,0};}
case 501:{StyleSetMessage(iMessage, wParam, lParam);return {0,0};}
case 502:{return {static_cast<sptr_t>(StyleGetMessage(iMessage, wParam, lParam)),0};}
case 503:{vs.ResetDefaultStyle();return {0,0};}
case 504:{InvalidateStyleRedraw();return {0,0};}
case 505:{return {static_cast<sptr_t>(vs.SetElementColour(static_cast<Element>(wParam), ColourRGBA(static_cast<int>(lParam)))),0};}
case 506:{InvalidateStyleRedraw();return {0,0};}
case 507:{return {static_cast<sptr_t>(vs.ElementColour(static_cast<Element>(wParam)).value_or(ColourRGBA()).AsInteger()),0};}
case 508:{return {static_cast<sptr_t>(vs.ResetElement(static_cast<Element>(wParam))),0};}
case 509:{InvalidateStyleRedraw();return {0,0};}
case 510:{return {static_cast<sptr_t>(vs.ElementColour(static_cast<Element>(wParam)).has_value()),0};}
case 511:{return {static_cast<sptr_t>(vs.ElementAllowsTranslucent(static_cast<Element>(wParam))),0};}
case 512:{return {static_cast<sptr_t>(vs.elementBaseColours[static_cast<Element>(wParam)].value_or(ColourRGBA()).AsInteger()),0};}
case 513:{vs.SetFontLocaleName(ConstCharPtrFromSPtr(lParam));return {0,0};}
case 514:{InvalidateStyleRedraw();return {0,0};}
case 515:{return {static_cast<sptr_t>(StringResult(lParam, vs.localeName.c_str())),0};}
case 516:{return {static_cast<sptr_t>(pdoc->SetLineState(LineFromUPtr(wParam), static_cast<int>(lParam))),0};}
case 517:{return {static_cast<sptr_t>(pdoc->GetLineState(LineFromUPtr(wParam))),0};}
case 518:{return {static_cast<sptr_t>(pdoc->GetMaxLineState()),0};}
case 519:{return {static_cast<sptr_t>(static_cast<bool>(vs.ElementColour(Element::CaretLineBack))),0};}
case 520:{return {static_cast<sptr_t>(vs.elementColours.count(Element::CaretLineBack)),0};}
case 521:{vs.elementColours[Element::CaretLineBack] = ColourRGBA(maximumByte, maximumByte, 0);return {0,0};}
case 522:{InvalidateStyleRedraw();return {0,0};}
case 523:{return {static_cast<sptr_t>(vs.ResetElement(Element::CaretLineBack)),0};}
case 524:{InvalidateStyleRedraw();return {0,0};}
case 525:{return {static_cast<sptr_t>(vs.caretLine.alwaysShow),0};}
case 526:{vs.caretLine.alwaysShow = static_cast<bool>(argument);return {0,0};}
case 527:{InvalidateStyleRedraw();return {0,0};}
case 528:{return {static_cast<sptr_t>(vs.caretLine.subLine),0};}
case 529:{vs.caretLine.subLine = static_cast<bool>(argument);return {0,0};}
case 530:{InvalidateStyleRedraw();return {0,0};}
case 531:{return {static_cast<sptr_t>(vs.caretLine.frame),0};}
case 532:{SetAppearance(vs.caretLine.frame, static_cast<int>(wParam));return {0,0};}
case 533:{return {static_cast<sptr_t>(vs.ElementColourForced(Element::CaretLineBack).OpaqueRGB()),0};}
case 534:{vs.SetElementRGB(Element::CaretLineBack, static_cast<int>(wParam));return {0,0};}
case 535:{InvalidateStyleRedraw();return {0,0};}
case 536:{return {static_cast<sptr_t>(static_cast<sptr_t>(vs.caretLine.layer)),0};}
case 537:{return {static_cast<sptr_t>(vs.caretLine.layer),0};}
case 538:{return {static_cast<sptr_t>(static_cast<Layer>(wParam)),0};}
case 539:{vs.caretLine.layer = static_cast<Layer>(wParam);return {0,0};}
case 540:{UpdateBaseElements();return {0,0};}
case 541:{InvalidateStyleRedraw();return {0,0};}
case 542:{return {static_cast<sptr_t>(vs.caretLine.layer),0};}
case 543:{return {static_cast<sptr_t>(Layer::Base),0};}
case 544:{return {static_cast<sptr_t>(static_cast<sptr_t>(Alpha::NoAlpha)),0};}
case 545:{return {static_cast<sptr_t>(vs.ElementColour(Element::CaretLineBack).value_or(ColourRGBA()).GetAlpha()),0};}
case 546:{struct Local{}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{return {static_cast<sptr_t>(static_cast<Alpha>(wParam)),0};}
case 1:{return {static_cast<sptr_t>(static_cast<int>(Alpha::NoAlpha)),0};}
case 2:{return {static_cast<sptr_t>(static_cast<int>(Layer::Base)),0};}
case 3:{return {static_cast<sptr_t>(static_cast<int>(Layer::OverText)),0};}
case 4:{vs.caretLine.layer=static_cast<Layer>(argument);return {0,0};}
case 5:{return {static_cast<sptr_t>(vs.ElementColour(Element::CaretLineBack).has_value()),0};}
case 6:{vs.SetElementAlpha(Element::CaretLineBack,static_cast<int>(wParam));return {0,0};}
case 7:{InvalidateStyleRedraw();return {0,0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,26,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 547:{return {static_cast<sptr_t>(pcs->DisplayFromDoc(LineFromUPtr(wParam))),0};}
case 548:{return {static_cast<sptr_t>(pcs->DocFromDisplay(LineFromUPtr(wParam))),0};}
case 549:{return {static_cast<sptr_t>(WrapCount(LineFromUPtr(wParam))),0};}
case 550:{struct Local{}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{return {static_cast<sptr_t>(pdoc->SetLevel(LineFromUPtr(wParam),static_cast<int>(lParam))),0};}
case 1:{return {static_cast<sptr_t>(static_cast<int>(lParam)),0};}
case 2:{RedrawSelMargin();return {0,0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,27,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 551:{return {static_cast<sptr_t>(pdoc->GetLevel(LineFromUPtr(wParam))),0};}
case 552:{return {static_cast<sptr_t>(pdoc->GetLastChild(LineFromUPtr(wParam), OptionalFoldLevel(lParam))),0};}
case 553:{return {static_cast<sptr_t>(pdoc->GetFoldParent(LineFromUPtr(wParam))),0};}
case 554:{pcs->SetVisible(LineFromUPtr(wParam), lParam, true);return {0,0};}
case 555:{SetScrollBars();return {0,0};}
case 556:{Redraw();return {0,0};}
case 557:{pcs->SetVisible(LineFromUPtr(wParam), lParam, false);return {0,0};}
case 558:{SetScrollBars();return {0,0};}
case 559:{Redraw();return {0,0};}
case 560:{return {static_cast<sptr_t>(pcs->GetVisible(LineFromUPtr(wParam))),0};}
case 561:{return {static_cast<sptr_t>(pcs->HiddenLines()),0};}
case 562:{SetFoldExpanded(LineFromUPtr(wParam), lParam != 0);return {0,0};}
case 563:{return {static_cast<sptr_t>(pcs->GetExpanded(LineFromUPtr(wParam))),0};}
case 564:{foldAutomatic = static_cast<AutomaticFold>(wParam);return {0,0};}
case 565:{return {static_cast<sptr_t>(static_cast<sptr_t>(foldAutomatic)),0};}
case 566:{foldFlags = static_cast<FoldFlag>(wParam);return {0,0};}
case 567:{Redraw();return {0,0};}
case 568:{pcs->SetFoldDisplayText(LineFromUPtr(wParam), ConstCharPtrFromSPtr(lParam));return {0,0};}
case 569:{FoldLine(LineFromUPtr(wParam), FoldAction::Toggle);return {0,0};}
case 570:{foldDisplayTextStyle = static_cast<FoldDisplayTextStyle>(wParam);return {0,0};}
case 571:{Redraw();return {0,0};}
case 572:{return {static_cast<sptr_t>(static_cast<sptr_t>(foldDisplayTextStyle)),0};}
case 573:{SetDefaultFoldDisplayText(ConstCharPtrFromSPtr(lParam));return {0,0};}
case 574:{Redraw();return {0,0};}
case 575:{return {static_cast<sptr_t>(StringResult(lParam, GetDefaultFoldDisplayText())),0};}
case 576:{FoldLine(LineFromUPtr(wParam), FoldAction::Toggle);return {0,0};}
case 577:{FoldLine(LineFromUPtr(wParam), static_cast<FoldAction>(lParam));return {0,0};}
case 578:{FoldExpand(LineFromUPtr(wParam), static_cast<FoldAction>(lParam), pdoc->GetFoldLevel(LineFromUPtr(wParam)));return {0,0};}
case 579:{FoldAll(static_cast<FoldAction>(wParam));return {0,0};}
case 580:{FoldExpand(LineFromUPtr(wParam), FoldAction::Expand, static_cast<FoldLevel>(lParam));return {0,0};}
case 581:{return {static_cast<sptr_t>(ContractedFoldNext(LineFromUPtr(wParam))),0};}
case 582:{EnsureLineVisible(LineFromUPtr(wParam), false);return {0,0};}
case 583:{EnsureLineVisible(LineFromUPtr(wParam), true);return {0,0};}
case 584:{ScrollRange(SelectionRange(PositionFromUPtr(wParam), lParam));return {0,0};}
case 585:{SearchAnchor();return {0,0};}
case 586:{return {static_cast<sptr_t>(SearchText(iMessage, wParam, lParam)),0};}
case 587:{caretPolicies.x = CaretPolicySlop(wParam, lParam);return {0,0};}
case 588:{caretPolicies.y = CaretPolicySlop(wParam, lParam);return {0,0};}
case 589:{visiblePolicy = VisiblePolicySlop(wParam, lParam);return {0,0};}
case 590:{return {static_cast<sptr_t>(LinesOnScreen()),0};}
case 591:{vs.elementColours[Element::SelectionText] = OptionalColour(wParam, lParam);return {0,0};}
case 592:{vs.elementColours[Element::SelectionAdditionalText] = OptionalColour(wParam, lParam);return {0,0};}
case 593:{InvalidateStyleRedraw();return {0,0};}
case 594:{vs.SetElementRGB(Element::SelectionBack, static_cast<int>(lParam));return {0,0};}
case 595:{vs.SetElementRGB(Element::SelectionAdditionalBack, static_cast<int>(lParam));return {0,0};}
case 596:{vs.ResetElement(Element::SelectionBack);return {0,0};}
case 597:{vs.ResetElement(Element::SelectionAdditionalBack);return {0,0};}
case 598:{InvalidateStyleRedraw();return {0,0};}
case 599:{struct Local{}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{return {static_cast<sptr_t>(static_cast<Alpha>(wParam)),0};}
case 1:{return {static_cast<sptr_t>(static_cast<int>(Alpha::NoAlpha)),0};}
case 2:{return {static_cast<sptr_t>(static_cast<int>(Layer::Base)),0};}
case 3:{return {static_cast<sptr_t>(static_cast<int>(Layer::OverText)),0};}
case 4:{return {static_cast<sptr_t>(static_cast<int>(vs.selection.layer)),0};}
case 5:{vs.selection.layer=static_cast<Layer>(argument);return {0,0};}
case 6:{UpdateBaseElements();return {0,0};}
case 7:{vs.SetElementAlpha(Element::SelectionBack,static_cast<int>(wParam));return {0,0};}
case 8:{vs.SetElementAlpha(Element::SelectionAdditionalBack,static_cast<int>(wParam));return {0,0};}
case 9:{vs.SetElementAlpha(Element::SelectionSecondaryBack,static_cast<int>(wParam));return {0,0};}
case 10:{vs.SetElementAlpha(Element::SelectionInactiveBack,static_cast<int>(wParam));return {0,0};}
case 11:{InvalidateStyleRedraw();return {0,0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,28,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 600:{return {static_cast<sptr_t>(vs.selection.layer),0};}
case 601:{return {static_cast<sptr_t>(Layer::Base),0};}
case 602:{return {static_cast<sptr_t>(static_cast<sptr_t>(Alpha::NoAlpha)),0};}
case 603:{return {static_cast<sptr_t>(vs.ElementColourForced(Element::SelectionBack).GetAlpha()),0};}
case 604:{return {static_cast<sptr_t>(vs.selection.eolFilled),0};}
case 605:{vs.selection.eolFilled = static_cast<bool>(argument);return {0,0};}
case 606:{InvalidateStyleRedraw();return {0,0};}
case 607:{return {static_cast<sptr_t>(vs.SetElementColourOptional(Element::WhiteSpace, wParam, lParam)),0};}
case 608:{InvalidateStyleRedraw();return {0,0};}
case 609:{return {static_cast<sptr_t>(vs.SetElementColourOptional(Element::WhiteSpaceBack, wParam, lParam)),0};}
case 610:{InvalidateStyleRedraw();return {0,0};}
case 611:{return {static_cast<sptr_t>(vs.selection.layer),0};}
case 612:{return {static_cast<sptr_t>(static_cast<Layer>(wParam)),0};}
case 613:{vs.selection.layer = static_cast<Layer>(wParam);return {0,0};}
case 614:{UpdateBaseElements();return {0,0};}
case 615:{InvalidateStyleRedraw();return {0,0};}
case 616:{return {static_cast<sptr_t>(static_cast<sptr_t>(vs.selection.layer)),0};}
case 617:{vs.elementColours[Element::Caret] = ColourRGBA::FromIpRGB(SPtrFromUPtr(wParam));return {0,0};}
case 618:{InvalidateStyleRedraw();return {0,0};}
case 619:{return {static_cast<sptr_t>(vs.ElementColourForced(Element::Caret).OpaqueRGB()),0};}
case 620:{struct Local{}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{return {static_cast<sptr_t>(static_cast<int>(static_cast<CaretStyle>(wParam))),0};}
case 1:{return {static_cast<sptr_t>(static_cast<int>(CaretStyle::Block|CaretStyle::OverstrikeBlock|CaretStyle::Curses|CaretStyle::BlockAfter)),0};}
case 2:{return {static_cast<sptr_t>(static_cast<int>(CaretStyle::Line)),0};}
case 3:{SetAppearance(vs.caret.style,static_cast<CaretStyle>(argument));return {0,0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,29,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 621:{return {static_cast<sptr_t>(static_cast<sptr_t>(vs.caret.style)),0};}
case 622:{struct Local{}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{return {static_cast<sptr_t>(static_cast<int>(wParam)),0};}
case 1:{SetAppearance(vs.caret.width,static_cast<int>(argument));return {0,0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,30,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 623:{return {static_cast<sptr_t>(vs.caret.width),0};}
case 624:{kmap.AssignCmdKey(KeysFromWParam(wParam),
			KeyModFromWParam(wParam), static_cast<Message>(lParam));return {0,0};}
case 625:{kmap.AssignCmdKey(KeysFromWParam(wParam),
			KeyModFromWParam(wParam), Message::Null);return {0,0};}
case 626:{kmap.Clear();return {0,0};}
case 627:{return {static_cast<sptr_t>(IndicatorMax),0};}
case 628:{return {static_cast<sptr_t>(vs.indicators[wParam].SetStyle(static_cast<IndicatorStyle>(lParam))),0};}
case 629:{InvalidateStyleRedraw();return {0,0};}
case 630:{return {static_cast<sptr_t>(IndicatorMax),0};}
case 631:{return {static_cast<sptr_t>(static_cast<sptr_t>(vs.indicators[wParam].sacNormal.style)),0};}
case 632:{return {static_cast<sptr_t>(IndicatorMax),0};}
case 633:{return {static_cast<sptr_t>(vs.indicators[wParam].SetFore(ColourRGBA::FromIpRGB(lParam))),0};}
case 634:{InvalidateStyleRedraw();return {0,0};}
case 635:{return {static_cast<sptr_t>(IndicatorMax),0};}
case 636:{return {static_cast<sptr_t>(vs.indicators[wParam].sacNormal.fore.OpaqueRGB()),0};}
case 637:{return {static_cast<sptr_t>(IndicatorMax),0};}
case 638:{SetAppearance(vs.indicators[wParam].sacHover.style, static_cast<IndicatorStyle>(lParam));return {0,0};}
case 639:{return {static_cast<sptr_t>(IndicatorMax),0};}
case 640:{return {static_cast<sptr_t>(static_cast<sptr_t>(vs.indicators[wParam].sacHover.style)),0};}
case 641:{return {static_cast<sptr_t>(IndicatorMax),0};}
case 642:{SetAppearance(vs.indicators[wParam].sacHover.fore, ColourRGBA::FromIpRGB(lParam));return {0,0};}
case 643:{return {static_cast<sptr_t>(IndicatorMax),0};}
case 644:{return {static_cast<sptr_t>(vs.indicators[wParam].sacHover.fore.OpaqueRGB()),0};}
case 645:{return {static_cast<sptr_t>(IndicatorMax),0};}
case 646:{SetAppearance(vs.indicators[wParam].attributes, static_cast<IndicFlag>(lParam));return {0,0};}
case 647:{return {static_cast<sptr_t>(IndicatorMax),0};}
case 648:{return {static_cast<sptr_t>(static_cast<sptr_t>(vs.indicators[wParam].Flags())),0};}
case 649:{return {static_cast<sptr_t>(IndicatorMax),0};}
case 650:{SetAppearance(vs.indicators[wParam].under, lParam != 0);return {0,0};}
case 651:{return {static_cast<sptr_t>(IndicatorMax),0};}
case 652:{return {static_cast<sptr_t>(vs.indicators[wParam].under),0};}
case 653:{return {static_cast<sptr_t>(IndicatorMax),0};}
case 654:{SetAppearance(vs.indicators[wParam].fillAlpha, static_cast<int>(lParam));return {0,0};}
case 655:{return {static_cast<sptr_t>(IndicatorMax),0};}
case 656:{return {static_cast<sptr_t>(vs.indicators[wParam].fillAlpha),0};}
case 657:{return {static_cast<sptr_t>(IndicatorMax),0};}
case 658:{SetAppearance(vs.indicators[wParam].outlineAlpha, static_cast<int>(lParam));return {0,0};}
case 659:{return {static_cast<sptr_t>(IndicatorMax),0};}
case 660:{return {static_cast<sptr_t>(vs.indicators[wParam].outlineAlpha),0};}
case 661:{return {static_cast<sptr_t>(IndicatorMax),0};}
case 662:{return {static_cast<sptr_t>(strokeWidthMax),0};}
case 663:{SetAppearance(vs.indicators[wParam].strokeWidth, static_cast<XYPOSITION>(lParam) / strokeWidthScale);return {0,0};}
case 664:{return {static_cast<sptr_t>(IndicatorMax),0};}
case 665:{return {static_cast<sptr_t>(std::lround(vs.indicators[wParam].strokeWidth * strokeWidthScale)),0};}
case 666:{pdoc->DecorationSetCurrentIndicator(static_cast<int>(wParam));return {0,0};}
case 667:{return {static_cast<sptr_t>(pdoc->decorations->GetCurrentIndicator()),0};}
case 668:{pdoc->decorations->SetCurrentValue(static_cast<int>(wParam));return {0,0};}
case 669:{return {static_cast<sptr_t>(pdoc->decorations->GetCurrentValue()),0};}
case 670:{pdoc->DecorationFillRange(PositionFromUPtr(wParam),
			pdoc->decorations->GetCurrentValue(), lParam);return {0,0};}
case 671:{pdoc->DecorationFillRange(PositionFromUPtr(wParam), 0,
			lParam);return {0,0};}
case 672:{return {static_cast<sptr_t>(pdoc->decorations->AllOnFor(PositionFromUPtr(wParam))),0};}
case 673:{return {static_cast<sptr_t>(pdoc->decorations->ValueAt(static_cast<int>(wParam), lParam)),0};}
case 674:{return {static_cast<sptr_t>(pdoc->decorations->Start(static_cast<int>(wParam), lParam)),0};}
case 675:{return {static_cast<sptr_t>(pdoc->decorations->End(static_cast<int>(wParam), lParam)),0};}
case 676:{return {static_cast<sptr_t>(KeyCommand(iMessage)),0};}
case 677:{SetBraceHighlight(PositionFromUPtr(wParam), lParam, StyleBraceLight);return {0,0};}
case 678:{return {static_cast<sptr_t>(static_cast<size_t>(lParam)),0};}
case 679:{return {static_cast<sptr_t>(IndicatorMax),0};}
case 680:{vs.braceHighlightIndicatorSet=static_cast<decltype(vs.braceHighlightIndicatorSet)>(argument);return {0,0};}
case 681:{vs.braceHighlightIndicator = static_cast<int>(lParam);return {0,0};}
case 682:{SetBraceHighlight(PositionFromUPtr(wParam), -1, StyleBraceBad);return {0,0};}
case 683:{return {static_cast<sptr_t>(static_cast<size_t>(lParam)),0};}
case 684:{return {static_cast<sptr_t>(IndicatorMax),0};}
case 685:{vs.braceBadLightIndicatorSet=static_cast<decltype(vs.braceBadLightIndicatorSet)>(argument);return {0,0};}
case 686:{vs.braceBadLightIndicator = static_cast<int>(lParam);return {0,0};}
case 687:{return {static_cast<sptr_t>(pdoc->BraceMatch(PositionFromUPtr(wParam), lParam, 0, false)),0};}
case 688:{return {static_cast<sptr_t>(pdoc->BraceMatch(PositionFromUPtr(wParam), 0, lParam, true)),0};}
case 689:{return {static_cast<sptr_t>(vs.viewEOL),0};}
case 690:{SetAppearance(vs.viewEOL, wParam != 0);return {0,0};}
case 691:{return {static_cast<sptr_t>(SetAppearance(vs.zoomLevel, static_cast<int>(wParam))),0};}
case 692:{NotifyZoom();return {0,0};}
case 693:{return {static_cast<sptr_t>(vs.zoomLevel),0};}
case 694:{return {static_cast<sptr_t>(vs.theEdge.column),0};}
case 695:{SetAppearance(vs.theEdge.column, static_cast<int>(wParam));return {0,0};}
case 696:{return {static_cast<sptr_t>(static_cast<sptr_t>(vs.edgeState)),0};}
case 697:{SetAppearance(vs.edgeState, static_cast<EdgeVisualStyle>(wParam));return {0,0};}
case 698:{return {static_cast<sptr_t>(vs.theEdge.colour.OpaqueRGB()),0};}
case 699:{SetAppearance(vs.theEdge.colour, ColourRGBA::FromIpRGB(SPtrFromUPtr(wParam)));return {0,0};}
case 700:{vs.AddMultiEdge(static_cast<int>(wParam), ColourRGBA::FromIpRGB(lParam));return {0,0};}
case 701:{InvalidateStyleRedraw();return {0,0};}
case 702:{std::vector<EdgeProperties>().swap(vs.theMultiEdge);return {0,0};}
case 703:{InvalidateStyleRedraw();return {0,0};}
case 704:{struct Local{}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{return {static_cast<sptr_t>(vs.theMultiEdge.size()),0};}
case 1:{return {static_cast<sptr_t>(vs.theMultiEdge[wParam].column),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,31,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 705:{return {static_cast<sptr_t>(static_cast<sptr_t>(Accessibility::Disabled)),0};}
case 706:{return {static_cast<sptr_t>(SPtrFromPtr(pdoc->AsDocumentEditable())),0};}
case 707:{CancelModes();return {0,0};}
case 708:{SetDocPointer(static_cast<Document *>(static_cast<IDocumentEditable *>(PtrFromSPtr(lParam))));return {0,0};}
case 709:{return {static_cast<sptr_t>(0),0};}
case 710:{struct Local{Document* document{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{local.document=new Document(static_cast<DocumentOption>(lParam));return {0,0};}
case 1:{local.document->AddRef();return {0,0};}
case 2:{local.document->Allocate(PositionFromUPtr(wParam));return {0,0};}
case 3:{pcs=ContractionStateCreate(pdoc->IsLarge());return {0,0};}
case 4:{return {static_cast<sptr_t>(SPtrFromPtr(local.document->AsDocumentEditable())),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,32,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 711:{(static_cast<IDocumentEditable *>(PtrFromSPtr(lParam)))->AddRef();return {0,0};}
case 712:{(static_cast<IDocumentEditable *>(PtrFromSPtr(lParam)))->Release();return {0,0};}
case 713:{return {static_cast<sptr_t>(static_cast<sptr_t>(pdoc->Options())),0};}
case 714:{struct Local{Document* document{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{local.document=new Document(static_cast<DocumentOption>(lParam));return {0,0};}
case 1:{local.document->AddRef();return {0,0};}
case 2:{local.document->Allocate(PositionFromUPtr(wParam));return {0,0};}
case 3:{local.document->SetUndoCollection(false);return {0,0};}
case 4:{pcs=ContractionStateCreate(pdoc->IsLarge());return {0,0};}
case 5:{return {static_cast<sptr_t>(SPtrFromPtr(static_cast<ILoader*>(local.document))),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,33,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 715:{modEventMask = static_cast<ModificationFlags>(wParam);return {0,0};}
case 716:{return {static_cast<sptr_t>(0),0};}
case 717:{return {static_cast<sptr_t>(static_cast<sptr_t>(modEventMask)),0};}
case 718:{commandEvents = static_cast<bool>(wParam);return {0,0};}
case 719:{return {static_cast<sptr_t>(0),0};}
case 720:{return {static_cast<sptr_t>(commandEvents),0};}
case 721:{pdoc->ConvertLineEnds(static_cast<EndOfLine>(wParam));return {0,0};}
case 722:{SetSelection(sel.MainCaret(), sel.MainAnchor());return {0,0};}
case 723:{return {static_cast<sptr_t>(0),0};}
case 724:{lengthForEncode = PositionFromUPtr(wParam);return {0,0};}
case 725:{return {static_cast<sptr_t>(0),0};}
case 726:{return {static_cast<sptr_t>(sel.selType),0};}
case 727:{return {static_cast<sptr_t>(Selection::SelTypes::rectangle),0};}
case 728:{SetSelectionMode(wParam, true);return {0,0};}
case 729:{SetSelectionMode(wParam, false);return {0,0};}
case 730:{struct Local{}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{return {static_cast<sptr_t>(static_cast<int>(sel.selType)),0};}
case 1:{return {static_cast<sptr_t>(static_cast<int>(Selection::SelTypes::stream)),0};}
case 2:{return {static_cast<sptr_t>(static_cast<int>(SelectionMode::Stream)),0};}
case 3:{return {static_cast<sptr_t>(static_cast<int>(Selection::SelTypes::rectangle)),0};}
case 4:{return {static_cast<sptr_t>(static_cast<int>(SelectionMode::Rectangle)),0};}
case 5:{return {static_cast<sptr_t>(static_cast<int>(Selection::SelTypes::lines)),0};}
case 6:{return {static_cast<sptr_t>(static_cast<int>(SelectionMode::Lines)),0};}
case 7:{return {static_cast<sptr_t>(static_cast<int>(Selection::SelTypes::thin)),0};}
case 8:{return {static_cast<sptr_t>(static_cast<int>(SelectionMode::Thin)),0};}
case 9:{return {static_cast<sptr_t>(static_cast<int>(SelectionMode::Stream)),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,34,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 731:{sel.SetMoveExtends(static_cast<bool>(argument));return {0,0};}
case 732:{return {static_cast<sptr_t>(sel.MoveExtends()),0};}
case 733:{struct Local{std::optional<SelectionSegment> segment{};SelectionSegment portion{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{local.segment.emplace(pdoc->LineStart(LineFromUPtr(wParam)),pdoc->LineEnd(LineFromUPtr(wParam)));return {0,0};}
case 1:{return {static_cast<sptr_t>(sel.Count()),0};}
case 2:{local.portion=sel.Range(static_cast<size_t>(argument)).Intersect(*local.segment);return {0,0};}
case 3:{return {static_cast<sptr_t>(local.portion.start.IsValid()),0};}
case 4:{return {static_cast<sptr_t>(static_cast<int>(iMessage)),0};}
case 5:{return {static_cast<sptr_t>(static_cast<int>(Message::GetLineSelStartPosition)),0};}
case 6:{return {static_cast<sptr_t>(local.portion.start.Position()),0};}
case 7:{return {static_cast<sptr_t>(local.portion.end.Position()),0};}
case 8:{return {static_cast<sptr_t>(Sci::invalidPosition),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,35,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 734:{return {static_cast<sptr_t>(inOverstrike),0};}
case 735:{inOverstrike=static_cast<decltype(inOverstrike)>(argument);return {0,0};}
case 736:{ContainerNeedsUpdate(Update::Selection);return {0,0};}
case 737:{ShowCaretAtCurrentPosition();return {0,0};}
case 738:{SetIdle(true);return {0,0};}
case 739:{return {static_cast<sptr_t>(inOverstrike),0};}
case 740:{SetFocusState(static_cast<bool>(argument));return {0,0};}
case 741:{return {static_cast<sptr_t>(hasFocus),0};}
case 742:{errorStatus = static_cast<Status>(wParam);return {0,0};}
case 743:{return {static_cast<sptr_t>(static_cast<sptr_t>(errorStatus)),0};}
case 744:{mouseDownCaptures = static_cast<bool>(argument);return {0,0};}
case 745:{return {static_cast<sptr_t>(mouseDownCaptures),0};}
case 746:{mouseWheelCaptures = static_cast<bool>(argument);return {0,0};}
case 747:{return {static_cast<sptr_t>(mouseWheelCaptures),0};}
case 748:{cursorMode = static_cast<CursorShape>(wParam);return {0,0};}
case 749:{DisplayCursor(Window::Cursor::text);return {0,0};}
case 750:{return {static_cast<sptr_t>(static_cast<sptr_t>(cursorMode)),0};}
case 751:{SetAppearance(vs.controlCharSymbol, static_cast<int>(wParam));return {0,0};}
case 752:{return {static_cast<sptr_t>(vs.controlCharSymbol),0};}
case 753:{reprs->SetRepresentation(ConstCharPtrFromUPtr(wParam), ConstCharPtrFromSPtr(lParam));return {0,0};}
case 754:{struct Local{const Representation* representation{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{local.representation=reprs->RepresentationFromCharacter(ConstCharPtrFromUPtr(wParam));return {0,0};}
case 1:{return {static_cast<sptr_t>(reinterpret_cast<intptr_t>(local.representation)),0};}
case 2:{return {static_cast<sptr_t>(StringResult(lParam,local.representation->stringRep.c_str())),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,36,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 755:{reprs->ClearRepresentation(ConstCharPtrFromUPtr(wParam));return {0,0};}
case 756:{SetRepresentations();return {0,0};}
case 757:{reprs->SetRepresentationAppearance(ConstCharPtrFromUPtr(wParam), static_cast<RepresentationAppearance>(lParam));return {0,0};}
case 758:{struct Local{const Representation* representation{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{local.representation=reprs->RepresentationFromCharacter(ConstCharPtrFromUPtr(wParam));return {0,0};}
case 1:{return {static_cast<sptr_t>(reinterpret_cast<intptr_t>(local.representation)),0};}
case 2:{return {static_cast<sptr_t>(static_cast<sptr_t>(local.representation->appearance)),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,37,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 759:{reprs->SetRepresentationColour(ConstCharPtrFromUPtr(wParam), ColourRGBA(static_cast<int>(lParam)));return {0,0};}
case 760:{struct Local{const Representation* representation{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{local.representation=reprs->RepresentationFromCharacter(ConstCharPtrFromUPtr(wParam));return {0,0};}
case 1:{return {static_cast<sptr_t>(reinterpret_cast<intptr_t>(local.representation)),0};}
case 2:{return {static_cast<sptr_t>(local.representation->colour.AsInteger()),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,38,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 761:{recordingMacro = true;return {0,0};}
case 762:{return {static_cast<sptr_t>(0),0};}
case 763:{recordingMacro = false;return {0,0};}
case 764:{return {static_cast<sptr_t>(0),0};}
case 765:{MoveCaretInsideView();return {0,0};}
case 766:{SetAppearance(vs.foldmarginColour, OptionalColour(wParam, lParam));return {0,0};}
case 767:{SetAppearance(vs.foldmarginHighlightColour, OptionalColour(wParam, lParam));return {0,0};}
case 768:{return {static_cast<sptr_t>(vs.SetElementColourOptional(Element::HotSpotActive, wParam, lParam)),0};}
case 769:{InvalidateStyleRedraw();return {0,0};}
case 770:{return {static_cast<sptr_t>(vs.ElementColour(Element::HotSpotActive).value_or(ColourRGBA()).OpaqueRGB()),0};}
case 771:{return {static_cast<sptr_t>(vs.SetElementColourOptional(Element::HotSpotActiveBack, wParam, lParam)),0};}
case 772:{InvalidateStyleRedraw();return {0,0};}
case 773:{return {static_cast<sptr_t>(vs.ElementColour(Element::HotSpotActiveBack).value_or(ColourRGBA()).OpaqueRGB()),0};}
case 774:{vs.hotspotUnderline = static_cast<bool>(argument);return {0,0};}
case 775:{InvalidateStyleRedraw();return {0,0};}
case 776:{return {static_cast<sptr_t>(vs.hotspotUnderline),0};}
case 777:{hotspotSingleLine = static_cast<bool>(argument);return {0,0};}
case 778:{InvalidateStyleRedraw();return {0,0};}
case 779:{return {static_cast<sptr_t>(hotspotSingleLine),0};}
case 780:{convertPastes = static_cast<bool>(argument);return {0,0};}
case 781:{return {static_cast<sptr_t>(convertPastes),0};}
case 782:{return {static_cast<sptr_t>(SPtrFromPtr(pdoc->BufferPointer())),0};}
case 783:{return {static_cast<sptr_t>(SPtrFromPtr(pdoc->RangePointer(
			PositionFromUPtr(wParam), lParam))),0};}
case 784:{return {static_cast<sptr_t>(pdoc->GapPosition()),0};}
case 785:{changeHistoryOption = static_cast<ChangeHistoryOption>(wParam);return {0,0};}
case 786:{pdoc->ChangeHistorySet(wParam & 1);return {0,0};}
case 787:{return {static_cast<sptr_t>(static_cast<sptr_t>(changeHistoryOption)),0};}
case 788:{ChangeUndoSelectionHistory(static_cast<UndoSelectionHistoryOption>(wParam));return {0,0};}
case 789:{return {static_cast<sptr_t>(static_cast<sptr_t>(undoSelectionHistoryOption)),0};}
case 790:{SetSelectionFromSerialized(ConstCharPtrFromSPtr(lParam));return {0,0};}
case 791:{struct Local{std::optional<std::string> text{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{local.text.emplace(sel.ToString());return {0,0};}
case 1:{return {static_cast<sptr_t>(BytesResult(lParam,*local.text)),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,39,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 792:{vs.extraAscent = static_cast<int>(wParam);return {0,0};}
case 793:{InvalidateStyleRedraw();return {0,0};}
case 794:{return {static_cast<sptr_t>(vs.extraAscent),0};}
case 795:{vs.extraDescent = static_cast<int>(wParam);return {0,0};}
case 796:{InvalidateStyleRedraw();return {0,0};}
case 797:{return {static_cast<sptr_t>(vs.extraDescent),0};}
case 798:{vs.marginStyleOffset = static_cast<int>(wParam);return {0,0};}
case 799:{InvalidateStyleRedraw();return {0,0};}
case 800:{return {static_cast<sptr_t>(vs.marginStyleOffset),0};}
case 801:{marginOptions = static_cast<MarginOption>(wParam);return {0,0};}
case 802:{return {static_cast<sptr_t>(static_cast<sptr_t>(marginOptions)),0};}
case 803:{pdoc->MarginSetText(LineFromUPtr(wParam), ConstCharPtrFromSPtr(lParam));return {0,0};}
case 804:{struct Local{std::optional<StyledText> styled{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{local.styled.emplace(pdoc->MarginStyledText(LineFromUPtr(wParam)));return {0,0};}
case 1:{return {static_cast<sptr_t>(BytesResult(lParam,local.styled->AsView())),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,40,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 805:{pdoc->MarginSetStyle(LineFromUPtr(wParam), static_cast<int>(lParam));return {0,0};}
case 806:{struct Local{std::optional<StyledText> styled{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{local.styled.emplace(pdoc->MarginStyledText(LineFromUPtr(wParam)));return {0,0};}
case 1:{return {static_cast<sptr_t>(local.styled->style),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,41,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 807:{pdoc->MarginSetStyles(LineFromUPtr(wParam), ConstUCharPtrFromSPtr(lParam));return {0,0};}
case 808:{struct Local{std::optional<StyledText> styled{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{local.styled.emplace(pdoc->MarginStyledText(LineFromUPtr(wParam)));return {0,0};}
case 1:{return {static_cast<sptr_t>(BytesResult(lParam,local.styled->styles,local.styled->length)),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,42,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 809:{pdoc->MarginClearAll();return {0,0};}
case 810:{pdoc->AnnotationSetText(LineFromUPtr(wParam), ConstCharPtrFromSPtr(lParam));return {0,0};}
case 811:{struct Local{std::optional<StyledText> styled{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{local.styled.emplace(pdoc->AnnotationStyledText(LineFromUPtr(wParam)));return {0,0};}
case 1:{return {static_cast<sptr_t>(BytesResult(lParam,local.styled->AsView())),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,43,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 812:{struct Local{std::optional<StyledText> styled{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{local.styled.emplace(pdoc->AnnotationStyledText(LineFromUPtr(wParam)));return {0,0};}
case 1:{return {static_cast<sptr_t>(local.styled->style),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,44,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 813:{pdoc->AnnotationSetStyle(LineFromUPtr(wParam), static_cast<int>(lParam));return {0,0};}
case 814:{pdoc->AnnotationSetStyles(LineFromUPtr(wParam), ConstUCharPtrFromSPtr(lParam));return {0,0};}
case 815:{struct Local{std::optional<StyledText> styled{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{local.styled.emplace(pdoc->AnnotationStyledText(LineFromUPtr(wParam)));return {0,0};}
case 1:{return {static_cast<sptr_t>(BytesResult(lParam,local.styled->styles,local.styled->length)),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,45,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 816:{return {static_cast<sptr_t>(pdoc->AnnotationLines(LineFromUPtr(wParam))),0};}
case 817:{pdoc->AnnotationClearAll();return {0,0};}
case 818:{SetAnnotationVisible(static_cast<AnnotationVisible>(wParam));return {0,0};}
case 819:{return {static_cast<sptr_t>(static_cast<sptr_t>(vs.annotationVisible)),0};}
case 820:{vs.annotationStyleOffset = static_cast<int>(wParam);return {0,0};}
case 821:{InvalidateStyleRedraw();return {0,0};}
case 822:{return {static_cast<sptr_t>(vs.annotationStyleOffset),0};}
case 823:{pdoc->EOLAnnotationSetText(LineFromUPtr(wParam), ConstCharPtrFromSPtr(lParam));return {0,0};}
case 824:{struct Local{std::optional<StyledText> styled{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{local.styled.emplace(pdoc->EOLAnnotationStyledText(LineFromUPtr(wParam)));return {0,0};}
case 1:{return {static_cast<sptr_t>(BytesResult(lParam,local.styled->AsView())),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,46,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 825:{struct Local{std::optional<StyledText> styled{};}local;
  auto nested=[&](unsigned int operation,ptrdiff_t argument)->NotexEditorDispatchResponse{switch(operation){case 0:{local.styled.emplace(pdoc->EOLAnnotationStyledText(LineFromUPtr(wParam)));return {0,0};}
case 1:{return {static_cast<sptr_t>(local.styled->style),0};}}return {0,0};};
  std::exception_ptr failure;struct NestedContext{decltype(nested)&callback;std::exception_ptr&error;}nestedContext{nested,failure};
  const auto invoke=+[](void*opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse*response)noexcept{auto&context=*static_cast<NestedContext*>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}};
  const auto response=notex_editor_dispatch_scoped(&nestedContext,invoke,47,wParam,lParam);
  if(failure)std::rethrow_exception(failure);return response;
  }
case 826:{pdoc->EOLAnnotationSetStyle(LineFromUPtr(wParam), static_cast<int>(lParam));return {0,0};}
case 827:{pdoc->EOLAnnotationClearAll();return {0,0};}
case 828:{SetEOLAnnotationVisible(static_cast<EOLAnnotationVisible>(wParam));return {0,0};}
case 829:{return {static_cast<sptr_t>(static_cast<sptr_t>(vs.eolAnnotationVisible)),0};}
case 830:{vs.eolAnnotationStyleOffset = static_cast<int>(wParam);return {0,0};}
case 831:{InvalidateStyleRedraw();return {0,0};}
case 832:{return {static_cast<sptr_t>(vs.eolAnnotationStyleOffset),0};}
case 833:{vs.ReleaseAllExtendedStyles();return {0,0};}
case 834:{return {static_cast<sptr_t>(vs.AllocateExtendedStyles(static_cast<int>(wParam))),0};}
case 835:{return {static_cast<sptr_t>(SupportsFeature(static_cast<Supports>(wParam))),0};}
case 836:{pdoc->AddUndoAction(PositionFromUPtr(wParam),
			FlagSet(static_cast<UndoFlags>(lParam), UndoFlags::MayCoalesce));return {0,0};}
case 837:{mouseSelectionRectangularSwitch = static_cast<bool>(argument);return {0,0};}
case 838:{return {static_cast<sptr_t>(mouseSelectionRectangularSwitch),0};}
case 839:{multipleSelection = static_cast<bool>(argument);return {0,0};}
case 840:{InvalidateCaret();return {0,0};}
case 841:{return {static_cast<sptr_t>(multipleSelection),0};}
case 842:{additionalSelectionTyping = static_cast<bool>(argument);return {0,0};}
case 843:{InvalidateCaret();return {0,0};}
case 844:{return {static_cast<sptr_t>(additionalSelectionTyping),0};}
case 845:{multiPasteMode = static_cast<MultiPaste>(wParam);return {0,0};}
case 846:{return {static_cast<sptr_t>(static_cast<sptr_t>(multiPasteMode)),0};}
case 847:{view.additionalCaretsBlink = static_cast<bool>(argument);return {0,0};}
case 848:{InvalidateCaret();return {0,0};}
case 849:{return {static_cast<sptr_t>(view.additionalCaretsBlink),0};}
case 850:{view.additionalCaretsVisible = static_cast<bool>(argument);return {0,0};}
case 851:{InvalidateCaret();return {0,0};}
case 852:{return {static_cast<sptr_t>(view.additionalCaretsVisible),0};}
case 853:{return {static_cast<sptr_t>(sel.Count()),0};}
case 854:{return {static_cast<sptr_t>(sel.Empty()),0};}
case 855:{sel.Clear();return {0,0};}
case 856:{ContainerNeedsUpdate(Update::Selection);return {0,0};}
case 857:{Redraw();return {0,0};}
case 858:{sel.SetSelection(SelectionRange(PositionFromUPtr(wParam), lParam));return {0,0};}
case 859:{Redraw();return {0,0};}
case 860:{sel.AddSelection(SelectionRange(PositionFromUPtr(wParam), lParam));return {0,0};}
case 861:{ContainerNeedsUpdate(Update::Selection);return {0,0};}
case 862:{Redraw();return {0,0};}
case 863:{return {static_cast<sptr_t>(SelectionFromPoint(PointFromParameters(wParam, lParam))),0};}
case 864:{DropSelection(wParam);return {0,0};}
case 865:{sel.SetMain(wParam);return {0,0};}
case 866:{ContainerNeedsUpdate(Update::Selection);return {0,0};}
case 867:{Redraw();return {0,0};}
case 868:{return {static_cast<sptr_t>(sel.Main()),0};}
case 869:{SetSelectionNMessage(iMessage, wParam, lParam);return {0,0};}
case 870:{return {static_cast<sptr_t>(sel.Range(wParam).caret.Position()),0};}
case 871:{return {static_cast<sptr_t>(sel.Range(wParam).anchor.Position()),0};}
case 872:{return {static_cast<sptr_t>(sel.Range(wParam).caret.VirtualSpace()),0};}
case 873:{return {static_cast<sptr_t>(sel.Range(wParam).anchor.VirtualSpace()),0};}
case 874:{return {static_cast<sptr_t>(sel.Range(wParam).Start().Position()),0};}
case 875:{return {static_cast<sptr_t>(sel.Range(wParam).Start().VirtualSpace()),0};}
case 876:{return {static_cast<sptr_t>(sel.Range(wParam).End().Position()),0};}
case 877:{return {static_cast<sptr_t>(sel.Range(wParam).End().VirtualSpace()),0};}
case 878:{return {static_cast<sptr_t>(sel.IsRectangular()),0};}
case 879:{sel.Clear();return {0,0};}
case 880:{sel.selType = Selection::SelTypes::rectangle;return {0,0};}
case 881:{sel.Rectangular().caret.SetPosition(PositionFromUPtr(wParam));return {0,0};}
case 882:{SetRectangularRange();return {0,0};}
case 883:{Redraw();return {0,0};}
case 884:{return {static_cast<sptr_t>(sel.Rectangular().caret.Position()),0};}
case 885:{return {static_cast<sptr_t>(sel.IsRectangular()),0};}
case 886:{sel.Clear();return {0,0};}
case 887:{sel.selType = Selection::SelTypes::rectangle;return {0,0};}
case 888:{sel.Rectangular().anchor.SetPosition(PositionFromUPtr(wParam));return {0,0};}
case 889:{SetRectangularRange();return {0,0};}
case 890:{Redraw();return {0,0};}
case 891:{return {static_cast<sptr_t>(sel.Rectangular().anchor.Position()),0};}
case 892:{return {static_cast<sptr_t>(sel.IsRectangular()),0};}
case 893:{sel.Clear();return {0,0};}
case 894:{sel.selType = Selection::SelTypes::rectangle;return {0,0};}
case 895:{sel.Rectangular().caret.SetVirtualSpace(PositionFromUPtr(wParam));return {0,0};}
case 896:{SetRectangularRange();return {0,0};}
case 897:{Redraw();return {0,0};}
case 898:{return {static_cast<sptr_t>(sel.Rectangular().caret.VirtualSpace()),0};}
case 899:{return {static_cast<sptr_t>(sel.IsRectangular()),0};}
case 900:{sel.Clear();return {0,0};}
case 901:{sel.selType = Selection::SelTypes::rectangle;return {0,0};}
case 902:{sel.Rectangular().anchor.SetVirtualSpace(PositionFromUPtr(wParam));return {0,0};}
case 903:{SetRectangularRange();return {0,0};}
case 904:{Redraw();return {0,0};}
case 905:{return {static_cast<sptr_t>(sel.Rectangular().anchor.VirtualSpace()),0};}
case 906:{virtualSpaceOptions = static_cast<VirtualSpace>(wParam);return {0,0};}
case 907:{return {static_cast<sptr_t>(static_cast<sptr_t>(virtualSpaceOptions)),0};}
case 908:{vs.elementColours[Element::SelectionAdditionalText] = ColourRGBA::FromIpRGB(SPtrFromUPtr(wParam));return {0,0};}
case 909:{InvalidateStyleRedraw();return {0,0};}
case 910:{vs.SetElementRGB(Element::SelectionAdditionalBack, static_cast<int>(wParam));return {0,0};}
case 911:{InvalidateStyleRedraw();return {0,0};}
case 912:{vs.SetElementAlpha(Element::SelectionAdditionalBack, static_cast<int>(wParam));return {0,0};}
case 913:{InvalidateStyleRedraw();return {0,0};}
case 914:{return {static_cast<sptr_t>(vs.selection.layer),0};}
case 915:{return {static_cast<sptr_t>(Layer::Base),0};}
case 916:{return {static_cast<sptr_t>(static_cast<sptr_t>(Alpha::NoAlpha)),0};}
case 917:{return {static_cast<sptr_t>(vs.ElementColourForced(Element::SelectionAdditionalBack).GetAlpha()),0};}
case 918:{vs.elementColours[Element::CaretAdditional] = ColourRGBA::FromIpRGB(SPtrFromUPtr(wParam));return {0,0};}
case 919:{InvalidateStyleRedraw();return {0,0};}
case 920:{return {static_cast<sptr_t>(vs.ElementColourForced(Element::CaretAdditional).OpaqueRGB()),0};}
case 921:{sel.RotateMain();return {0,0};}
case 922:{InvalidateWholeSelection();return {0,0};}
case 923:{InvalidateSelection(sel.RangeMain());return {0,0};}
case 924:{sel.RangeMain().Swap();return {0,0};}
case 925:{MultipleSelectAdd(AddNumber::one);return {0,0};}
case 926:{MultipleSelectAdd(AddNumber::each);return {0,0};}
case 927:{pdoc->ChangeLexerState(PositionFromUPtr(wParam), lParam);return {0,0};}
case 928:{SetCtrlID(static_cast<int>(wParam));return {0,0};}
case 929:{return {static_cast<sptr_t>(GetCtrlID()),0};}
case 930:{return {static_cast<sptr_t>(static_cast<sptr_t>(technology)),0};}
case 931:{return {static_cast<sptr_t>(pdoc->CountCharacters(PositionFromUPtr(wParam), lParam)),0};}
case 932:{return {static_cast<sptr_t>(pdoc->CountUTF16(PositionFromUPtr(wParam), lParam)),0};}
  }return {0,0};
 };
 struct Context{decltype(native) &callback;std::exception_ptr &error;}context{native,error};
 const auto callback=+[](void *opaque,unsigned int operation,ptrdiff_t argument,NotexEditorDispatchResponse *response) noexcept {
  auto &context=*static_cast<Context *>(opaque);try{*response=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}
 };
 const auto result=notex_editor_dispatch(&context,callback,static_cast<int>(iMessage),wParam,lParam);
 if(error)std::rethrow_exception(error);return result;
}
