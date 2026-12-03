struct NotexChangeControlRequest{intptr_t i[4]{};};
using NotexChangeControlCall=bool(*)(void*,int,NotexChangeControlRequest*)noexcept;
extern "C" {
bool notex_change_pointer_present(const void*)noexcept;
const void*notex_change_optional_log(const void*,const void*)noexcept;
bool notex_change_lengths_equal(intptr_t,intptr_t)noexcept;
bool notex_change_delete_guard(intptr_t,intptr_t,intptr_t)noexcept;
bool notex_change_log_control(int,void*,NotexChangeControlCall,NotexChangeControlRequest*)noexcept;
bool notex_change_reversion_control(int,void*,NotexChangeControlCall,NotexChangeControlRequest*)noexcept;
}
struct NotexChangeLogContext{
 ChangeLog&log;std::exception_ptr failure;EditionCount edition{};
 const EditionSet*editions=nullptr;std::optional<EditionSet> saved;EditionSetOwned reset;
 static bool Call(void*opaque,int op,NotexChangeControlRequest*r)noexcept{
  auto&c=*static_cast<NotexChangeLogContext*>(opaque);auto&log=c.log;
  return GuardEngineCallback(c.failure,false,[&]{switch(op){
  case 2:log.changeStack.Clear();break;case 3:log.insertEdition.DeleteAll();break;case 4:log.deleteEdition.DeleteAll();break;
  case 5:log.insertEdition.InsertSpace(r->i[0],r->i[1]);break;case 6:log.deleteEdition.InsertSpace(r->i[0],r->i[1]);break;
  case 7:log.insertEdition.DeleteRange(r->i[0],r->i[1]);break;
  case 8:c.editions=log.deleteEdition.ValueAt(r->i[0]).get();r->i[2]=notex_change_pointer_present(c.editions);break;
  case 9:c.saved.emplace(*c.editions);break;
  case 10:log.deleteEdition.DeleteRange(r->i[0],r->i[1]);break;
  case 11:c.reset=std::make_unique<EditionSet>(*c.saved);break;
  case 12:log.deleteEdition.SetValueAt(r->i[0],std::move(c.reset));break;
  case 13:log.deleteEdition.SetValueAt(r->i[0],std::make_unique<EditionSet>());break;
  case 14:EditionSetPush(*log.deleteEdition.ValueAt(r->i[0]),c.edition);break;
  case 15:{const EditionSetOwned&editions=log.deleteEdition.ValueAt(r->i[0]);editions->insert(editions->begin(),c.edition);break;}
  case 16:log.SaveRange(r->i[0],r->i[1]);break;case 17:log.CollapseRange(r->i[0],r->i[1]);break;
  case 18:log.SaveHistoryForDelete(r->i[0],r->i[1]);break;case 19:log.DeleteRange(r->i[0],r->i[1]);break;
  case 21:assert(notex_change_lengths_equal(log.insertEdition.Length(),log.deleteEdition.Length()));break;
  case 22:log.changeStack.Check();break;
  case 24:assert(notex_change_delete_guard(r->i[0],r->i[1],log.Length()));break;
  default:return false;}return true;});
 }
 void Run(int method,NotexChangeControlRequest&r){notex_change_log_control(method,this,Call,&r);if(failure)std::rethrow_exception(failure);}
};
void ChangeLog::Clear(Sci::Position length){NotexChangeLogContext c{*this};NotexChangeControlRequest r{};r.i[1]=length;c.Run(0,r);}
void ChangeLog::InsertSpace(Sci::Position pos,Sci::Position length){NotexChangeLogContext c{*this};NotexChangeControlRequest r{};r.i[0]=pos;r.i[1]=length;c.Run(1,r);}
void ChangeLog::DeleteRange(Sci::Position pos,Sci::Position length){NotexChangeLogContext c{*this};NotexChangeControlRequest r{};r.i[0]=pos;r.i[1]=length;c.Run(2,r);}
void ChangeLog::PushDeletionAt(Sci::Position pos,EditionCount edition){NotexChangeLogContext c{*this,{},edition};NotexChangeControlRequest r{};r.i[0]=pos;c.Run(3,r);}
void ChangeLog::InsertFrontDeletionAt(Sci::Position pos,EditionCount edition){NotexChangeLogContext c{*this,{},edition};NotexChangeControlRequest r{};r.i[0]=pos;c.Run(4,r);}
void ChangeLog::SaveHistoryForDelete(Sci::Position pos,Sci::Position length){NotexChangeLogContext c{*this};NotexChangeControlRequest r{};r.i[0]=pos;r.i[1]=length;c.Run(5,r);}
void ChangeLog::DeleteRangeSavingHistory(Sci::Position pos,Sci::Position length){NotexChangeLogContext c{*this};NotexChangeControlRequest r{};r.i[0]=pos;r.i[1]=length;c.Run(6,r);}
void ChangeLog::Check()const noexcept{NotexChangeLogContext c{const_cast<ChangeLog&>(*this)};NotexChangeControlRequest r{};c.Run(7,r);}

#define NOTEX_REVERSION_CONTEXT \
 struct Context{ChangeHistory&h;std::exception_ptr failure;};Context c{*this,{}}; \
 const auto call=[](void*opaque,int op,NotexChangeControlRequest*r)noexcept{auto&c=*static_cast<Context*>(opaque);return GuardEngineCallback(c.failure,false,[&]{switch(op){ \
 case 0:r->i[0]=notex_change_pointer_present(c.h.changeLogReversions.get());break; \
 case 1:c.h.changeLogReversions=std::make_unique<ChangeLog>();break; \
 case 2:c.h.changeLogReversions->Clear(c.h.changeLog.Length());break;case 3:c.h.Check();break; \
 case 4:c.h.changeLogReversions.reset();break;case 5:c.h.changeLog.SetSavePoint();break;case 6:c.h.EndReversion();break; \
 case 7:c.h.changeLog.Check();break;case 8:c.h.changeLogReversions->Check();break; \
 case 9:assert(notex_change_lengths_equal(c.h.changeLogReversions->Length(),c.h.changeLog.Length()));break; \
 default:return false;}return true;});};
void ChangeHistory::StartReversion(){NOTEX_REVERSION_CONTEXT NotexChangeControlRequest r{};notex_change_reversion_control(0,&c,call,&r);if(c.failure)std::rethrow_exception(c.failure);}
void ChangeHistory::EndReversion()noexcept{NOTEX_REVERSION_CONTEXT NotexChangeControlRequest r{};notex_change_reversion_control(1,&c,call,&r);if(c.failure)std::rethrow_exception(c.failure);}
void ChangeHistory::SetSavePoint(){NOTEX_REVERSION_CONTEXT NotexChangeControlRequest r{};notex_change_reversion_control(2,&c,call,&r);if(c.failure)std::rethrow_exception(c.failure);}
void ChangeHistory::Check()noexcept{NOTEX_REVERSION_CONTEXT NotexChangeControlRequest r{};notex_change_reversion_control(3,&c,call,&r);if(c.failure)std::rethrow_exception(c.failure);}
#undef NOTEX_REVERSION_CONTEXT
