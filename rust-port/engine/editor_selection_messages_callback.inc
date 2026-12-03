
static_assert(static_cast<int>(Selection::SelTypes::stream)==1&&static_cast<int>(Selection::SelTypes::rectangle)==2&&static_cast<int>(Selection::SelTypes::lines)==3&&static_cast<int>(Selection::SelTypes::thin)==4&&static_cast<int>(SelectionMode::Rectangle)==1&&static_cast<int>(SelectionMode::Lines)==2&&static_cast<int>(SelectionMode::Thin)==3);
struct Context{Editor&editor;std::exception_ptr failure;}context{*this,{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t b,NotexNavigationRange*r,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.editor;const auto copy=[&](const SelectionRange&value){*r={{value.caret.Position(),value.caret.VirtualSpace()},{value.anchor.Position(),value.anchor.VirtualSpace()}};};const auto native=[&](){return SelectionRange(SelectionPosition(r->caret.position,r->caret.virtualSpace),SelectionPosition(r->anchor.position,r->anchor.virtualSpace));};try{switch(op){
case 0:*out=e.sel.Count();break;
case 1:copy(e.sel.Range(a));break;
case 2:e.sel.Range(a)=native();break;
case 3:e.InvalidateRange(a,b);break;
case 4:e.ContainerNeedsUpdate(Update::Selection);break;
case 10:*out=e.sel.MoveExtends();break;
case 11:*out=static_cast<int>(e.sel.selType);break;
case 12:e.sel.SetMoveExtends(a!=0);break;
case 13:e.sel.selType=static_cast<Selection::SelTypes>(a);break;
case 14:copy(e.sel.RangeMain());break;
case 15:e.sel.Rectangular()=native();break;
case 16:{const auto range=native();e.SetSelection(range.caret,range.anchor);break;}
case 17:e.InvalidateWholeSelection();break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
