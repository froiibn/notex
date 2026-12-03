extern "C" bool notex_run_threads(void *,size_t,bool(*)(void *,unsigned,size_t)noexcept)noexcept;
template<typename Func>
void RunThreads(size_t threads, Func fun) {
 struct Context {
  Func &fun;
  std::exception_ptr failure;
  std::vector<std::future<void>> futures;
 } context{fun,{},{}};
 const auto call=[](void *opaque,unsigned operation,size_t index)noexcept {
  auto &state=*static_cast<Context *>(opaque);
  try {
   switch(operation){
   case 0:state.fun();break;
   case 1:state.futures.resize(index);break;
   case 2:state.futures[index]=std::async(std::launch::async,state.fun);break;
   case 3:state.futures[index].get();break;
   }
   return true;
  }catch(...){state.failure=std::current_exception();return false;}
 };
 notex_run_threads(&context,threads,call);
 if(context.failure)std::rethrow_exception(context.failure);
}
