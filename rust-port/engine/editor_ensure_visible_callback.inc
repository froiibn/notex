struct Context{Editor&editor;std::exception_ptr error;}context{*this,{}};
const auto callback=+[](void*opaque,unsigned op,intptr_t a,intptr_t b,intptr_t*out)noexcept{
 auto&state=*static_cast<Context*>(opaque);auto&e=state.editor;
 try{switch(op){
 case 0:*out=e.wrapPending.start;break;case 1:*out=e.WrapLines(WrapScope::wsAll);break;
 case 3:e.Redraw();break;case 4:*out=e.pcs->GetVisible(a);break;case 5:*out=static_cast<int>(e.pdoc->GetFoldLevel(a));break;case 6:*out=e.pdoc->GetFoldParent(a);break;
 case 7:*out=e.pcs->GetExpanded(a);break;case 8:e.pcs->SetExpanded(a,b!=0);break;case 9:e.ExpandLine(a);break;case 10:e.SetScrollBars();break;
 case 12:*out=e.pcs->DisplayFromDoc(a);break;case 13:*out=static_cast<int>(e.visiblePolicy.policy);break;case 14:*out=e.topLine;break;case 15:*out=e.visiblePolicy.slop;break;
 case 16:*out=e.LinesOnScreen();break;case 17:*out=e.MaxScrollPos();break;case 18:e.SetTopLine(a);break;case 19:e.SetVerticalScrollPos();break;
 default:return false;}return true;}catch(...){state.error=std::current_exception();return false;}
};
