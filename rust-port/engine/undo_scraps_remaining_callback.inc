 struct Context{ScrapStack&scraps;const char*text;std::exception_ptr failure;}context{const_cast<ScrapStack&>(*this),notexText};
 const auto callback=+[](void*opaque,unsigned operation,NotexUndoRemainingValue*value)noexcept{auto&state=*static_cast<Context*>(opaque);auto&scraps=state.scraps;auto&v=*value;
  try{switch(operation){case 0:scraps.stack.clear();break;case 1:scraps.current=static_cast<size_t>(v.a);break;case 2:v.a=scraps.current;break;case 3:v.a=scraps.stack.length();break;case 4:scraps.stack.resize(v.a);break;case 5:scraps.stack.append(state.text,static_cast<size_t>(v.a));break;case 6:v.a=reinterpret_cast<ptrdiff_t>(scraps.stack.data());break;}return true;}catch(...){state.failure=std::current_exception();return false;}
 };

