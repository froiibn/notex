struct Context{LineAnnotation&annotation;std::unique_ptr<char[]>pending;std::exception_ptr failure;}context{*this,{},{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,NotexAnnotationsFrame*f,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.annotation;try{switch(op){
case 0:*out=e.annotations.Length();break;
case 1:e.annotations[a].reset();break;
case 2:*out=e.Style(a);break;
case 3:c.pending=std::unique_ptr<char[]>(new char[f->layout.size]);f->record=c.pending.get();break;
case 4:e.annotations.EnsureLength(a);break;
case 5:e.annotations[a]=std::move(c.pending);break;
case 6:f->old=e.annotations[a].get();break;
case 97:throw std::length_error("annotation line capacity");
case 98:throw std::length_error("annotation text capacity");
case 99:throw std::length_error("annotation record capacity");
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
