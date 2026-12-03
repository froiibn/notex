void EditView::DrawLine(Surface *surface,const EditModel &model,const ViewStyle &view,const LineLayout *line,Sci::Line documentLine,Sci::Line visible,int x,PRectangle rectangle,int subline,DrawPhase phase){
 struct Context{EditView *self;Surface *surface;const EditModel *model;const ViewStyle *view;const LineLayout *line;const NotexLineRequest *request;ColourOptional background;Sci::Position start=0;ForwardRange range{0,0},includingEnd{0,0};XYPOSITION sublineStart=0;std::exception_ptr error;};
 NotexLineRequest request;request.line=documentLine;request.visible=visible;request.x=x;request.rect=rectangle;request.subline=subline;request.phase=static_cast<unsigned int>(phase);Context context{this,surface,&model,&view,line,&request};
 const auto call=[](void *opaque,unsigned int operation,size_t index,NotexLineValue *value)noexcept->bool{auto &c=*static_cast<Context *>(opaque);const auto &r=*c.request;try{
  switch(operation){
  case 0:value->integer=c.line->lines;break;
  case 1:c.self->DrawAnnotation(c.surface,*c.model,*c.view,c.line,r.line,r.x,r.rect,r.subline,static_cast<DrawPhase>(index));break;
  case 2:value->integer=c.self->bufferedDraw;break;
  case 3:value->integer=c.self->LinesOverlap();break;
  case 4:c.surface->SetClip(r.rect);break;
  case 5:value->integer=c.model->GetMark(r.line);break;
  case 6:c.background=c.view->Background(static_cast<int>(value->integer),c.model->caret.active,c.line->containsCaret);break;
  case 7:c.start=c.model->pdoc->LineStart(r.line);break;
  case 8:{const ForwardRange range(c.line->SubLineRange(r.subline,static_cast<LineLayout::Scope>(index)));if(index==0)c.range=range;else c.includingEnd=range;break;}
  case 9:c.sublineStart=c.line->GetPosition(c.range.First());break;
  case 10:value->real=c.line->wrapIndent;break;
  case 11:DrawWrapIndentAndMarker(c.surface,*c.view,c.line,r.x,r.rect,c.background,c.self->customDrawWrapMarker,c.model->caret.active);break;
  case 12:value->integer=static_cast<int>(c.self->phasesDraw);break;
  case 13:DrawBackground(c.surface,*c.model,*c.view,c.line,static_cast<int>(value->integer),r.rect,r.subline,c.range,c.start,c.background);break;
  case 14:c.self->DrawFoldDisplayText(c.surface,*c.model,*c.view,c.line,r.line,static_cast<int>(value->integer),r.rect,r.subline,c.sublineStart,static_cast<DrawPhase>(index));break;
  case 15:c.self->DrawEOLAnnotationText(c.surface,*c.model,*c.view,c.line,r.line,static_cast<int>(value->integer),r.rect,r.subline,c.sublineStart,static_cast<DrawPhase>(index));break;
  case 16:c.self->DrawEOL(c.surface,*c.model,*c.view,c.line,r.line,static_cast<int>(value->integer),r.rect,r.subline,c.range.Last(),c.sublineStart,c.background);break;
  case 17:value->integer=c.view->IsLineFrameOpaque(c.model->caret.active,c.line->containsCaret);break;
  case 18:DrawCaretLineFramed(c.surface,*c.view,c.line,r.rect,r.subline);break;
  case 19:DrawIndicators(c.surface,*c.model,*c.view,c.line,r.line,static_cast<int>(value->integer),r.rect,r.subline,c.includingEnd.Last(),index!=0,c.self->tabWidthMinimumPixels);break;
  case 20:DrawEdgeLine(c.surface,*c.view,c.line,static_cast<int>(value->integer),r.rect,c.range);break;
  case 21:DrawMarkUnderline(c.surface,*c.model,*c.view,r.line,r.rect);break;
  case 22:value->integer=c.view->selection.visible;break;
  case 23:DrawTranslucentSelection(c.surface,*c.model,*c.view,c.line,r.line,static_cast<int>(value->integer),r.rect,r.subline,c.range,c.self->tabWidthMinimumPixels,static_cast<Layer>(index));break;
  case 24:DrawTranslucentLineState(c.surface,*c.model,*c.view,c.line,r.line,r.rect,r.subline,static_cast<Layer>(index));break;
  case 25:c.self->DrawForeground(c.surface,*c.model,*c.view,c.line,static_cast<int>(value->integer),r.rect,r.subline,r.visible,c.range,c.start,c.background);break;
  case 26:c.self->DrawIndentGuidesOverEmpty(c.surface,*c.model,*c.view,c.line,r.line,static_cast<int>(value->integer),r.rect,r.subline,r.visible);break;
  case 27:c.surface->PopClip();break;
  default:return false;
  }return true;
 }catch(...){c.error=std::current_exception();return false;}};
 if(!notex_edit_view_line(&context,call,&request)&&context.error)std::rethrow_exception(context.error);
}
