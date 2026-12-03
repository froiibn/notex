
struct Context{Editor&editor;std::exception_ptr failure;}context{*this,{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t b,NotexEditorNotifyFrame*f,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.editor;try{switch(op){
case 0:*out=static_cast<int>(e.changeHistoryOption);break;
case 1:e.Redraw();break;
case 2:*out=e.LineFromLocation(Point(f->x,f->y));break;
case 3:*out=e.PositionFromLocation(Point(f->x,f->y),true);break;
case 4:*out=static_cast<int>(e.needUpdateUI);break;
case 5:*out=e.updateTextStart;break;
case 6:e.needUpdateUI=static_cast<Update>(a);e.updateTextStart=b;break;
case 7:f->metric=e.vs.ExternalMarginWidth();break;
case 9:e.RememberCurrentSelectionForRedoOntoStack();break;
case 10:*out=e.pdoc->decorations->AllOnFor(a);break;
case 11:*out=e.pdoc->decorations->ClickNotified();break;
case 12:e.pdoc->decorations->SetClickNotified(a!=0);break;
case 13:*out=e.vs.MarginFromLocation(Point(f->x,f->y));break;
case 14:*out=e.vs.ms[a].sensitive;break;
case 15:*out=e.pdoc->LineStart(a);break;
case 16:*out=e.vs.ms[a].mask;break;
case 17:*out=static_cast<int>(e.foldAutomatic);break;
case 18:*out=e.pdoc->SciLineFromPosition(a);break;
case 20:e.FoldAll(static_cast<FoldAction>(a));break;
case 21:e.FoldExpand(a,static_cast<FoldAction>(b),f->notification.foldLevelNow);break;
case 22:e.FoldLine(a,static_cast<FoldAction>(b));break;
case 23:*out=static_cast<int>(e.pdoc->GetFoldLevel(a));break;
case 100:e.NotifyParent(f->notification);break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
