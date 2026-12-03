struct Context{StyleContext&cursor;std::string*text;std::exception_ptr failure;}context{const_cast<StyleContext&>(*this),notexText,{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t b,NotexLexerAccessFrame*f,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.cursor;try{switch(op){
case 0:f->position=e.currentPos;f->limit=e.lengthDocument;f->start=e.styler.GetStartSegment();f->state=e.state;break;
case 20:e.styler.StartAt(static_cast<size_t>(a));break;
case 21:e.styler.StartSegment(static_cast<size_t>(a));break;
case 22:*out=e.GetRelativeCharacter(a);break;
case 23:e.chPrev=static_cast<int>(a);break;
case 24:e.GetNextChar();break;
case 25:e.ch=e.chNext;e.width=e.widthNext;break;
case 26:e.styler.ColourTo(static_cast<size_t>(a),static_cast<int>(b));break;
case 27:e.styler.Flush();break;
case 28:e.state=static_cast<int>(a);break;
case 29:e.Forward();break;
case 30:e.SetState(static_cast<int>(a));break;
case 31:c.text->resize(static_cast<size_t>(a));break;
case 32:e.styler.GetRangeLowered(static_cast<size_t>(a),e.currentPos,c.text->data(),c.text->size()+1);break;
case 33:e.styler.GetRange(static_cast<size_t>(a),e.currentPos,c.text->data(),c.text->size()+1);break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
