struct NotexScaledRequest{uint8_t*data;size_t length,capacity,width,maxValue,index,value,result;};
using NotexScaledCall=bool(*)(void*,int,NotexScaledRequest*)noexcept;
extern "C" bool notex_scaled_vector_control(int,void*,NotexScaledCall,NotexScaledRequest*)noexcept;
extern "C" bool notex_scaled_vector_truncate_valid(size_t,size_t)noexcept;
#define NOTEX_SCALED_CONTEXT \
 struct Context{ScaledVector&v;std::exception_ptr failure;};Context c{*this,{}}; \
 const auto call=[](void*opaque,int op,NotexScaledRequest*r)noexcept{auto&c=*static_cast<Context*>(opaque);return GuardEngineCallback(c.failure,false,[&]{switch(op){ \
 case 0:r->data=c.v.bytes.data();r->length=c.v.bytes.size();r->capacity=c.v.bytes.max_size();r->width=c.v.element.size;r->maxValue=c.v.element.maxValue;break; \
 case 1:c.v.bytes.resize(r->result);break; \
 case 2:c.v.element={r->width,r->maxValue};break; \
 case 3:c.v.bytes.clear();break; \
 case 4:throw std::length_error("scaled vector capacity"); \
 default:return false;}return true;});};
#define NOTEX_SCALED_CONST_CONTEXT \
 struct Context{const ScaledVector&v;};Context c{*this}; \
 const auto call=[](void*opaque,int op,NotexScaledRequest*r)noexcept{auto&c=*static_cast<Context*>(opaque);switch(op){ \
 case 0:r->data=const_cast<uint8_t*>(c.v.bytes.data());r->length=c.v.bytes.size();r->capacity=c.v.bytes.max_size();r->width=c.v.element.size;r->maxValue=c.v.element.maxValue;return true; \
 default:return false;}};
size_t ScaledVector::Size()const noexcept{NOTEX_SCALED_CONST_CONTEXT NotexScaledRequest r{};notex_scaled_vector_control(0,&c,call,&r);return r.result;}
size_t ScaledVector::ValueAt(size_t index)const noexcept{NOTEX_SCALED_CONST_CONTEXT NotexScaledRequest r{};r.index=index;notex_scaled_vector_control(1,&c,call,&r);return r.result;}
intptr_t ScaledVector::SignedValueAt(size_t index)const noexcept{return static_cast<intptr_t>(ValueAt(index));}
void ScaledVector::SetValueAt(size_t index,size_t value){NOTEX_SCALED_CONTEXT NotexScaledRequest r{};r.index=index;r.value=value;notex_scaled_vector_control(2,&c,call,&r);if(c.failure)std::rethrow_exception(c.failure);}
void ScaledVector::ClearValueAt(size_t index)noexcept{NOTEX_SCALED_CONTEXT NotexScaledRequest r{};r.index=index;notex_scaled_vector_control(3,&c,call,&r);}
void ScaledVector::Clear()noexcept{NOTEX_SCALED_CONTEXT NotexScaledRequest r{};notex_scaled_vector_control(4,&c,call,&r);}
void ScaledVector::Truncate(size_t length)noexcept{assert(notex_scaled_vector_truncate_valid(length,Size()));NOTEX_SCALED_CONTEXT NotexScaledRequest r{};r.index=length;notex_scaled_vector_control(5,&c,call,&r);if(c.failure)std::rethrow_exception(c.failure);}
void ScaledVector::ReSize(size_t length){NOTEX_SCALED_CONTEXT NotexScaledRequest r{};r.index=length;notex_scaled_vector_control(6,&c,call,&r);if(c.failure)std::rethrow_exception(c.failure);}
void ScaledVector::PushBack(){NOTEX_SCALED_CONTEXT NotexScaledRequest r{};notex_scaled_vector_control(7,&c,call,&r);if(c.failure)std::rethrow_exception(c.failure);}
size_t ScaledVector::SizeInBytes()const noexcept{NOTEX_SCALED_CONST_CONTEXT NotexScaledRequest r{};notex_scaled_vector_control(8,&c,call,&r);return r.result;}
#undef NOTEX_SCALED_CONTEXT
#undef NOTEX_SCALED_CONST_CONTEXT
