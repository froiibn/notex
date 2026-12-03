void EditView::PaintText(Surface *surfaceWindow,const EditModel &model,const ViewStyle &view,PRectangle area,PRectangle client){
 struct Context{EditView *self;Surface *window;const EditModel *model;const ViewStyle *view;Surface *surface=nullptr;std::shared_ptr<LineLayout>line;std::exception_ptr error;
#if defined(TIME_PAINTING)
 std::optional<ElapsedPeriod>whole,segment;double layoutTime=0,paintTime=0,copyTime=0;
#endif
 };Context context{this,surfaceWindow,&model,&view};NotexPaintRequest request;request.area=area;request.client=client;
 const auto call=[](void *opaque,unsigned int operation,size_t index,NotexPaintValue *value)noexcept->bool{auto &c=*static_cast<Context *>(opaque);try{switch(operation){
 case 0:switch(index){
 case 0:value->integer=c.model->xOffset;break;case 1:value->integer=c.view->leftMarginWidth;break;case 2:value->integer=c.view->textStart;break;case 3:value->integer=c.self->bufferedDraw;break;case 4:value->integer=c.view->lineHeight;break;case 5:value->integer=c.view->marginInside;break;case 6:value->integer=c.view->rightMarginWidth;break;case 7:value->integer=static_cast<int>(c.self->phasesDraw);break;case 8:value->integer=c.view->braceHighlightIndicatorSet;break;case 9:value->integer=c.model->bracesMatchStyle;break;case 10:value->integer=c.view->braceBadLightIndicatorSet;break;case 11:value->integer=static_cast<bool>(c.line);break;case 12:value->integer=c.view->selection.visible;break;case 13:value->integer=c.line->lines;break;case 14:value->integer=c.view->caretLine.subLine;break;case 15:value->integer=c.line->numCharsInLine;break;case 16:value->integer=c.model->highlightGuideColumn;break;case 17:value->real=c.view->spaceWidth;break;case 18:value->integer=c.view->styles[StyleDefault].back.AsInteger();break;case 19:value->integer=static_cast<int>(c.view->edgeState);break;case 20:value->integer=c.view->theEdge.column;break;case 21:value->length=c.view->theMultiEdge.size();break;case 22:value->integer=c.view->theEdge.colour.AsInteger();break;}break;
 case 1:{Surface *surfaces[]={c.window,c.self->pixmapLine.get()};c.surface=surfaces[index];if(index)PLATFORM_ASSERT(c.self->pixmapLine->Initialised());break;}
 case 2:c.surface->SetMode(c.model->CurrentSurfaceMode());break;
 case 3:value->real=c.model->GetVisibleOriginInMain().x;break;
 case 4:value->integer=c.model->posDrag.IsValid();break;
 case 5:value->integer=(index?c.model->posDrag:c.model->sel.RangeMain().caret).Position();break;
 case 6:value->integer=c.model->pdoc->SciLineFromPosition(value->integer);break;
 case 7:value->integer=c.model->pdoc->LineStart(value->integer);break;
 case 8:c.window->SetClip(value->rect);break;
 case 10:value->integer=c.model->TopLineOfMain();break;
 case 11:value->integer=c.model->pcs->LinesDisplayed();break;
 case 12:value->integer=c.model->pcs->DocFromDisplay(value->integer);break;
 case 13:PLATFORM_ASSERT(c.model->pcs->GetVisible(value->integer));break;
 case 14:value->integer=c.model->pcs->DisplayFromDoc(value->integer);break;
 case 15:c.line=c.self->RetrieveLineLayout(value->integer,*c.model);break;
 case 16:c.self->LayoutLine(*c.model,c.surface,*c.view,c.line.get(),c.model->wrapWidth);break;
 case 17:value->integer=c.model->BidirectionalEnabled();break;
 case 18:c.self->UpdateBidiData(*c.model,*c.view,c.line.get());break;
 case 19:value->integer=c.line->InLine(static_cast<int>(value->integer),static_cast<int>(index));break;
 case 20:c.line->containsCaret=value->integer!=0;break;
 case 21:{const auto&r=*static_cast<const NotexPaintBraces*>(value->data);c.line->SetBracesHighlight(ForwardRange(r.start,r.end),c.model->braces,static_cast<char>(c.model->bracesMatchStyle),r.highlight,r.ignore!=0);break;}
 case 22:c.surface->FillRectangleAligned(value->rect,Fill(ColourRGBA(static_cast<int>(value->integer))));break;
 case 23:{const auto&r=*static_cast<const NotexPaintLine*>(value->data);c.self->DrawLine(c.surface,*c.model,*c.view,c.line.get(),r.document,r.visible,r.x,r.rect,r.subline,static_cast<DrawPhase>(r.phase));break;}
 case 24:{const auto&r=*static_cast<const NotexPaintBraces*>(value->data);c.line->RestoreBracesHighlight(ForwardRange(r.start,r.end),c.model->braces,r.ignore!=0);break;}
 case 25:{const auto&r=*static_cast<const NotexPaintLine*>(value->data);DrawFoldLines(c.surface,*c.model,*c.view,c.line.get(),r.document,r.rect,r.subline);break;}
 case 26:{const auto&r=*static_cast<const NotexPaintLine*>(value->data);c.self->DrawCarets(c.surface,*c.model,*c.view,c.line.get(),r.document,r.x,r.rect,r.subline);break;}
 case 27:c.self->pixmapLine->FlushDrawing();break;
 case 28:c.window->Copy(value->rect,Point(value->real,0),*c.self->pixmapLine);break;
 case 29:c.self->UpdateMaxWidth(c.line->GetPosition(c.line->numCharsInLine));break;
 case 30:c.line.reset();break;
 case 31:value->integer=c.view->theMultiEdge[index].column;value->length=static_cast<unsigned int>(c.view->theMultiEdge[index].colour.AsInteger());break;
 case 32:c.window->FillRectangleAligned(value->rect,Fill(ColourRGBA(static_cast<int>(value->integer))));break;
 case 33:c.window->PopClip();break;
#if defined(TIME_PAINTING)
 case 35:c.whole.emplace();break;case 36:c.segment.emplace();break;case 37:c.layoutTime+=c.segment->Duration(true);break;case 38:c.paintTime+=c.segment->Duration(true);break;case 39:c.copyTime+=c.segment->Duration(true);break;case 40:value->real=c.paintTime;break;case 42:c.paintTime=value->real;break;case 41:Platform::DebugPrintf("Layout:%9.6g    Paint:%9.6g    Ratio:%9.6g   Copy:%9.6g   Total:%9.6g\n",c.layoutTime,c.paintTime,c.layoutTime/c.paintTime,c.copyTime,c.whole->Duration());break;
#else
 case 35:case 36:case 37:case 38:case 39:case 40:case 41:case 42:break;
#endif
 default:return false;}return true;}catch(...){c.error=std::current_exception();return false;}};
 if(!notex_edit_view_paint(&context,call,&request)&&context.error)std::rethrow_exception(context.error);
}
