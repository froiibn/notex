struct NotexMeasureValue{ptrdiff_t integer=0;double real=0;void *data=nullptr;size_t length=0;};
static_assert(sizeof(NotexMeasureValue)==32);
extern "C"{using NotexMeasureCall=bool(*)(void *,unsigned int,size_t,NotexMeasureValue *)noexcept;bool notex_edit_view_measure(void *,NotexMeasureCall,bool,bool)noexcept;bool notex_edit_view_bidi(void *,NotexMeasureCall)noexcept;}
namespace{
struct MeasureContext{
 IPositionCache *cache=nullptr;Surface *surface=nullptr;const ViewStyle *view=nullptr;LineLayout *line=nullptr;
 const std::vector<TextSegment> *segments=nullptr;std::atomic<uint32_t> *next=nullptr;const TextSegment *segment=nullptr;
 unsigned int style=0;std::string_view invisible;const EditModel *model=nullptr;std::exception_ptr error;
};
bool MeasureCall(void *opaque,unsigned int operation,size_t index,NotexMeasureValue *value)noexcept{
 auto &c=*static_cast<MeasureContext *>(opaque);
 try{
  switch(operation){
  case 0:value->integer=c.next->fetch_add(1,std::memory_order_acq_rel);value->length=c.segments->size();break;
  case 11:c.segment=&(*c.segments)[index];c.style=c.line->styles[c.segment->start];value->data=c.line->PositionsFor(c.segment->start);value->length=c.segment->length;break;
  case 1:value->integer=c.view->styles[c.style].visible;break;
  case 2:value->integer=c.segment->representation!=nullptr;break;
  case 3:value->integer=c.line->chars[c.segment->start];break;
  case 4:value->real=c.view->styles[c.style].spaceWidth;break;
  case 5:c.invisible=c.view->styles[c.style].invisibleRepresentation;value->length=c.invisible.length();break;
  case 6:{
   XYPOSITION *positions=static_cast<XYPOSITION *>(value->data);
   const bool unicode=value->integer!=0;const bool multi=value->real!=0;
   switch(index){
   case 0:c.cache->MeasureWidths(c.surface,*c.view,StyleControlChar,true,c.segment->representation->stringRep,positions,multi);break;
   case 1:c.cache->MeasureWidths(c.surface,*c.view,c.style,unicode,std::string_view(&c.line->chars[c.segment->start],c.segment->length),positions,multi);break;
   case 2:c.cache->MeasureWidths(c.surface,*c.view,c.style,true,c.invisible,positions,multi);break;
   }break;
  }
  case 7:value->integer=static_cast<int>(c.view->tabDrawMode);break;
  case 8:value->real=c.view->controlCharWidth;break;
  case 9:if(index==0){value->length=c.segment->representation->stringRep.length();value->integer=FlagSet(c.segment->representation->appearance,RepresentationAppearance::Blob);}else{value->length=c.invisible.length();}break;
  case 10:value->real=c.view->ctrlCharPadding;break;
  case 20:value->integer=c.model->BidirectionalEnabled();break;
  case 21:value->integer=c.line->numCharsInLine;break;
  case 22:c.line->EnsureBidiData();break;
  case 23:c.line->bidiData->stylesFonts[index]=c.view->styles[c.line->styles[index]].font;break;
  case 24:c.line->bidiData->stylesFonts[index].reset();break;
  case 25:value->integer=UTF8DrawBytes(&c.line->chars[index],c.line->numCharsInLine-index);break;
  case 26:value->integer=c.model->reprs->RepresentationFromCharacter(std::string_view(&c.line->chars[index],value->integer))!=nullptr;break;
  case 27:c.line->bidiData->widthReprs[index]=value->real;break;
  case 28:value->integer=c.line->chars[index];break;
  case 29:value->real=c.line->GetWidth(value->integer,index);break;
  case 30:c.line->bidiData.reset();break;
  default:return false;
  }
  return true;
 }catch(...){c.error=std::current_exception();return false;}
}
void MeasureFailure(MeasureContext &context,bool success){if(!success){if(context.error)std::rethrow_exception(context.error);throw std::logic_error("invalid native representation length");}}
}
