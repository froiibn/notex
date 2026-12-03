struct NotexEolValue{ptrdiff_t integer=0;double real=0;PRectangle rect{};void *data=nullptr;size_t length=0;};
struct NotexEolRequest{ptrdiff_t line=0,end=0;int x=0,subline=0;double subStart=0;unsigned int background=0,flags=0;PRectangle rect{};};
static_assert(sizeof(NotexEolValue)==64&&sizeof(NotexEolRequest)==72);
extern "C"{using NotexEolCall=bool(*)(void *,unsigned int,size_t,NotexEolValue *)noexcept;bool notex_edit_view_eol(void *,NotexEolCall,const NotexEolRequest *)noexcept;}
namespace{
ColourRGBA SelectionBackground(const EditModel &,const ViewStyle &,InSelection);ColourOptional SelectionForeground(const EditModel &,const ViewStyle &,InSelection);ColourRGBA TextBackground(const EditModel &,const ViewStyle &,const LineLayout *,ColourOptional,InSelection,bool,int,Sci::Position);void FillLineRemainder(Surface *,const EditModel &,const ViewStyle &,const LineLayout *,Sci::Line,PRectangle,XYPOSITION,int);void DrawTextBlob(Surface *,const ViewStyle &,PRectangle,std::string_view,ColourRGBA,ColourRGBA,bool);
struct EolContext{EditView *self;Surface *surface;const EditModel *model;const ViewStyle *view;const LineLayout *line;const NotexEolRequest *request;ColourOptional background;SelectionSegment virtualRange,portion;std::string_view rest,text;const Representation *representation=nullptr;char hex[4]{};DrawWrapMarkerFn custom=nullptr;std::exception_ptr error;};
void EolFrameArguments(NotexEolValue *value,int width,ColourRGBA colour){value->real=width;value->integer=colour.AsInteger();}
bool EolCall(void *opaque,unsigned int operation,size_t index,NotexEolValue *value)noexcept{auto &c=*static_cast<EolContext *>(opaque);const auto&r=*c.request;try{switch(operation){
 case 0:value->integer=c.model->pdoc->LineStart(r.line);break;
 case 1:value->integer=c.line->lines;break;
 case 2:value->integer=c.model->VirtualSpaceForLine(r.line);break;
 case 3:value->real=c.view->styles[c.line->EndLineStyle()].spaceWidth;break;
 case 4:value->real=c.line->GetPosition(value->integer);break;
 case 5:{const Style &style=c.view->styles[c.line->LastStyle()];value->integer=style.back.AsInteger();value->length=style.eolFilled;break;}
 case 6:value->integer=c.view->selection.visible;break;
 case 7:value->integer=static_cast<int>(c.view->selection.layer);break;
 case 8:value->integer=c.line->numCharsBeforeEOL;break;
 case 9:c.virtualRange=SelectionSegment(SelectionPosition(value->integer),SelectionPosition(value->integer,static_cast<Sci::Position>(value->length)));break;
 case 10:c.surface->FillRectangleAligned(value->rect,Fill(ColourRGBA(static_cast<int>(value->integer))));break;
 case 11:value->length=c.model->sel.Count();break;
 case 12:c.portion=c.model->sel.Range(index).Intersect(c.virtualRange);value->integer=!c.portion.Empty();break;
 case 13:{const auto &position=index?c.portion.end:c.portion.start;value->integer=position.Position();value->length=position.VirtualSpace();break;}
 case 14:value->integer=c.model->sel.RangeType(index);break;
 case 15:value->integer=SelectionBackground(*c.model,*c.view,static_cast<InSelection>(value->integer)).AsInteger();break;
 case 16:value->integer=c.model->LineEndInSelection(r.line);break;
 case 17:value->integer=c.model->pdoc->LinesTotal();break;
 case 18:value->integer=c.line->numCharsInLine;break;
 case 19:value->integer=c.line->styles[index];break;
 case 20:{const auto colour=SelectionForeground(*c.model,*c.view,static_cast<InSelection>(value->integer));value->length=colour.has_value();value->integer=colour.value_or(ColourRGBA{}).AsInteger();break;}
 case 21:value->integer=c.view->styles[index].fore.AsInteger();break;
 case 22:c.rest=std::string_view(&c.line->chars[value->integer],c.line->numCharsInLine-value->integer);value->length=c.rest.length();break;
 case 23:c.representation=c.model->reprs->RepresentationFromCharacter(index?c.rest.substr(0,1):c.rest);value->integer=c.representation!=nullptr;break;
 case 24:c.text=c.representation->stringRep;value->integer=static_cast<int>(c.representation->appearance);value->length=static_cast<unsigned int>(c.representation->colour.AsInteger());break;
 case 25:value->integer=static_cast<unsigned char>(c.rest.front());break;
 case 26:c.text=ControlCharacterString(static_cast<unsigned char>(value->integer));break;
 case 27:Hexits(c.hex,static_cast<int>(value->integer));c.text=c.hex;break;
 case 28:{const Interval span=c.line->Span(static_cast<int>(value->integer),static_cast<int>(value->length));value->rect.left=span.left;value->rect.right=span.right;break;}
 case 29:value->integer=TextBackground(*c.model,*c.view,c.line,c.background,static_cast<InSelection>(value->integer),false,static_cast<int>(value->length),index).AsInteger();break;
 case 30:value->integer=static_cast<int>(c.self->phasesDraw);break;
 case 31:DrawTextBlob(c.surface,*c.view,value->rect,c.text,ColourRGBA(static_cast<int>(value->integer)),ColourRGBA(static_cast<int>(value->length)),index!=0);break;
 case 32:c.surface->DrawTextTransparentUTF8(value->rect,c.view->styles[StyleControlChar].font.get(),value->rect.top+c.view->maxAscent,c.text,ColourRGBA(static_cast<int>(value->integer)));break;
 case 33:value->real=c.view->aveCharWidth;break;
 case 34:value->integer=c.view->styles[index].back.AsInteger();break;
 case 35:value->integer=static_cast<int>(c.view->eolAnnotationVisible);break;
 case 36:value->integer=c.model->pdoc->EOLAnnotationStyledText(r.line).text!=nullptr;break;
 case 37:value->integer=c.model->GetFoldDisplayText(r.line)!=nullptr;break;
 case 38:FillLineRemainder(c.surface,*c.model,*c.view,c.line,r.line,r.rect,value->real,r.subline);break;
 case 39:value->integer=static_cast<int>(c.view->wrap.visualFlags);break;
 case 40:value->integer=c.line->LineStart(static_cast<int>(value->integer));break;
 case 41:value->integer=c.view->IsLineFrameOpaque(c.model->caret.active,c.line->containsCaret);break;
 case 42:EolFrameArguments(value,c.view->GetFrameWidth(),c.view->ElementColourForced(Element::CaretLineBack));break;
 case 43:value->integer=static_cast<int>(c.view->wrap.visualFlagsLocation);break;
 case 44:c.custom=c.self->customDrawWrapMarker;value->integer=c.custom!=nullptr;break;
 case 45:value->integer=c.view->WrapColour().AsInteger();break;
 case 46:DrawWrapMarker(c.surface,value->rect,true,ColourRGBA(static_cast<int>(value->integer)));break;
 case 47:c.custom(c.surface,value->rect,true,ColourRGBA(static_cast<int>(value->integer)));break;
 default:return false;}return true;}catch(...){c.error=std::current_exception();return false;}}
}
