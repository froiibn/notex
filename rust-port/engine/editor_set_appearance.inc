bool SetAppearance(T &variable,T value){
 struct Context{Editor *editor;T &variable;T &value;std::exception_ptr failure;}context{this,variable,value,{}};
 const auto call=[](void *opaque,unsigned operation,bool *result)noexcept{
  auto &state=*static_cast<Context *>(opaque);
  try{
   switch(operation){
   // Preserve the generic C++ ==/! operator contract, including proxy results.
   case 0:*result=!(state.variable==state.value);break;
   case 1:state.variable=state.value;break;
   case 2:state.editor->InvalidateStyleRedraw();break;
   }
   return true;
  }catch(...){state.failure=std::current_exception();return false;}
 };
 const bool changed=notex_editor_set_appearance(&context,call);
 if(context.failure)std::rethrow_exception(context.failure);
 return changed;
}
