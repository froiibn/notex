struct NotexLayoutValue{ptrdiff_t integer=0;double real=0;void *data=nullptr;size_t length=0;};
static_assert(sizeof(NotexLayoutValue)==32);
extern "C"{using NotexLayoutCall=bool(*)(void *,unsigned int,size_t,NotexLayoutValue *)noexcept;bool notex_edit_view_layout(void *,NotexLayoutCall,bool,int,bool)noexcept;}
namespace{
void LayoutSegments(IPositionCache *,Surface *,const ViewStyle &,LineLayout *,const std::vector<TextSegment> &,std::atomic<uint32_t> &,bool,bool);
struct LayoutContext{EditView *self;const EditModel *model;Surface *surface;const ViewStyle *view;LineLayout *line;std::vector<TextSegment>segments;std::optional<BreakFinder>finder;std::atomic<uint32_t>next{0};std::exception_ptr error;};
bool LayoutCall(void *opaque,unsigned int operation,size_t index,NotexLayoutValue *value)noexcept{
 auto &c=*static_cast<LayoutContext *>(opaque);
 try{
  switch(operation){
  case 0:value->integer=c.line->LineNumber();break;
  case 1:PLATFORM_ASSERT(value->integer<c.model->pdoc->LinesTotal());PLATFORM_ASSERT(c.line->chars);break;
  case 2:value->integer=c.model->pdoc->LineStart(value->integer);break;
  case 3:value->integer=c.line->maxLineLength;break;
  case 4:value->integer=static_cast<int>(c.line->validity);break;
  case 5:value->integer=c.view->viewEOL;break;
  case 6:value->integer=c.model->pdoc->LineEnd(value->integer);break;
  case 7:value->integer=c.line->numCharsInLine;break;
  case 8:value->integer=c.model->pdoc->CharAt(value->integer);break;
  case 9:value->integer=c.model->pdoc->StyleIndexAt(value->integer);break;
  case 10:value->integer=c.line->styles[index];break;
  case 11:value->integer=c.line->chars[index];break;
  case 12:value->integer=static_cast<int>(c.view->styles[index].caseForce);break;
  case 13:value->integer=c.line->widthLine;break;
  case 14:c.line->validity=static_cast<LineLayout::ValidLevel>(value->integer);break;
  case 15:c.line->widthLine=static_cast<int>(value->integer);break;
  case 16:c.line->lines=static_cast<int>(value->integer);break;
  case 17:value->integer=static_cast<int>(c.view->edgeState);break;
  case 19:value->integer=c.model->pdoc->FindColumn(value->integer,c.view->theEdge.column);break;
  case 20:c.line->edgeColumn=static_cast<int>(value->integer);break;
  case 21:c.model->pdoc->GetCharRange(c.line->chars.get(),value->integer,value->length);break;
  case 22:c.model->pdoc->GetStyleRange(c.line->styles.get(),value->integer,value->length);break;
  case 23:value->integer=c.view->someStylesForceCase;break;
  case 24:c.line->chars[index]=static_cast<char>(value->integer);break;
  case 25:c.line->styles[index]=static_cast<unsigned char>(value->integer);break;
  case 26:c.line->xHighlightGuide=static_cast<int>(value->integer);break;
  case 27:c.line->ClearPositions();break;
  case 28:c.self->CalculateSingles(*c.model,c.surface,*c.view,value->integer!=0);break;
  case 29:c.finder.emplace(c.line,nullptr,ForwardRange(0,value->length),value->integer,0,BreakFinder::BreakFor::Text,c.model->pdoc,c.model->reprs.get(),nullptr);break;
  case 30:value->integer=static_cast<int>(c.self->singlesState);break;
  case 31:value->integer=c.finder->More();break;
  case 32:value->integer=c.finder->SetNextSingleByteWidth(c.self->singles);break;
  case 33:c.segments.push_back(c.finder->Next());break;
  case 34:value->integer=c.segments.size();break;
  case 35:value->integer=c.self->maxLayoutThreads;break;
  case 36:value->integer=c.surface->SupportsFeature(Supports::ThreadSafeMeasureWidths);break;
  case 37:value->integer=c.model->pdoc->dbcsCodePage;break;
  case 38:{const bool unicode=value->integer!=0,multi=value->real!=0;IPositionCache *cache=c.self->posCache.get();RunThreads(value->length,[cache,&c,unicode,multi](){LayoutSegments(cache,c.surface,*c.view,c.line,c.segments,c.next,unicode,multi);});break;}
  case 39:c.line->numCharsInLine=static_cast<int>(value->integer);break;
  case 40:c.line->numCharsBeforeEOL=static_cast<int>(value->integer);break;
  case 41:c.line->CalculatePositions(value->integer,*c.self,*c.view);break;
  case 42:value->real=c.line->GetPosition(value->integer);break;
  case 43:value->integer=static_cast<int>(c.view->wrap.visualFlags);break;
  case 44:value->real=c.view->aveCharWidth;break;
  case 45:value->integer=static_cast<int>(c.view->wrap.indentMode);break;
  case 46:value->integer=c.view->wrap.visualStartIndent;break;
  case 47:value->integer=c.model->pdoc->IndentSize();break;
  case 48:value->real=c.view->spaceWidth;break;
  case 49:c.line->wrapIndent=value->real;break;
  case 50:value->real=c.line->wrapIndent;break;
  case 51:c.line->WrapLine(c.model->pdoc,value->integer,c.view->wrap.state,static_cast<int>(value->length));break;
  case 52:c.finder.reset();std::vector<TextSegment>().swap(c.segments);break;
  default:return false;
  }
  return true;
 }catch(...){c.error=std::current_exception();return false;}
}
}
