struct NotexMarkerSlotRequest{ptrdiff_t line,next;int handle,number;bool all,changed,empty;const void*pointer;};
extern "C" bool notex_marker_slot_control(int,void*,bool(*)(void*,int,NotexMarkerSlotRequest*)noexcept,NotexMarkerSlotRequest*)noexcept;
struct SlotContext{Context&parent;bool*changed;};
bool RunSlot(int method,void*state,Line line,int handle=0,int number=0,bool all=false,bool*changed=nullptr)noexcept{
 SlotContext c{GetContext(state),changed};NotexMarkerSlotRequest r{};r.line=line;r.handle=handle;r.number=number;r.all=all;
 const bool complete=notex_marker_slot_control(method,&c,[](void*opaque,int op,NotexMarkerSlotRequest*r)noexcept{
  auto&c=*static_cast<SlotContext*>(opaque);auto&slots=c.parent.slots;
  return GuardEngineCallback(c.parent.failure,false,[&]{switch(op){
  case 0:r->pointer=slots[r->line].get();break;case 1:slots[r->line]=std::make_unique<MarkerHandleSet>();break;
  case 2:slots[r->line]->CombineWith(slots[r->next].get());break;case 3:slots[r->next].reset();break;
  case 4:slots[r->line]->InsertHandle(r->handle,r->number);break;
  case 5:r->changed=slots[r->line]->RemoveNumber(r->number,r->all);*c.changed=r->changed;break;
  case 6:r->empty=slots[r->line]->Empty();break;case 7:slots[r->line].reset();break;
  case 8:slots[r->line]->RemoveHandle(r->handle);break;default:return false;}return true;});
 },&r);return complete;
}
