
struct Context{const Editor&editor;}context{*this};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t,NotexNavigationRange*range,ptrdiff_t*out)noexcept{const auto&editor=static_cast<Context*>(opaque)->editor;switch(op){
case 0:*out=editor.vs.ProtectionActive();break;
case 1:*out=editor.vs.styles[editor.pdoc->StyleIndexAt(a)].IsProtected();break;
case 2:*out=editor.sel.Count();break;
case 3:{const auto&r=editor.sel.Range(a);*range={{r.caret.Position(),r.caret.VirtualSpace()},{r.anchor.Position(),r.anchor.VirtualSpace()}};break;}
case 4:*out=editor.RangeContainsProtected(SelectionRange(SelectionPosition(range->caret.position,range->caret.virtualSpace),SelectionPosition(range->anchor.position,range->anchor.virtualSpace)));break;
default:return false;}return true;};
