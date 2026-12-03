
struct Context{Editor&editor;const char*serialized;std::exception_ptr failure;}context{*this,serialized,{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t,ptrdiff_t,NotexNavigationRange*,ptrdiff_t*)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.editor;try{switch(op){
case 30:e.sel=Selection(c.serialized);break;
case 31:e.sel.Truncate(e.pdoc->Length());break;
case 32:e.SetRectangularRange();break;
case 33:e.Redraw();break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
