struct NotexEolAnnotationValue{ptrdiff_t integer=0;double real=0;PRectangle rect{};void *data=nullptr;size_t length=0;};
struct NotexEolAnnotationRequest{ptrdiff_t line=0;int x=0,subline=0;double subStart=0;unsigned int phase=0,pad=0;PRectangle rect{};};
static_assert(sizeof(NotexEolAnnotationValue)==64&&sizeof(NotexEolAnnotationRequest)==64);
extern "C"{using NotexEolAnnotationCall=bool(*)(void *,unsigned int,size_t,NotexEolAnnotationValue *)noexcept;bool notex_edit_view_eol_annotation(void *,NotexEolAnnotationCall,const NotexEolAnnotationRequest *)noexcept;}
namespace{
ColourRGBA TextBackground(const EditModel &,const ViewStyle &,const LineLayout *,ColourOptional,InSelection,bool,int,Sci::Position);void FillLineRemainder(Surface *,const EditModel &,const ViewStyle &,const LineLayout *,Sci::Line,PRectangle,XYPOSITION,int);
struct EolAnnotationContext{EditView *self;Surface *surface;const EditModel *model;const ViewStyle *view;const LineLayout *line;const NotexEolAnnotationRequest *request;void(*update)(void *,double)noexcept;std::optional<StyledText>styled;size_t style=0;const Font *font=nullptr;std::string_view text,fold;ColourOptional background;std::exception_ptr error;};
bool EolAnnotationCall(void *opaque,unsigned int operation,size_t index,NotexEolAnnotationValue *value)noexcept{auto &c=*static_cast<EolAnnotationContext *>(opaque);const auto&r=*c.request;try{switch(operation){
 case 0:value->integer=c.line->lines;break;
 case 1:value->integer=static_cast<int>(c.view->eolAnnotationVisible);break;
 case 2:c.styled=c.model->pdoc->EOLAnnotationStyledText(r.line);break;
 case 3:value->integer=c.styled->text!=nullptr;break;
 case 4:value->integer=ValidStyledText(*c.view,c.view->eolAnnotationStyleOffset,*c.styled);break;
 case 5:c.text=std::string_view(c.styled->text,c.styled->length);c.style=c.styled->style+c.view->eolAnnotationStyleOffset;c.font=c.view->styles[c.style].font.get();break;
 case 6:value->real=c.surface->WidthTextUTF8(c.font,c.text);break;
 case 7:value->real=c.view->styles[c.line->EndLineStyle()].spaceWidth;break;
 case 8:value->integer=c.model->VirtualSpaceForLine(r.line);break;
 case 9:value->real=c.line->GetPosition(c.line->numCharsInLine);break;
 case 10:value->real=c.view->aveCharWidth;break;
 case 11:{const char *text=c.model->GetFoldDisplayText(r.line);value->integer=text!=nullptr;if(text)c.fold=text;break;}
 case 12:value->real=c.surface->WidthText(c.view->styles[StyleFoldDisplayText].font.get(),c.fold);break;
 case 13:value->integer=c.model->GetMark(r.line);break;
 case 14:c.background=c.view->Background(static_cast<int>(value->integer),c.model->caret.active,c.line->containsCaret);break;
 case 15:value->integer=c.view->styles[c.style].fore.AsInteger();break;
 case 16:value->integer=TextBackground(*c.model,*c.view,c.line,c.background,InSelection::inNone,false,static_cast<int>(c.style),-1).AsInteger();break;
 case 17:value->integer=c.model->trackLineWidth;break;
 case 18:c.update(c.self,value->real);break;
 case 19:c.surface->FillRectangleAligned(value->rect,Fill(ColourRGBA(static_cast<int>(value->integer))));break;
 case 20:FillLineRemainder(c.surface,*c.model,*c.view,c.line,r.line,r.rect,value->real,r.subline);break;
 case 21:value->integer=static_cast<int>(c.self->phasesDraw);break;
 case 22:c.surface->DrawTextNoClipUTF8(value->rect,c.font,value->rect.top+c.view->maxAscent,c.text,ColourRGBA(static_cast<int>(value->length)),ColourRGBA(static_cast<int>(value->integer)));break;
 case 23:c.surface->FillRectangle(value->rect,ColourRGBA(static_cast<int>(value->integer)));break;
 case 24:c.surface->RectangleFrame(value->rect,ColourRGBA(static_cast<int>(value->integer)));break;
 case 25:c.surface->RectangleDraw(value->rect,FillStroke(ColourRGBA(static_cast<int>(value->integer)),ColourRGBA(static_cast<int>(value->length))));break;
 case 26:c.surface->Stadium(value->rect,FillStroke(ColourRGBA(static_cast<int>(value->integer)),ColourRGBA(static_cast<int>(value->length))),static_cast<Surface::Ends>(index));break;
 case 27:c.surface->DrawTextTransparentUTF8(value->rect,c.font,value->rect.top+c.view->maxAscent,c.text,ColourRGBA(static_cast<int>(value->length)));break;
 default:return false;}return true;}catch(...){c.error=std::current_exception();return false;}}
}
