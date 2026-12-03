struct NotexAnnotationValue{ptrdiff_t integer=0;double real=0;PRectangle rect{};void *data=nullptr;size_t length=0;};
struct NotexAnnotationRequest{ptrdiff_t line=0;int x=0,subline=0;double subStart=0;unsigned int phase=0,pad=0;PRectangle rect{};};
static_assert(sizeof(NotexAnnotationValue)==64&&sizeof(NotexAnnotationRequest)==64);
extern "C"{using NotexAnnotationCall=bool(*)(void *,unsigned int,size_t,NotexAnnotationValue *)noexcept;bool notex_edit_view_annotation(void *,NotexAnnotationCall,unsigned int,const NotexAnnotationRequest *)noexcept;}
namespace{
ColourRGBA SelectionBackground(const EditModel &,const ViewStyle &,InSelection);ColourOptional SelectionForeground(const EditModel &,const ViewStyle &,InSelection);ColourRGBA TextBackground(const EditModel &,const ViewStyle &,const LineLayout *,ColourOptional,InSelection,bool,int,Sci::Position);void FillLineRemainder(Surface *,const EditModel &,const ViewStyle &,const LineLayout *,Sci::Line,PRectangle,XYPOSITION,int);
struct AnnotationContext{EditView *self;Surface *surface;const EditModel *model;const ViewStyle *view;const LineLayout *line;const NotexAnnotationRequest *request;void(*update)(void *,double)noexcept;std::string_view text;const Font *font=nullptr;ColourOptional background;std::optional<StyledText>styled;std::exception_ptr error;};
bool AnnotationCall(void *opaque,unsigned int operation,size_t index,NotexAnnotationValue *value)noexcept{auto &c=*static_cast<AnnotationContext *>(opaque);const auto&r=*c.request;try{switch(operation){
 case 0:value->integer=c.line->lines;break;
 case 1:{const char *text=c.model->GetFoldDisplayText(r.line);value->integer=text!=nullptr;if(text)c.text=text;break;}
 case 2:c.font=c.view->styles[StyleFoldDisplayText].font.get();value->real=c.surface->WidthText(c.font,c.text);break;
 case 3:value->integer=c.view->selection.visible;break;
 case 4:value->integer=c.model->LineEndInSelection(r.line);break;
 case 5:value->real=c.view->styles[c.line->EndLineStyle()].spaceWidth;break;
 case 6:value->integer=c.model->VirtualSpaceForLine(r.line);break;
 case 7:value->real=c.line->GetPosition(c.line->numCharsInLine);break;
 case 8:value->real=c.view->aveCharWidth;break;
 case 9:value->integer=c.model->GetMark(r.line);break;
 case 10:c.background=c.view->Background(static_cast<int>(value->integer),c.model->caret.active,c.line->containsCaret);break;
 case 11:{const ColourOptional colour=SelectionForeground(*c.model,*c.view,static_cast<InSelection>(value->integer));value->length=colour.has_value();value->integer=colour.value_or(ColourRGBA{}).AsInteger();break;}
 case 12:value->integer=c.view->styles[index].fore.AsInteger();break;
 case 13:value->integer=TextBackground(*c.model,*c.view,c.line,c.background,static_cast<InSelection>(value->integer),false,static_cast<int>(index),-1).AsInteger();break;
 case 14:value->integer=c.model->trackLineWidth;break;
 case 15:c.update(c.self,value->real);break;
 case 16:c.surface->FillRectangleAligned(value->rect,Fill(ColourRGBA(static_cast<int>(value->integer))));break;
 case 17:FillLineRemainder(c.surface,*c.model,*c.view,c.line,r.line,r.rect,value->real,r.subline);break;
 case 18:value->integer=static_cast<int>(c.self->phasesDraw);break;
 case 19:c.surface->DrawTextTransparent(value->rect,c.font,value->rect.top+c.view->maxAscent,c.text,ColourRGBA(static_cast<int>(value->length)));break;
 case 20:c.surface->DrawTextNoClip(value->rect,c.font,value->rect.top+c.view->maxAscent,c.text,ColourRGBA(static_cast<int>(value->length)),ColourRGBA(static_cast<int>(value->integer)));break;
 case 21:value->integer=static_cast<int>(c.model->foldDisplayTextStyle);break;
 case 22:c.surface->RectangleFrame(value->rect,Stroke(ColourRGBA(static_cast<int>(value->integer))));break;
 case 23:value->integer=c.model->pdoc->LinesTotal();break;
 case 24:value->integer=static_cast<int>(c.view->selection.layer);break;
 case 25:value->integer=SelectionBackground(*c.model,*c.view,static_cast<InSelection>(value->integer)).AsInteger();break;
 case 30:value->integer=c.model->pdoc->GetLineIndentation(r.line);break;
 case 31:value->real=c.view->spaceWidth;break;
 case 32:c.styled=c.model->pdoc->AnnotationStyledText(r.line);break;
 case 33:value->integer=c.styled->text!=nullptr;break;
 case 34:value->integer=ValidStyledText(*c.view,c.view->annotationStyleOffset,*c.styled);break;
 case 35:value->integer=c.view->styles[0].back.AsInteger();break;
 case 36:value->integer=static_cast<int>(c.view->annotationVisible);break;
 case 37:value->integer=WidestLineWidth(c.surface,*c.view,c.view->annotationStyleOffset,*c.styled);break;
 case 38:value->integer=c.model->pdoc->AnnotationLines(r.line);break;
 case 39:value->data=const_cast<char*>(c.styled->text);value->length=c.styled->length;break;
 case 40:value->integer=c.view->styles[c.styled->StyleAt(value->length)+c.view->annotationStyleOffset].back.AsInteger();break;
 case 41:DrawStyledText(c.surface,*c.view,c.view->annotationStyleOffset,value->rect,*c.styled,value->integer,value->length,static_cast<DrawPhase>(r.phase));break;
 case 42:value->integer=c.view->styles[c.view->annotationStyleOffset].fore.AsInteger();break;
 case 43:value->integer=c.surface->PixelDivisions();break;
 case 44:c.surface->FillRectangle(value->rect,ColourRGBA(static_cast<int>(value->integer)));break;
 default:return false;}return true;}catch(...){c.error=std::current_exception();return false;}}
}
