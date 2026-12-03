$LOCALS
std::exception_ptr error;
auto native=[&](unsigned int operation,intptr_t argument)->intptr_t{
 switch(operation){$OPERATIONS}return 0;
};
struct Context{decltype(native)&callback;std::exception_ptr&error;}context{native,error};
const auto invoke=+[](void*opaque,unsigned int operation,intptr_t argument,intptr_t*value)noexcept{
 auto&context=*static_cast<Context*>(opaque);try{*value=context.callback(operation,argument);return true;}catch(...){context.error=std::current_exception();return false;}
};
const auto result=notex_windows_render_basic(&context,invoke,$KIND);
if(error)std::rethrow_exception(error);
$RESULT
