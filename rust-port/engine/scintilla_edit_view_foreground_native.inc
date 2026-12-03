struct NotexForegroundValue{ptrdiff_t integer=0;double real=0;PRectangle rect{};void *data=nullptr;size_t length=0;};
struct NotexForegroundRequest{ptrdiff_t first=0,last=0,origin=0,visible=0;int x=0,subline=0;unsigned int background=0,flags=0;PRectangle rect{};};
static_assert(sizeof(NotexForegroundValue)==64&&sizeof(NotexForegroundRequest)==80);
extern "C"{using NotexForegroundCall=bool(*)(void *,unsigned int,size_t,NotexForegroundValue *)noexcept;bool notex_edit_view_foreground(void *,NotexForegroundCall,const NotexForegroundRequest *)noexcept;}
extern "C"{using NotexForegroundResource=void(*)(void *,unsigned int)noexcept;void notex_edit_view_drop_graphics(void *,NotexForegroundResource)noexcept;int notex_edit_view_invalidate_singles()noexcept;}
namespace{
InSelection CharacterInCursesSelection(Sci::Position,const EditModel &,const ViewStyle &)noexcept;ColourOptional SelectionForeground(const EditModel &,const ViewStyle &,InSelection);ColourRGBA TextBackground(const EditModel &,const ViewStyle &,const LineLayout *,ColourOptional,InSelection,bool,int,Sci::Position);void DrawTextBlob(Surface *,const ViewStyle &,PRectangle,std::string_view,ColourRGBA,ColourRGBA,bool);void DrawTabArrow(Surface *,PRectangle,int,const ViewStyle &,Stroke);
struct ForegroundContext{EditView *self;Surface *surface;const EditModel *model;const ViewStyle *view;const LineLayout *line;const NotexForegroundRequest *request;ColourOptional background;void(*guide)(const void *,Surface *,double,PRectangle,bool,bool);int style=0;const Font *font=nullptr;const IDecoration *decoration=nullptr;const Indicator *indicator=nullptr;DrawTabArrowFn custom=nullptr;std::string_view text;TextSegment segment{};std::optional<BreakFinder>finder;std::exception_ptr error;};
void ForegroundRunArguments(NotexForegroundValue *value,Sci::Position start,Sci::Position end){value->integer=start;value->length=end;}
bool ForegroundCall(void *opaque,unsigned int operation,size_t index,NotexForegroundValue *value)noexcept{auto &c=*static_cast<ForegroundContext *>(opaque);const auto&r=*c.request;try{switch(operation){
 case 0:switch(index){case 0:value->integer=c.view->SelectionBackgroundDrawn();break;case 1:value->integer=c.view->WhitespaceBackgroundDrawn();break;case 2:value->real=c.view->spaceWidth;break;case 3:value->integer=c.view->lineHeight;break;case 4:value->real=c.view->maxAscent;break;case 5:value->integer=static_cast<int>(c.self->phasesDraw);break;case 6:value->integer=c.view->SelectionTextDrawn();break;case 7:value->integer=c.view->indicatorsSetFore;break;case 8:value->integer=c.model->hoverIndicatorPos;break;case 9:value->integer=c.view->selection.visible;break;case 10:value->integer=static_cast<int>(c.view->caret.style);break;case 11:value->integer=static_cast<int>(c.view->tabDrawMode);break;case 12:value->integer=static_cast<int>(c.view->viewIndentationGuides);break;case 13:value->integer=c.line->xHighlightGuide;break;case 14:value->integer=static_cast<int>(c.view->viewWhitespace);break;case 15:value->integer=c.self->tabArrowHeight;break;case 16:value->real=c.view->maxDescent;break;case 17:value->integer=c.view->controlCharSymbol;break;case 18:value->integer=c.view->styles[c.style].visible;break;case 19:value->integer=c.view->styles[c.style].invisibleRepresentation[0];break;case 20:value->integer=c.view->whitespaceSize;break;case 21:value->integer=c.view->hotspotUnderline;break;case 22:value->integer=c.view->styles[c.style].underline;break;}break;
 case 1:value->real=c.line->GetPosition(value->integer);break;
 case 2:value->integer=c.model->pdoc->IndentSize();break;
 case 3:c.finder.emplace(c.line,&c.model->sel,ForwardRange(r.first,r.last),value->integer,value->real,static_cast<BreakFinder::BreakFor>(index),c.model->pdoc,c.model->reprs.get(),c.view);break;
 case 4:value->integer=c.finder->More();break;
 case 5:c.segment=c.finder->Next();value->integer=c.segment.start;value->length=c.segment.length;value->real=c.segment.representation!=nullptr;break;
 case 6:{const Interval span=c.line->Span(static_cast<int>(value->integer),static_cast<int>(value->length));value->rect.left=span.left;value->rect.right=span.right;break;}
 case 7:c.style=c.line->styles[value->integer];value->integer=c.view->styles[c.style].fore.AsInteger();c.font=c.view->styles[c.style].font.get();value->length=c.style;break;
 case 8:value->integer=c.model->hotspot.ContainsCharacter(value->integer);break;
 case 9:{constexpr Element elements[]={Element::HotSpotActive,Element::WhiteSpace};const auto colour=c.view->ElementColour(elements[index]);value->integer=colour.value_or(ColourRGBA{}).AsInteger();value->length=colour.has_value();break;}
 case 10:{const auto &decorations=c.model->pdoc->decorations->View();value->data=const_cast<const IDecoration **>(decorations.data());value->length=decorations.size();break;}
 case 11:c.decoration=static_cast<const IDecoration *>(value->data);break;
 case 12:value->integer=c.decoration->ValueAt(value->integer);break;
 case 13:c.indicator=&c.view->indicators[c.decoration->Indicator()];break;
 case 14:value->integer=c.indicator->IsDynamic();break;
 case 15:ForegroundRunArguments(value,c.decoration->StartRun(value->integer),c.decoration->EndRun(value->integer));break;
 case 16:value->integer=static_cast<int>(c.indicator->sacHover.style);break;
 case 17:value->integer=c.indicator->sacHover.fore.AsInteger();break;
 case 18:value->integer=static_cast<int>(c.indicator->sacNormal.style);break;
 case 19:value->integer=static_cast<int>(c.indicator->Flags());break;
 case 20:value->integer=c.indicator->sacNormal.fore.AsInteger();break;
 case 21:value->integer=c.model->sel.CharacterInSelection(value->integer);break;
 case 22:value->integer=CharacterInCursesSelection(value->integer,*c.model,*c.view);break;
 case 23:{const auto colour=SelectionForeground(*c.model,*c.view,static_cast<InSelection>(value->integer));value->integer=colour.value_or(ColourRGBA{}).AsInteger();value->length=colour.has_value();break;}
 case 24:value->integer=TextBackground(*c.model,*c.view,c.line,c.background,static_cast<InSelection>(value->integer),value->length!=0,c.style,index).AsInteger();break;
 case 25:value->integer=c.line->chars[index];break;
 case 26:value->integer=c.view->WhiteSpaceVisible(value->integer!=0);break;
 case 27:value->integer=c.view->ElementColourForced(Element::WhiteSpaceBack).AsInteger();break;
 case 28:c.surface->FillRectangleAligned(value->rect,Fill(ColourRGBA(static_cast<int>(value->integer))));break;
 case 29:{const Interval span=c.line->SpanByte(static_cast<int>(index));value->rect.left=span.left;value->rect.right=span.right;break;}
 case 30:c.guide(c.self,c.surface,value->real,value->rect,value->integer!=0,value->length!=0);break;
 case 31:c.custom=c.self->customDrawTabArrow;value->integer=c.custom!=nullptr;break;
 case 32:DrawTabArrow(c.surface,value->rect,static_cast<int>(index),*c.view,Stroke(ColourRGBA(static_cast<int>(value->integer)),1.0f));break;
 case 33:c.custom(c.surface,value->rect,static_cast<int>(index),*c.view,Stroke(ColourRGBA(static_cast<int>(value->integer)),1.0f));break;
 case 34:{const Font *font=c.view->styles[StyleControlChar].font.get();const char symbol[2]={static_cast<char>(c.view->controlCharSymbol),0};c.surface->DrawTextNoClip(value->rect,font,value->real,std::string_view(symbol),ColourRGBA(static_cast<int>(value->integer)),ColourRGBA(static_cast<int>(value->length)));break;}
 case 35:value->integer=static_cast<int>(c.segment.representation->appearance);value->length=static_cast<unsigned int>(c.segment.representation->colour.AsInteger());break;
 case 36:DrawTextBlob(c.surface,*c.view,value->rect,c.segment.representation->stringRep,ColourRGBA(static_cast<int>(value->integer)),ColourRGBA(static_cast<int>(value->length)),index!=0);break;
 case 37:c.surface->DrawTextTransparentUTF8(value->rect,c.view->styles[StyleControlChar].font.get(),value->real,c.segment.representation->stringRep,ColourRGBA(static_cast<int>(value->integer)));break;
 case 38:c.text=std::string_view(&c.line->chars[c.segment.start],c.segment.length);break;
 case 39:c.text=c.view->styles[c.style].invisibleRepresentation;break;
 case 40:c.surface->DrawTextTransparent(value->rect,c.font,value->real,c.text,ColourRGBA(static_cast<int>(value->integer)));break;
 case 41:c.surface->DrawTextNoClip(value->rect,c.font,value->real,c.text,ColourRGBA(static_cast<int>(value->integer)),ColourRGBA(static_cast<int>(value->length)));break;
 case 42:c.surface->DrawTextTransparentUTF8(value->rect,c.font,value->real,c.text,ColourRGBA(static_cast<int>(value->integer)));break;
 case 43:c.surface->DrawTextNoClipUTF8(value->rect,c.font,value->real,c.text,ColourRGBA(static_cast<int>(value->integer)),ColourRGBA(static_cast<int>(value->length)));break;
 default:return false;}return true;}catch(...){c.error=std::current_exception();return false;}}
}

