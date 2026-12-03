struct Context{LexAccessor&accessor;int indicatorValue;std::exception_ptr failure;}context{const_cast<LexAccessor&>(*this),notexIndicatorValue,{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t b,NotexLexerInlineFrame*f,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.accessor;try{switch(op){
case 0:f->start=e.startPos;f->end=e.endPos;f->valid=e.validLen;f->styleStart=e.startPosStyling;f->buffer=reinterpret_cast<const unsigned char*>(e.buf);f->styles=reinterpret_cast<const unsigned char*>(e.styleBuf);f->encoding=static_cast<int>(e.encodingType);break;
case 1:e.Fill(a);break;
case 2:*out=static_cast<unsigned char>(e.pAccess->StyleAt(a));break;
case 3:e.pAccess->SetStyles(e.validLen,e.styleBuf);break;
case 4:e.startPosStyling=a;e.validLen=0;break;
case 6:e.pAccess->StartStyling(a);break;
case 7:e.startPosStyling=a;break;
case 8:e.pAccess->DecorationSetCurrentIndicator(static_cast<int>(a));break;
case 9:e.pAccess->DecorationFillRange(a,c.indicatorValue,b);break;
case 10:*out=e.pAccess->IsDBCSLeadByte(static_cast<char>(a));break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};

NotexLexerInlineFrame frame{startPos,endPos,validLen,startPosStyling,reinterpret_cast<const unsigned char*>(buf),reinterpret_cast<const unsigned char*>(styleBuf),static_cast<int>(encodingType)};
