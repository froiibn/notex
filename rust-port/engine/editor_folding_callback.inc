
static_assert(static_cast<int>(FoldLevel::Base)==0x400&&static_cast<int>(FoldLevel::NumberMask)==0xfff&&static_cast<int>(FoldLevel::HeaderFlag)==0x2000&&static_cast<int>(FoldLevel::WhiteFlag)==0x1000&&static_cast<int>(FoldAction::Contract)==0&&static_cast<int>(FoldAction::Expand)==1&&static_cast<int>(FoldAction::Toggle)==2&&static_cast<int>(FoldAction::ContractEveryLevel)==4&&static_cast<int>(AutomaticFold::Show)==1);
struct Context{const Editor&editor;std::exception_ptr failure;}context{*this,{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t b,NotexNavigationRange*r,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=const_cast<Editor&>(c.editor);try{switch(op){
case 0:*out=e.pdoc->GetLastChild(a);break;
case 1:*out=e.pdoc->GetLastChild(a,static_cast<FoldLevel>(b));break;
case 2:*out=static_cast<int>(e.pdoc->GetFoldLevel(a));break;
case 3:e.pcs->SetVisible(a,b,r->caret.virtualSpace!=0);break;
case 4:*out=e.pcs->GetExpanded(a);break;
case 5:*out=e.pcs->SetExpanded(a,b!=0);break;
case 6:*out=e.pcs->GetVisible(a);break;
case 7:*out=e.pdoc->GetFoldParent(a);break;
case 8:*out=e.pdoc->LinesTotal();break;
case 9:*out=e.pcs->ContractedNext(a);break;
case 10:e.RedrawSelMargin();break;
case 11:e.EnsureCaretVisible();break;
case 12:*out=e.pdoc->SciLineFromPosition(e.sel.MainCaret());break;
case 13:e.EnsureLineVisible(a,b!=0);break;
case 14:e.GoToLine(a);break;
case 15:e.SetScrollBars();break;
case 16:e.Redraw();break;
case 17:*out=e.pcs->HiddenLines();break;
case 18:e.pdoc->EnsureStyledTo(a);break;
case 19:*out=e.pdoc->Length();break;
case 20:e.pcs->ExpandAll();break;
case 21:*out=static_cast<int>(e.foldAutomatic);break;
case 22:*out=e.pdoc->SciLineFromPosition(a);break;
case 23:e.NotifyNeedShown(a,b);break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
