namespace{
ColourRGBA InvertedLight(ColourRGBA colour)noexcept{return ColourRGBA(static_cast<int>(notex_edit_view_inverted_light(static_cast<unsigned int>(colour.AsInteger()))));}
void DrawTabArrow(Surface *surface,PRectangle rectangle,int y,const ViewStyle &view,Stroke stroke){ArrowContext context{surface,&view,stroke};if(!notex_edit_view_tab_arrow(&context,ArrowCall,&rectangle,y,stroke.width)&&context.error)std::rethrow_exception(context.error);}
}
void EditView::DrawIndentGuide(Surface *surface,XYPOSITION start,PRectangle rectangle,bool highlight,bool offset)const{NotexGuideCopy copy;notex_edit_view_guide_copy(start,&rectangle,highlight,offset,&copy);Surface *sources[]={pixmapIndentGuide.get(),pixmapIndentGuideHighlight.get()};surface->Copy(copy.rect,copy.from,*sources[copy.index]);}
void EditView::DrawIndentGuidesOverEmpty(Surface *surface,const EditModel &model,const ViewStyle &view,const LineLayout *line,Sci::Line documentLine,int x,PRectangle rectangle,int subline,Sci::Line visible){
 struct Context{EditView *self;Surface *surface;const EditModel *model;const ViewStyle *view;const LineLayout *line;std::exception_ptr error;};Context context{this,surface,&model,&view,line};NotexGuideRequest request;request.line=documentLine;request.visible=visible;request.x=x;request.rect=rectangle;request.subline=subline;
 const auto call=[](void *opaque,unsigned int operation,size_t,NotexGuideValue *value)noexcept->bool{auto &c=*static_cast<Context *>(opaque);try{switch(operation){
 case 0:value->integer=static_cast<int>(c.view->viewIndentationGuides);break;
 case 1:value->integer=c.model->pdoc->LineStart(value->integer);break;
 case 2:value->integer=c.model->pdoc->GetLineIndentation(value->integer);break;
 case 3:value->integer=c.model->pdoc->GetLineIndentPosition(value->integer);break;
 case 4:value->real=c.line->GetPosition(value->integer);break;
 case 5:value->integer=c.model->pdoc->IsWhiteLine(value->integer);break;
 case 6:value->integer=static_cast<int>(c.model->pdoc->GetFoldLevel(value->integer));break;
 case 7:value->integer=c.model->pdoc->IndentSize();break;
 case 8:value->integer=c.model->pdoc->LinesTotal();break;
 case 9:value->integer=c.view->lineHeight;break;
 case 10:value->real=c.view->spaceWidth;break;
 case 11:value->integer=c.line->xHighlightGuide;break;
 case 12:c.self->DrawIndentGuide(c.surface,value->real,value->rect,value->integer!=0,value->length!=0);break;
 default:return false;}return true;}catch(...){c.error=std::current_exception();return false;}};
 if(!notex_edit_view_guides(&context,call,&request)&&context.error)std::rethrow_exception(context.error);
}
