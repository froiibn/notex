 struct Context{Editor&editor;const SelectionPosition*start;const SelectionPosition*previous;const CaretPolicies*policies;const SelectionRange*range;std::exception_ptr failure;SelectionPosition position;}context{*this,notexStart,notexPrevious,notexPolicies,notexRange,{},{}};
 const auto callback=+[](void*opaque,unsigned operation,NotexCaretViewValue*value)noexcept{
  auto&state=*static_cast<Context*>(opaque);auto&editor=state.editor;auto&v=*value;
  try{switch(operation){
   case 0:v.rect=editor.GetTextRectangle();break;case 1:{const auto point=editor.PointMainCaret();v.x=point.x;v.y=point.y;break;}
   case 2:v.a=editor.vs.lineHeight;break;case 3:v.a=editor.LinesOnScreen();break;case 4:v.a=editor.UserVirtualSpace();break;case 5:v.a=editor.lastXChosen;break;case 6:v.a=editor.xOffset;break;
   case 7:{const auto position=editor.SPositionFromLocation(Point::FromInts(static_cast<int>(v.x),static_cast<int>(v.y)),false,false,v.a!=0);v.a=position.Position();v.b=position.VirtualSpace();break;}
   case 8:editor.MovePositionTo(SelectionPosition(v.a,v.b),Selection::SelTypes::none,v.c!=0);break;
   case 9:v.a=editor.topLine;break;case 10:editor.SetTopLine(v.a);break;case 11:editor.SetVerticalScrollPos();break;case 12:editor.xOffset=static_cast<int>(v.a);break;case 13:editor.ContainerNeedsUpdate(Update::HScroll);break;
   case 14:v.a=editor.horizontalScrollBarVisible;break;case 15:v.a=editor.scrollWidth;break;case 16:editor.scrollWidth=static_cast<int>(v.a);break;case 17:editor.SetScrollBars();break;case 18:editor.SetHorizontalScrollPos();break;case 19:editor.Redraw();break;case 20:editor.UpdateSystemCaret();break;
   case 21:v.a=editor.hasFocus;break;case 22:editor.caret.active=v.a!=0;break;case 23:editor.caret.on=v.a!=0;break;case 24:editor.FineTickerCancel(TickReason::caret);break;case 25:v.a=editor.caret.period;break;case 26:editor.FineTickerStart(TickReason::caret,static_cast<int>(v.a),static_cast<int>(v.b));break;
   case 27:editor.InvalidateCaret();break;case 28:editor.caret.period=static_cast<int>(v.a);break;case 29:v.a=editor.caret.active;break;case 30:v.a=editor.posDrag.Position();break;case 31:editor.InvalidateRange(v.a,v.b);break;case 32:v.a=editor.sel.Count();break;case 33:v.a=editor.sel.Range(v.a).caret.Position();break;
   case 42:editor.ShowCaretAtCurrentPosition();break;case 43:{const auto point=editor.LocationFromPosition(*state.start);v.x=point.x;v.y=point.y;break;}
   case 44:v.a=static_cast<int>(editor.vs.annotationVisible);break;case 45:v.a=editor.pdoc->SciLineFromPosition(v.a);break;case 46:v.a=editor.pdoc->LineStart(v.a);break;
   case 47:{const auto point=editor.LocationFromPosition(v.a);v.x=point.x;v.y=point.y;break;}
   case 48:v.a=editor.pcs->DisplayFromDoc(v.a);break;case 49:v.a=editor.pcs->DocFromDisplay(v.a);break;case 50:v.a=editor.pdoc->AnnotationLines(v.a);break;
   case 51:{const auto line=v.a;v.a=editor.pcs->GetHeight(line);v.b=editor.pdoc->AnnotationLines(line);break;}
   case 52:v.a=editor.pdoc->Length();break;case 53:v.a=editor.pdoc->SciLineFromPosition(state.start->Position());break;case 54:v.a=editor.wrapPending.start;break;case 55:v.a=editor.WrapLines(WrapScope::wsAll);break;
   case 56:v.a=editor.posDrag.IsValid();break;case 57:state.position=editor.posDrag;break;case 58:state.position=*state.start;break;
   case 59:{const auto xy=editor.XYScrollToMakeVisible(SelectionRange(state.position),XYScrollOptions::all,*state.policies);v.a=xy.xOffset;v.b=xy.topLine;break;}
   case 60:v.a=state.previous->IsValid();break;case 61:editor.ScrollTo(v.a);break;case 62:editor.InvalidateSelection(SelectionRange(*state.previous),true);break;case 63:editor.SetXYScroll(XYScrollPosition(static_cast<int>(v.a),v.b));break;
   case 64:editor.NotifyCaretMove();break;case 65:editor.ClaimSelection();break;case 66:v.a=editor.sel.MainCaret();break;case 67:editor.SetHoverIndicatorPosition(v.a);break;case 68:editor.QueueIdleWork(WorkItems::updateUI);break;case 69:v.a=editor.marginView.highlightDelimiter.NeedsDrawing(v.a);break;case 70:editor.RedrawSelMargin();break;
   case 71:{const auto xy=editor.XYScrollToMakeVisible(*state.range,XYScrollOptions::all,editor.caretPolicies);v.a=xy.xOffset;v.b=xy.topLine;break;}
   case 72:state.position=editor.sel.RangeMain().caret;break;case 73:{const auto xy=editor.XYScrollToMakeVisible(SelectionRange(state.position),static_cast<XYScrollOptions>(v.a),editor.caretPolicies);v.a=xy.xOffset;v.b=xy.topLine;break;}
  }return true;}catch(...){state.failure=std::current_exception();return false;}
 };
