auto*const notexOwner=const_cast<SubStyles*>(this);
struct Context{decltype(notexOwner)owner;const char*identifiers;bool lower;std::exception_ptr failure;}context{notexOwner,notexIdentifiers,notexLower};
const auto callback=+[](void*opaque,unsigned operation,NotexSubstyleControlFrame*frame)noexcept{auto&state=*static_cast<Context*>(opaque);try{switch(operation){
case 0:frame->block=state.owner->BlockFromBaseStyle(frame->value);break;
case 1:frame->block=state.owner->BlockFromStyle(frame->value);break;
case 2:state.owner->classifiers[frame->block].Allocate(frame->value,frame->extra);break;
case 3:frame->value=state.owner->classifiers[frame->block].Start();break;
case 4:frame->value=state.owner->classifiers[frame->block].Length();break;
case 5:frame->value=state.owner->classifiers[frame->block].Base();break;
case 6:state.owner->classifiers[frame->block].SetIdentifiers(frame->value,state.identifiers,state.lower);break;
}return true;}catch(...){state.failure=std::current_exception();return false;}};
