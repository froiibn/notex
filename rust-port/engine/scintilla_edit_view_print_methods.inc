Sci::Position EditView::FormatRange(bool draw,CharacterRangeFull range,Rectangle rectangle,Surface *surface,Surface *measure,const EditModel &model,const ViewStyle &view){
 struct Context{EditView *self;Surface *surface,*measure;const EditModel *model;const ViewStyle *original;std::optional<ViewStyle>print;std::optional<LineLayout>line;std::optional<std::string>number;std::exception_ptr error;};Context context{this,surface,measure,&model,&view};NotexPrintRequest request;request.first=range.cpMin;request.last=range.cpMax;request.left=rectangle.left;request.top=rectangle.top;request.right=rectangle.right;request.bottom=rectangle.bottom;request.draw=draw;
 const auto call=[](void *opaque,unsigned int operation,size_t index,NotexPrintValue *value)noexcept->bool{auto &c=*static_cast<Context *>(opaque);try{switch(operation){
 case 0:c.self->posCache->Clear();break;
 case 1:c.print.emplace(*c.original);break;
 case 2:switch(index){case 0:c.print->technology=static_cast<Technology>(value->integer);break;case 1:c.print->fixedColumnWidth=static_cast<int>(value->integer);break;case 2:c.print->zoomLevel=static_cast<int>(value->integer);break;case 3:c.print->viewIndentationGuides=static_cast<IndentView>(value->integer);break;case 4:c.print->selection.visible=value->integer!=0;break;case 5:c.print->caretLine.alwaysShow=value->integer!=0;break;case 6:c.print->braceHighlightIndicatorSet=value->integer!=0;break;case 7:c.print->braceBadLightIndicatorSet=value->integer!=0;break;case 8:c.print->leftMarginWidth=static_cast<int>(value->integer);break;case 9:c.print->rightMarginWidth=static_cast<int>(value->integer);break;case 10:c.print->maskInLine=static_cast<int>(value->integer);break;}break;
 case 3:value->length=c.original->ms.size();break;
 case 4:value->integer=static_cast<int>(c.print->ms[index].style);break;
 case 5:value->integer=c.print->ms[index].width;break;
 case 6:c.print->ms[index].width=static_cast<int>(value->integer);break;
 case 7:value->integer=c.self->printParameters.magnification;break;
 case 8:c.print->elementColours.clear();break;
 case 9:c.print->elementBaseColours.clear();break;
 case 10:value->integer=static_cast<int>(c.self->printParameters.colourMode);break;
 case 11:value->length=c.print->styles.size();break;
 case 12:value->integer=c.print->styles[index].fore.AsInteger();value->length=static_cast<unsigned int>(c.print->styles[index].back.AsInteger());break;
 case 13:c.print->styles[index].fore=ColourRGBA(static_cast<int>(value->integer));break;
 case 14:c.print->styles[index].back=ColourRGBA(static_cast<int>(value->integer));break;
 case 15:c.print->Refresh(*c.measure,c.model->pdoc->tabInChars);break;
 case 16:value->real=c.measure->WidthText(c.print->styles[StyleLineNumber].font.get(),"99999   ");break;
 case 17:switch(index){case 0:value->integer=c.print->lineHeight;break;case 1:value->integer=c.print->fixedColumnWidth;break;case 2:value->integer=c.print->maskInLine;break;}break;
 case 18:value->integer=c.model->pdoc->SciLineFromPosition(value->integer);break;
 case 19:value->integer=c.model->pdoc->Length();break;
 case 20:value->integer=c.model->pdoc->LinesTotal();break;
 case 21:value->integer=c.model->pdoc->LineStart(value->integer);break;
 case 22:c.model->pdoc->EnsureStyledTo(value->integer);break;
 case 23:value->integer=static_cast<int>(c.self->printParameters.wrapState);break;
 case 24:c.measure->FlushCachedState();break;
 case 25:c.line.emplace(value->integer,static_cast<int>(value->length));break;
 case 26:c.self->LayoutLine(*c.model,c.measure,*c.print,&*c.line,static_cast<int>(value->integer));break;
 case 27:c.line->containsCaret=value->integer!=0;break;
 case 28:value->integer=c.line->lines;break;
 case 29:value->integer=c.line->LineStart(static_cast<int>(value->integer));break;
 case 30:c.number.emplace(std::string(static_cast<const char *>(value->data),value->length)+"   ");break;
 case 31:value->real=c.measure->WidthText(c.print->styles[StyleLineNumber].font.get(),*c.number);break;
 case 32:c.surface->FlushCachedState();break;
 case 33:c.surface->DrawTextNoClip(value->rect,c.print->styles[StyleLineNumber].font.get(),value->real+c.print->maxAscent,*c.number,c.print->styles[StyleLineNumber].fore,c.print->styles[StyleLineNumber].back);break;
 case 34:c.number.reset();break;
 case 35:{const auto&r=*static_cast<const NotexPrintLine*>(value->data);c.self->DrawLine(c.surface,*c.model,*c.print,&*c.line,r.document,r.visible,r.x,r.rect,r.subline,DrawPhase::all);break;}
 case 36:c.line.reset();break;
 // Preserve the toolchain's original order for the two operands of subtraction.
 // The arithmetic itself is performed by the Rust controller.
 case 37:{const auto line=value->integer;
#if defined(_MSC_VER) && !defined(__clang__)
 const auto first=c.model->pdoc->LineStart(line);const auto next=c.model->pdoc->LineStart(line+1);
#else
 const auto next=c.model->pdoc->LineStart(line+1);const auto first=c.model->pdoc->LineStart(line);
#endif
 value->integer=next;value->length=first;break;}
 case 38:{const auto sub=static_cast<int>(value->integer);
#if defined(_MSC_VER) && !defined(__clang__)
 const auto first=c.line->LineStart(sub);const auto next=c.line->LineStart(sub+1);
#else
 const auto next=c.line->LineStart(sub+1);const auto first=c.line->LineStart(sub);
#endif
 value->integer=next;value->length=first;break;}
 default:return false;}return true;}catch(...){c.error=std::current_exception();return false;}};
 Sci::Position result=range.cpMin;if(!notex_edit_view_print(&context,call,&request,&result)&&context.error)std::rethrow_exception(context.error);return result;
}
