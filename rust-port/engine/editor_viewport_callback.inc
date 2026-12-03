 struct Context {Editor &editor;std::exception_ptr failure;std::optional<AutoSurface>surface;}context{*const_cast<Editor *>(this),{}, {}};
 const auto callback=+[](void *opaque,unsigned operation,NotexViewportValue *value)noexcept{
  auto &state=*static_cast<Context *>(opaque);auto &editor=state.editor;auto &v=*value;
  try{
   switch(operation){
   case 0:v.a=editor.stylesValid;break;case 1:editor.stylesValid=v.a!=0;break;
   case 2:editor.vs.technology=editor.technology;break;case 3:editor.DropGraphics();break;
   case 4:editor.view.llc.Invalidate(LineLayout::ValidLevel::invalid);break;case 5:editor.view.posCache->Clear();break;
   case 6:editor.NeedWrapping();break;case 7:editor.InvalidateStyleData();break;case 8:editor.Redraw();break;
   case 9:state.surface.emplace(&editor);v.a=static_cast<Surface *>(*state.surface)!=nullptr;break;
   case 10:editor.vs.Refresh(**state.surface,editor.pdoc->tabInChars);break;
   case 11:editor.SetScrollBars();break;case 12:editor.SetRectangularRange();break;case 13:state.surface.reset();break;
   case 14:v.a=editor.HasMarginWindow();break;case 15:{const Point point=editor.GetVisibleOriginInMain();v.x=point.x;v.y=point.y;break;}
   case 16:v.a=editor.xOffset;break;case 17:v.a=editor.topLine;break;case 18:v.a=editor.vs.lineHeight;break;
   case 19:v.rect=editor.GetClientRectangle();break;case 20:v.a=editor.vs.textStart;break;case 21:v.a=editor.vs.rightMarginWidth;break;
   case 22:{const Point point=editor.ClientSize();v.x=point.x;v.y=point.y;break;}
   case 23:v.a=editor.LinesOnScreen();break;case 24:v.a=editor.pcs->LinesDisplayed();break;case 25:v.a=editor.endAtLastLine;break;
   case 26:editor.topLine=v.a;break;case 27:editor.ContainerNeedsUpdate(Update::VScroll);break;
   case 28:v.a=editor.pcs->DocFromDisplay(v.a);break;case 29:v.a=editor.pdoc->LineStart(v.a);break;case 30:editor.posTopLine=v.a;break;
   case 31:v.a=static_cast<int>(editor.paintState);break;case 32:v.a=editor.paintingAllText;break;case 33:editor.paintState=static_cast<PaintState>(v.a);break;
   case 34:editor.wMain.InvalidateRectangle(v.rect);break;case 35:v.a=editor.redrawPendingText;break;case 36:editor.wMargin.InvalidateAll();break;case 37:editor.redrawPendingText=v.a!=0;break;
   case 38:v.a=editor.vs.maskInLine;break;case 39:v.a=editor.vs.maskDrawInText;break;case 40:v.a=editor.AbandonPaint();break;
   case 41:v.a=editor.redrawPendingMargin;break;case 42:v.a=editor.vs.fixedColumnWidth;break;
   case 43:v.rect=editor.RectangleFromRange(Range(v.a,v.b),0);break;case 44:v.a=editor.vs.largestMarkerHeight;break;
   case 45:editor.wMargin.InvalidateRectangle(v.rect);break;case 46:editor.redrawPendingMargin=v.a!=0;break;
   case 47:v.a=editor.pdoc->SciLineFromPosition(v.a);break;case 48:v.a=editor.pcs->DisplayFromDoc(v.a);break;case 49:v.a=editor.pcs->DisplayLastFromDoc(v.a);break;
   case 50:v.rect=editor.GetClientDrawingRectangle();break;case 51:v.a=editor.vs.leftMarginWidth;break;case 52:v.a=editor.TopLineOfMain();break;
   case 53:v.a=editor.view.LinesOverlap();break;case 54:v.a=editor.vs.lineOverlap;break;
   case 55:v.rect=editor.RectangleFromRange(Range(v.a,v.b),static_cast<int>(v.x));break;case 56:editor.RedrawRect(v.rect);break;
   }
   return true;
  }catch(...){state.failure=std::current_exception();return false;}
 };
