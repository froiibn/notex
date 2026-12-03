struct Context{LexAccessor&accessor;char*output;size_t capacity;std::exception_ptr failure;}context{const_cast<LexAccessor&>(*this),notexOutput,notexCapacity,{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t b,NotexLexerAccessFrame*f,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.accessor;try{switch(op){
case 0:f->limit=static_cast<size_t>(e.lenDoc);f->buffer=reinterpret_cast<unsigned char*>(e.styleBuf);f->cache=reinterpret_cast<unsigned char*>(e.buf);f->output=reinterpret_cast<unsigned char*>(c.output);f->capacity=c.capacity;f->cacheStart=&e.startPos;f->cacheEnd=&e.endPos;f->valid=&e.validLen;f->segment=&e.startSeg;break;
case 1:e.Flush();break;
case 2:e.pAccess->SetStyleFor(static_cast<size_t>(a),static_cast<unsigned char>(b));break;
case 3:e.pAccess->GetCharRange(c.output,a,b);break;
case 4:*out=e.pAccess->GetLevel(a);break;
case 5:e.pAccess->SetLevel(a,static_cast<int>(b));break;
case 6:e.pAccess->GetCharRange(e.buf,a,b);break;
case 7:e.GetRange(static_cast<size_t>(a),static_cast<size_t>(b),c.output,c.capacity);break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
