
struct Context{Editor&editor;std::exception_ptr failure;std::optional<SelectionWithScroll>snapshot;}context{*this,{},std::nullopt};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t b,NotexNavigationRange*,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.editor;try{switch(op){
case 40:e.EnsureModelState();break;
case 41:*out=FlagSet(e.undoSelectionHistoryOption,UndoSelectionHistoryOption::Enabled);break;
case 42:*out=static_cast<bool>(e.modelState);break;
case 43:*out=e.pdoc->UndoCurrent();break;
case 44:c.snapshot=e.modelState->SelectionFromStack(static_cast<int>(a),static_cast<UndoRedo>(b));*out=!c.snapshot->selection.empty();break;
case 45:*out=FlagSet(e.undoSelectionHistoryOption,UndoSelectionHistoryOption::Scroll);break;
case 46:e.ScrollTo(c.snapshot->topLine);break;
case 47:e.sel=Selection(c.snapshot->selection);break;
case 48:*out=e.sel.IsRectangular();break;
case 49:*out=e.sel.Main();break;
case 50:e.SetRectangularRange();break;
case 51:*out=e.sel.Count();break;
case 52:e.sel.SetMain(a);break;
case 33:e.Redraw();break;
case 53:e.SetEmptySelection(a);break;
case 54:e.EnsureCaretVisible();break;
case 55:c.snapshot.reset();break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
