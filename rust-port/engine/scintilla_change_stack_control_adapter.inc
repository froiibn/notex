struct NotexChangeSpan{intptr_t start,length;int edition,count,direction;};
struct NotexChangeEdition{int edition,count;};
struct NotexChangeStackRequest{int*steps;size_t stepsLen;NotexChangeSpan*spans;size_t spansLen;NotexChangeSpan span;NotexChangeEdition edition;int result;};
using NotexChangeStackCall=bool(*)(void*,int,NotexChangeStackRequest*)noexcept;
extern "C" bool notex_change_stack_control(int,void*,NotexChangeStackCall,NotexChangeStackRequest*)noexcept;
static_assert(sizeof(NotexChangeSpan)==sizeof(ChangeSpan)&&alignof(NotexChangeSpan)==alignof(ChangeSpan));
#define NOTEX_CHANGE_STACK_CONTEXT \
 struct Context{ChangeStack&s;std::exception_ptr failure;};Context c{*this,{}}; \
 const auto call=[](void*opaque,int op,NotexChangeStackRequest*r)noexcept{auto&c=*static_cast<Context*>(opaque);return GuardEngineCallback(c.failure,false,[&]{switch(op){ \
 case 0:r->steps=c.s.steps.data();r->stepsLen=c.s.steps.size();r->spans=reinterpret_cast<NotexChangeSpan*>(c.s.changes.data());r->spansLen=c.s.changes.size();break; \
 case 1:c.s.steps.clear();break;case 2:c.s.changes.clear();break;case 3:c.s.steps.push_back(0);break; \
 case 4:c.s.changes.push_back({r->span.start,r->span.length,r->span.edition,r->span.count,static_cast<ChangeSpan::Direction>(r->span.direction)});break; \
 case 5:c.s.steps.pop_back();break;case 6:c.s.changes.pop_back();break;default:return false;}return true;});};
void ChangeStack::Clear()noexcept{NOTEX_CHANGE_STACK_CONTEXT NotexChangeStackRequest r{};notex_change_stack_control(0,&c,call,&r);}
void ChangeStack::AddStep(){NOTEX_CHANGE_STACK_CONTEXT NotexChangeStackRequest r{};notex_change_stack_control(1,&c,call,&r);if(c.failure)std::rethrow_exception(c.failure);}
void ChangeStack::PushDeletion(Sci::Position position,const EditionCount&ec){NOTEX_CHANGE_STACK_CONTEXT NotexChangeStackRequest r{};r.span.start=position;r.edition={ec.edition,ec.count};notex_change_stack_control(2,&c,call,&r);if(c.failure)std::rethrow_exception(c.failure);}
void ChangeStack::PushInsertion(Sci::Position position,Sci::Position length,int edition){NOTEX_CHANGE_STACK_CONTEXT NotexChangeStackRequest r{};r.span.start=position;r.span.length=length;r.span.edition=edition;notex_change_stack_control(3,&c,call,&r);if(c.failure)std::rethrow_exception(c.failure);}
int ChangeStack::PopStep()noexcept{NOTEX_CHANGE_STACK_CONTEXT NotexChangeStackRequest r{};notex_change_stack_control(4,&c,call,&r);return r.result;}
ChangeSpan ChangeStack::PopSpan(int maximum)noexcept{NOTEX_CHANGE_STACK_CONTEXT NotexChangeStackRequest r{};r.result=maximum;notex_change_stack_control(5,&c,call,&r);return {r.span.start,r.span.length,r.span.edition,r.span.count,static_cast<ChangeSpan::Direction>(r.span.direction)};}
void ChangeStack::SetSavePoint()noexcept{NOTEX_CHANGE_STACK_CONTEXT NotexChangeStackRequest r{};notex_change_stack_control(6,&c,call,&r);}
void ChangeStack::Check()const noexcept{
#ifdef _DEBUG
 const auto call=[](void*opaque,int op,NotexChangeStackRequest*r)noexcept{const auto&s=*static_cast<const ChangeStack*>(opaque);switch(op){case 0:r->steps=const_cast<int*>(s.steps.data());r->stepsLen=s.steps.size();r->spans=reinterpret_cast<NotexChangeSpan*>(const_cast<ChangeSpan*>(s.changes.data()));r->spansLen=s.changes.size();return true;default:return false;}};
 NotexChangeStackRequest r{};notex_change_stack_control(7,const_cast<ChangeStack*>(this),call,&r);assert(r.result);
#endif
}
#undef NOTEX_CHANGE_STACK_CONTEXT

struct NotexChangeEditionRequest{NotexChangeEdition*data;size_t length;NotexChangeEdition value;int count;};
using NotexChangeEditionCall=bool(*)(void*,int,NotexChangeEditionRequest*)noexcept;
extern "C" bool notex_change_edition_control(int,void*,NotexChangeEditionCall,NotexChangeEditionRequest*)noexcept;
static_assert(sizeof(NotexChangeEdition)==sizeof(EditionCount)&&alignof(NotexChangeEdition)==alignof(EditionCount));
namespace {
struct NotexEditionContext{EditionSet&set;std::exception_ptr failure;
 static bool Call(void*opaque,int op,NotexChangeEditionRequest*r)noexcept{auto&c=*static_cast<NotexEditionContext*>(opaque);return GuardEngineCallback(c.failure,false,[&]{switch(op){
 case 0:r->data=reinterpret_cast<NotexChangeEdition*>(c.set.data());r->length=c.set.size();break;
 case 1:c.set.push_back({r->value.edition,r->value.count});break;case 2:c.set.pop_back();break;default:return false;}return true;});}
};
void EditionSetPush(EditionSet&set,EditionCount value){NotexEditionContext c{set,{}};NotexChangeEditionRequest r{};r.value={value.edition,value.count};notex_change_edition_control(0,&c,NotexEditionContext::Call,&r);if(c.failure)std::rethrow_exception(c.failure);}
void EditionSetPop(EditionSet&set)noexcept{NotexEditionContext c{set,{}};NotexChangeEditionRequest r{};notex_change_edition_control(1,&c,NotexEditionContext::Call,&r);}
void EditionSetPopMany(EditionSet&set,int count)noexcept{NotexEditionContext c{set,{}};NotexChangeEditionRequest r{};r.count=count;notex_change_edition_control(2,&c,NotexEditionContext::Call,&r);}
}
