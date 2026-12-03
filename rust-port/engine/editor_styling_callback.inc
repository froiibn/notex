 struct Context{Editor&editor;std::exception_ptr failure;std::optional<AutoSurface>surface;std::shared_ptr<LineLayout>line;}context{*const_cast<Editor*>(this),{},{},{}};
 const auto callback=+[](void*opaque,unsigned operation,NotexStylingValue*value)noexcept{
  auto&state=*static_cast<Context*>(opaque);auto&editor=state.editor;auto&v=*value;
  try{switch(operation){
   case 0:v.a=editor.NotifyUpdateUI();break;case 1:v.a=editor.Wrapping();break;case 2:v.a=editor.wrapPending.NeedsWrap();break;case 3:v.a=editor.WrapLines(WrapScope::wsIdle);break;
   case 4:v.a=editor.needIdleStyling;break;case 5:editor.IdleStyle();break;case 6:v.a=editor.caret.on;break;case 7:editor.caret.on=v.a!=0;break;case 8:v.a=editor.caret.active;break;case 9:editor.InvalidateCaret();break;
   case 10:v.a=editor.HaveMouseCapture();break;case 11:editor.ButtonMoveWithModifiers(editor.ptMouseLast,0,KeyMod::Norm);break;case 12:editor.FineTickerCancel(static_cast<TickReason>(v.a));break;case 13:editor.SetScrollBars();break;
   case 14:v.y=editor.ptMouseLast.y;break;case 15:editor.dwelling=true;break;case 16:editor.NotifyDwelling(editor.ptMouseLast,editor.dwelling);break;
   case 17:v.a=editor.hasFocus;break;case 18:editor.hasFocus=v.a!=0;break;case 19:editor.Redraw();break;case 20:editor.NotifyFocus(editor.hasFocus);break;case 21:editor.CancelModes();break;case 22:editor.ShowCaretAtCurrentPosition();break;
   case 23:v.a=editor.TopLineOfMain();break;case 24:v.a=editor.vs.lineHeight;break;case 25:v.a=editor.pcs->LinesDisplayed();break;case 26:v.a=editor.pcs->DocFromDisplay(v.a);break;case 27:v.a=editor.pdoc->LineStart(v.a);break;case 28:v.a=editor.pdoc->Length();break;
   case 29:v.rect=editor.GetClientDrawingRectangle();break;case 30:v.a=editor.PositionAfterArea(v.rect);break;case 31:v.a=editor.pdoc->StyleIndexAt(v.a);break;case 32:editor.pdoc->EnsureStyledTo(v.a);break;case 33:editor.DiscardOverdraw();break;
   case 34:v.a=editor.SynchronousStylingToVisible();break;case 35:v.a=editor.pdoc->durationStyleOneByte.ActionsInAllowedTime(v.x);break;case 36:v.a=editor.pdoc->GetEndStyled();break;case 37:v.a=editor.pdoc->SciLineFromPosition(v.a);break;
   case 38:v.a=editor.pdoc->LineFromPositionAfter(v.a,static_cast<size_t>(v.b));break;case 39:v.a=editor.pdoc->LinesTotal();break;case 40:v.a=static_cast<int>(editor.idleStyling);break;case 41:editor.needIdleStyling=v.a!=0;break;case 42:v.a=editor.SetIdle(true);break;
   case 43:v.a=editor.PositionAfterMaxStyling(v.a,v.b!=0);break;case 44:editor.pdoc->StyleToAdjustingLineDuration(v.a);break;case 45:editor.StyleToPositionInView(v.a);break;case 46:editor.StartIdleStyling(v.a!=0);break;case 47:v.rect=editor.GetClientRectangle();break;
   case 48:v.a=static_cast<int>(editor.workNeeded.items);break;case 49:v.a=editor.workNeeded.upTo;break;case 50:v.a=editor.pdoc->LineFromPosition(v.a);break;case 51:editor.workNeeded.Reset();break;
   case 52:v.rect=editor.rcPaint;break;case 53:v.a=editor.HasMarginWindow();break;case 54:v.a=editor.vs.textStart;break;case 55:v.a=editor.PaintContains(v.rect);break;
   case 56:v.a=static_cast<int>(editor.paintState);break;case 57:v.a=editor.paintingAllText;break;case 58:v.rect=editor.RectangleFromRange(Range(v.a,v.b),0);break;case 59:v.rect=editor.GetTextRectangle();break;case 60:v.a=editor.AbandonPaint();break;case 61:editor.paintAbandonedByStyling=true;break;
   case 62:v.a=editor.braces[v.a];break;case 63:editor.braces[v.a]=v.b;break;case 64:v.a=editor.bracesMatchStyle;break;case 65:editor.bracesMatchStyle=static_cast<int>(v.a);break;
   case 66:v.a=static_cast<int>(editor.vs.annotationVisible);break;case 67:editor.RefreshStyleData();break;case 68:state.surface.emplace(&editor);break;case 69:state.line=editor.view.RetrieveLineLayout(v.a,editor);v.a=static_cast<bool>(state.line);break;
   case 70:v.a=static_cast<Surface*>(*state.surface)!=nullptr;break;case 71:editor.view.LayoutLine(editor,*state.surface,editor.vs,state.line.get(),editor.wrapWidth);break;case 72:v.a=state.line->lines;break;case 73:state.line.reset();break;case 74:state.surface.reset();break;
   case 75:v.a=editor.pdoc->AnnotationLines(v.a);break;case 76:v.a=editor.pcs->SetHeight(v.a,static_cast<int>(v.b));break;case 77:editor.SetVerticalScrollPos();break;case 78:v.a=editor.pcs->GetHeight(v.a);break;
   case 79:editor.vs.annotationVisible=static_cast<AnnotationVisible>(v.a);break;case 80:v.a=static_cast<int>(editor.vs.eolAnnotationVisible);break;case 81:editor.vs.eolAnnotationVisible=static_cast<EOLAnnotationVisible>(v.a);break;
   case 82:editor.CheckForChangeOutsidePaint(Range(v.a,v.b));break;case 83:v.a=static_cast<bool>(state.line);break;
  }return true;}catch(...){state.failure=std::current_exception();return false;}
 };
