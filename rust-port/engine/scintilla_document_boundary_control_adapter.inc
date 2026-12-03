#include "notex_document_boundary_control_abi.h"
static void NotexRunDocumentBoundary(int method,void*context,void(*call)(void*,int,NotexDocumentBoundaryRequest*),NotexDocumentBoundaryRequest&r){size_t step=0;int op;while((op=notex_document_boundary_next(method,&step,&r))>=0)call(context,op,&r);}
void Document::StyleToAdjustingLineDuration(Sci::Position position){
 struct Context{Document&d;std::optional<ElapsedPeriod>timer;static void Call(void*opaque,int op,NotexDocumentBoundaryRequest*r){auto&c=*static_cast<Context*>(opaque);switch(op){case 0:r->start=c.d.GetEndStyled();break;case 1:c.timer.emplace();break;case 2:c.d.EnsureStyledTo(r->position);break;case 3:r->duration=c.timer->Duration();break;case 4:c.d.durationStyleOneByte.AddSample(r->length,r->duration);break;}}};
 Context c{*this,{}};NotexDocumentBoundaryRequest r{};r.position=position;NotexRunDocumentBoundary(0,&c,Context::Call,r);
}
void SCI_METHOD Document::ChangeLexerState(Sci_Position start,Sci_Position end){const DocModification mh(ModificationFlags::LexerState,start,notex_document_lexer_change_length(start,end),0,nullptr,0);NotifyModified(mh);}
void Document::SetViewState(void*view,ViewStateShared state){
 struct Context{Document&d;void*view;ViewStateShared&state;static void Call(void*opaque,int op,NotexDocumentBoundaryRequest*){auto&c=*static_cast<Context*>(opaque);switch(op){case 5:c.d.viewData[c.view]=std::move(c.state);break;case 6:c.d.viewData.erase(c.view);break;}}};
 Context c{*this,view,state};NotexDocumentBoundaryRequest r{};r.state=state.get();NotexRunDocumentBoundary(1,&c,Context::Call,r);
}
ViewStateShared Document::GetViewState(void*view)const noexcept{
 try{
  struct Context{const Document&d;void*view;decltype(viewData)::const_iterator current;ViewStateShared result;static void Call(void*opaque,int op,NotexDocumentBoundaryRequest*r){auto&c=*static_cast<Context*>(opaque);switch(op){case 7:c.current=c.d.viewData.find(c.view);r->found=c.current!=c.d.viewData.end();break;case 8:c.result=c.current->second;break;}}};
  Context c{*this,view,{},{}};NotexDocumentBoundaryRequest r{};NotexRunDocumentBoundary(2,&c,Context::Call,r);return std::move(c.result);
 }catch(...){return {};}
}
