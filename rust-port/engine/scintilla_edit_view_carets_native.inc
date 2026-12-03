struct NotexCaretsValue{ptrdiff_t integer=0;double real=0;PRectangle rect{};void *data=nullptr;size_t length=0;};
struct NotexCaretsRequest{ptrdiff_t line=0;int x=0,subline=0;PRectangle rect{};};
static_assert(sizeof(NotexCaretsValue)==64&&sizeof(NotexCaretsRequest)==48);
extern "C"{using NotexCaretsCall=bool(*)(void *,unsigned int,size_t,NotexCaretsValue *)noexcept;bool notex_edit_view_carets(void *,NotexCaretsCall,const NotexCaretsRequest *)noexcept;}
namespace{
void DrawBlockCaret(Surface *,const EditModel &,const ViewStyle &,const LineLayout *,int,int,Sci::Position,Sci::Position,PRectangle,ColourRGBA);
struct CaretsContext{const EditView *self;Surface *surface;const EditModel *model;const ViewStyle *view;const LineLayout *line;const NotexCaretsRequest *request;std::optional<ScreenLine>screen;std::unique_ptr<IScreenLineLayout>layout;std::exception_ptr error;};
bool CaretsCall(void *opaque,unsigned int operation,size_t index,NotexCaretsValue *value)noexcept{auto &c=*static_cast<CaretsContext *>(opaque);const auto&r=*c.request;try{switch(operation){
 case 0:value->integer=c.model->posDrag.IsValid();break;
 case 1:value->integer=c.view->selection.visible;break;
 case 2:value->integer=c.model->pdoc->LineStart(r.line);break;
 case 3:value->length=c.model->sel.Count();break;
 case 4:value->length=c.model->sel.Main();break;
 case 5:{const SelectionPosition position=value->integer?c.model->posDrag:c.model->sel.Range(index).caret;value->integer=position.Position();value->length=position.VirtualSpace();break;}
 case 6:value->integer=c.view->DrawCaretInsideSelection(c.model->inOverstrike,c.self->imeCaretBlockOverride);break;
 case 7:{const SelectionPosition &position=c.model->sel.Range(index).anchor;value->integer=position.Position();value->length=position.VirtualSpace();break;}
 case 8:value->integer=c.model->pdoc->MovePositionOutsideChar(value->integer,-1);break;
 case 9:value->real=c.view->styles[c.line->EndLineStyle()].spaceWidth;break;
 case 10:value->integer=c.line->InLine(static_cast<int>(value->integer),r.subline);break;
 case 11:value->integer=c.line->numCharsBeforeEOL;break;
 case 12:value->real=c.line->GetWidth(value->integer,static_cast<Sci::Position>(value->length));break;
 case 13:value->integer=c.line->LineStart(static_cast<int>(value->integer));break;
 case 14:value->integer=c.model->BidirectionalEnabled();break;
 case 15:c.screen.emplace(c.line,r.subline,*c.view,r.rect.right,c.self->tabWidthMinimumPixels);break;
 case 16:c.layout=c.surface->Layout(&*c.screen);break;
 case 17:value->real=c.layout->XFromPosition(static_cast<size_t>(value->integer));break;
 case 18:c.layout.reset();c.screen.reset();break;
 case 19:value->real=c.line->wrapIndent;break;
 case 20:value->integer=c.model->caret.active;break;
 case 21:value->integer=c.model->caret.on;break;
 case 22:value->integer=c.self->additionalCaretsBlink;break;
 case 23:value->integer=c.self->additionalCaretsVisible;break;
 case 24:value->integer=c.view->IsCaretVisible(value->integer!=0);break;
 case 25:value->integer=c.model->pdoc->Length();break;
 case 26:value->integer=c.line->numCharsInLine;break;
 case 27:value->real=c.view->aveCharWidth;break;
 case 28:value->integer=c.model->pdoc->LenChar(value->integer);break;
 case 29:value->integer=static_cast<int>(c.view->CaretShapeForMode(c.model->inOverstrike,value->integer!=0));break;
 case 30:value->integer=c.self->drawOverstrikeCaret;break;
 case 31:value->integer=c.self->imeCaretBlockOverride;break;
 case 32:value->integer=c.line->chars[value->integer];break;
 case 33:value->integer=c.view->caret.width;break;
 case 34:{constexpr Element elements[]={Element::CaretAdditional,Element::Caret};value->integer=c.view->ElementColourForced(elements[value->integer!=0]).AsInteger();break;}
 case 35:DrawBlockCaret(c.surface,*c.model,*c.view,c.line,r.subline,r.x,static_cast<Sci::Position>(index),static_cast<Sci::Position>(value->length),value->rect,ColourRGBA(static_cast<int>(value->integer)));break;
 case 36:c.surface->FillRectangleAligned(value->rect,Fill(ColourRGBA(static_cast<int>(value->integer))));break;
 default:return false;}return true;}catch(...){c.error=std::current_exception();return false;}}
}
