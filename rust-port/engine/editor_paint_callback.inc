 struct Context{
  Editor&editor;Surface*window;const PRectangle*area;void*format;uptr_t style;const char*text;
  std::exception_ptr failure;Surface*target=nullptr;CharacterRangeFull legacy{};
  std::optional<AutoSurface>drawing,measure;
 }context{*this,notexSurface,notexArea,notexFormat,notexStyle,notexText,{}};
 const auto callback=+[](void*opaque,unsigned operation,NotexPaintValue*value)noexcept{
  auto&state=*static_cast<Context*>(opaque);auto&editor=state.editor;auto&v=*value;
  try{switch(operation){
   case 0:v.a=editor.vs.fixedColumnWidth;break;case 1:editor.RefreshStyleData();break;case 2:editor.RefreshPixMaps(state.window);break;
   case 3:v.a=state.window->Initialised();break;case 4:v.rect=editor.GetClientRectangle();break;case 5:{const auto point=editor.GetVisibleOriginInMain();v.x=point.x;v.y=point.y;break;}
   case 6:v.a=editor.view.bufferedDraw;break;case 7:state.target=editor.marginView.pixmapSelMargin.get();break;case 8:state.target=state.window;break;
   case 9:state.target->SetMode(editor.CurrentSurfaceMode());break;
   case 11:v.rect=*state.area;break;case 12:editor.marginView.PaintMargin(state.target,editor.topLine,*state.area,v.rect,editor,editor.vs);break;
   case 13:editor.marginView.pixmapSelMargin->FlushDrawing();break;case 14:state.window->Copy(v.rect,Point(v.rect.left,v.rect.top),*editor.marginView.pixmapSelMargin);break;
   case 15:editor.view.RefreshPixMaps(state.window,editor.vs);break;case 16:editor.marginView.RefreshPixMaps(state.window,editor.vs);break;
   case 17:v.a=static_cast<bool>(editor.view.pixmapLine);break;case 18:v.a=static_cast<bool>(editor.marginView.pixmapSelMargin);break;case 19:v.a=editor.vs.lineHeight;break;
   case 20:editor.view.pixmapLine=state.window->AllocatePixMap(static_cast<int>(v.a),static_cast<int>(v.b));break;
   case 21:editor.marginView.pixmapSelMargin=state.window->AllocatePixMap(static_cast<int>(v.a),static_cast<int>(v.b));break;
   case 23:editor.redrawPendingText=false;editor.redrawPendingMargin=false;break;case 24:v.a=static_cast<int>(editor.paintState);break;case 25:editor.paintAbandonedByStyling=false;break;
   case 26:editor.StyleAreaBounded(*state.area,false);break;case 27:v.a=editor.NotifyUpdateUI();break;case 28:v.a=editor.WrapLines(WrapScope::wsVisible);break;
   case 29:v.a=editor.AbandonPaint();break;case 30:v.a=editor.marginView.pixmapSelPattern->Initialised();break;case 31:state.window->SetClip(*state.area);break;
   case 32:v.a=editor.vs.marginInside;break;case 33:v.a=editor.vs.rightMarginWidth;break;case 34:state.window->FillRectangle(v.rect,editor.vs.styles[StyleDefault].back);break;case 35:v.a=editor.vs.leftMarginWidth;break;
   case 36:v.a=editor.Wrapping();break;case 37:v.a=editor.paintAbandonedByStyling;break;case 38:v.a=editor.pcs->DocFromDisplay(editor.topLine);break;
   case 39:editor.NeedWrapping(v.a);break;case 40:state.window->PopClip();break;case 41:editor.view.PaintText(state.window,editor,editor.vs,*state.area,v.rect);break;
   case 42:v.a=editor.horizontalScrollBarVisible;break;case 43:v.a=editor.trackLineWidth;break;case 44:v.a=editor.view.lineWidthMaxSeen;break;
   case 45:v.a=editor.scrollWidth;break;case 46:editor.scrollWidth=static_cast<int>(v.a);break;case 47:v.a=editor.FineTickerRunning(TickReason::widen);break;
   case 48:editor.FineTickerStart(TickReason::widen,static_cast<int>(v.a),static_cast<int>(v.b));break;case 49:editor.NotifyPainted();break;
   case 50:{auto*format=static_cast<RangeToFormat*>(state.format);state.legacy={format->chrg.cpMin,format->chrg.cpMax};break;}
   case 51:state.drawing.emplace(static_cast<RangeToFormat*>(state.format)->hdc,&editor,Technology::Default);break;
   case 52:state.measure.emplace(static_cast<RangeToFormat*>(state.format)->hdcTarget,&editor,Technology::Default);break;
   case 53:state.drawing.emplace(static_cast<RangeToFormatFull*>(state.format)->hdc,&editor,Technology::Default);break;
   case 54:state.measure.emplace(static_cast<RangeToFormatFull*>(state.format)->hdcTarget,&editor,Technology::Default);break;
   case 55:v.a=static_cast<Surface*>(*state.drawing)!=nullptr;break;case 56:v.a=static_cast<Surface*>(*state.measure)!=nullptr;break;
   case 57:v.a=editor.view.FormatRange(v.a!=0,state.legacy,static_cast<RangeToFormat*>(state.format)->rc,*state.drawing,*state.measure,editor,editor.vs);break;
   case 58:{auto*format=static_cast<RangeToFormatFull*>(state.format);v.a=editor.view.FormatRange(v.a!=0,format->chrg,format->rc,*state.drawing,*state.measure,editor,editor.vs);break;}
   case 59:state.drawing.emplace(&editor);break;
   // Windows CRT lround owns overflow/domain, errno and floating exception ABI.
   case 60:v.a=std::lround((*state.drawing)->WidthText(editor.vs.styles[state.style].font.get(),state.text));break;
   case 61:v.a=editor.insideWrapScroll;break;case 62:editor.scrollToAfterWrap.reset();break;case 63:v.a=editor.MaxScrollPos();break;case 64:v.a=editor.LinesOnScreen();break;
   case 65:v.a=editor.ModifyScrollBars(v.a,v.b);break;case 66:editor.DwellEnd(true);break;case 67:v.a=editor.topLine;break;case 68:editor.SetTopLine(v.a);break;
   case 69:editor.SetVerticalScrollPos();break;case 70:editor.Redraw();break;case 71:editor.DropGraphics();break;case 72:editor.SetScrollBars();break;
   case 73:v.a=editor.wrapWidth;break;case 74:editor.NeedWrapping();break;case 75:v.a=editor.vs.textStart;break;case 77:editor.PaintSelMargin(state.window,*state.area);break;
  }return true;}catch(...){state.failure=std::current_exception();return false;}
 };
