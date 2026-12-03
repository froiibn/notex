struct NotexUndoAppendRequest{UndoState state;Incoming incoming;AppendPlan plan;const HistoryActions*history;const char*result;int index;ptrdiff_t actionCount;};
extern "C" bool notex_undo_append_control(void*,bool(*)(void*,int,NotexUndoAppendRequest*)noexcept,NotexUndoAppendRequest*)noexcept;
const char*UndoHistory::AppendAction(ActionType type,Sci::Position position,const char*data,Sci::Position length,bool&startSequence,bool mayCoalesce){
 struct Context{UndoHistory&h;ActionType type;Sci::Position position;const char*data;Sci::Position length;bool&startSequence;bool mayCoalesce;HistoryActions history;std::exception_ptr failure;};
 Context c{*this,type,position,data,length,startSequence,mayCoalesce,History(actions),{}};NotexUndoAppendRequest r{};
 notex_undo_append_control(&c,[](void*opaque,int op,NotexUndoAppendRequest*r)noexcept{
  auto&c=*static_cast<Context*>(opaque);auto&h=c.h;return GuardEngineCallback(c.failure,false,[&]{switch(op){
  case 0:r->state={h.currentAction,h.savePoint,h.tentativePoint,h.undoSequenceDepth,h.detach.value_or(-1),h.detach.has_value()};r->incoming={c.position,c.length,static_cast<uint8_t>(c.type),c.mayCoalesce};r->history=&c.history;break;
  case 1:h.savePoint=r->plan.savePoint;break;case 2:h.detach=r->plan.detach;break;case 3:h.detach.reset();break;
  case 4:c.startSequence=r->plan.startSequence;break;case 5:h.actions.types[r->index].mayCoalesce=false;break;
  case 6:r->result=h.scraps->Push(c.data,c.length);break;case 7:r->actionCount=h.actions.SSize();break;
  case 8:h.actions.PushBack();break;case 9:h.actions.Truncate(r->index);break;
  case 10:h.actions.Create(h.currentAction,c.type,c.position,c.length,r->plan.mayCoalesce);break;
  case 11:h.currentAction=r->index;break;default:return false;}return true;});
 },&r);
 if(c.failure)std::rethrow_exception(c.failure);return r.result;
}
