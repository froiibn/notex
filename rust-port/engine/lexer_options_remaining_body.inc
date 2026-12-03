auto*const notexOwner=this;
struct Context{decltype(notexOwner)owner;T*base;const char*name,*value;NotexOptionPrepared prepared{};std::exception_ptr failure{};}context{this,base,name,value};
const auto callback=+[](void*opaque,unsigned operation,NotexOptionFrame*frame)noexcept{auto&state=*static_cast<Context*>(opaque);try{switch(operation){
case 0:frame->valid=notex_options_prepare(state.owner,state.name,state.value,&state.prepared);frame->kind=state.prepared.kind;frame->number=state.prepared.number;frame->candidate=reinterpret_cast<const unsigned char*>(state.prepared.value);frame->candidateLength=state.prepared.length;break;
case 1:frame->valid=static_cast<bool>(MemberOf<plcob>(state.prepared));break;
case 2:frame->current=(*state.base).*MemberOf<plcob>(state.prepared);break;
case 3:(*state.base).*MemberOf<plcob>(state.prepared)=static_cast<bool>(frame->number);break;
case 4:frame->valid=static_cast<bool>(MemberOf<plcoi>(state.prepared));break;
case 5:frame->current=(*state.base).*MemberOf<plcoi>(state.prepared);break;
case 6:(*state.base).*MemberOf<plcoi>(state.prepared)=frame->number;break;
case 7:frame->valid=static_cast<bool>(MemberOf<plcos>(state.prepared));break;
case 8:{const auto&field=(*state.base).*MemberOf<plcos>(state.prepared);frame->data=reinterpret_cast<const unsigned char*>(field.data());frame->length=field.size();break;}
case 9:((*state.base).*MemberOf<plcos>(state.prepared)).assign(state.prepared.value,state.prepared.length);break;
}return true;}catch(...){state.failure=std::current_exception();return false;}};
const bool changed=notex_options_runtime_update(&context,callback);if(context.failure)std::rethrow_exception(context.failure);return changed;
