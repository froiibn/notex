auto*const notexOwner=this;
struct Context{decltype(notexOwner)owner;std::exception_ptr failure;}context{this};
const auto callback=+[](void*opaque,unsigned operation,intptr_t*value)noexcept{auto&state=*static_cast<Context*>(opaque);try{switch(operation){
case 0:*value=state.owner->subStyles.LastAllocated();break;
case 1:*value=state.owner->subStyles.FirstAllocated();break;
case 2:*value=state.owner->subStyles.BaseStyle(static_cast<int>(*value));break;
case 3:state.owner->returnBuffer.clear();break;
case 4:state.owner->returnBuffer="inactive ";break;
case 5:state.owner->returnBuffer+=lexicalClasses[*value].tags;break;
case 6:*value=reinterpret_cast<intptr_t>(state.owner->returnBuffer.c_str());break;
case 7:*value=reinterpret_cast<intptr_t>(lexicalClasses[*value].name);break;
case 8:*value=reinterpret_cast<intptr_t>(lexicalClasses[*value].tags);break;
case 9:*value=reinterpret_cast<intptr_t>(lexicalClasses[*value].description);break;
}return true;}catch(...){state.failure=std::current_exception();return false;}};
