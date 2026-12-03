struct Context{Lexilla::LexAccessor&accessor;unsigned char*text;unsigned char*styles;ptrdiff_t*width;void*cursor;void(*change)(void*,int)noexcept;std::exception_ptr failure;}operation{*notexStyler,notexText,notexStyles,notexWidth,notexContext,notexChange,{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t b,NotexLexerSpanFrame*f,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.accessor;try{switch(op){
case 0:f->text=c.text;f->styles=c.styles;f->width=c.width;f->length=e.Length();f->segment=e.GetStartSegment();f->encoding=static_cast<int>(e.Encoding());break;
case 1:e.MultiByteAccess()->GetCharRange(reinterpret_cast<char*>(c.text),a,b);break;
case 2:*out=e.StyleIndexAt(a);break;
case 3:e.ColourTo(static_cast<size_t>(a),static_cast<int>(b));break;
case 4:e.Flush();break;
case 5:*out=e.StyleAt(a);break;
case 6:*out=e.MultiByteAccess()->GetCharacterAndWidth(a,c.width);break;
case 7:*out=static_cast<unsigned char>(e.SafeGetCharAt(a,0));break;
case 8:e.StartAt(static_cast<size_t>(a));break;
case 9:e.StartSegment(static_cast<size_t>(a));break;
case 10:c.change(c.cursor,static_cast<int>(a));break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
