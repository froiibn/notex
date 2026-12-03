struct Context{const LexerModule&module;WordList**words;Accessor*accessor;size_t start;ptrdiff_t length;int style;std::exception_ptr failure;}context{*this,notexWords,notexAccessor,notexStart,notexLength,notexStyle,{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t,NotexLexerBaseFrame*f,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&m=c.module;try{switch(op){
case 0:*out=m.fnFactory!=nullptr;break;
case 1:*out=reinterpret_cast<ptrdiff_t>(m.fnFactory());break;
case 2:*out=reinterpret_cast<ptrdiff_t>(new LexerSimple(&m));break;
case 3:*out=m.fnLexer!=nullptr;break;
case 4:m.fnLexer(c.start,c.length,c.style,c.words,*c.accessor);break;
case 5:*out=m.fnFolder!=nullptr;break;
case 6:*out=c.accessor->GetLine(c.start);break;
case 7:*out=c.accessor->LineStart(a);break;
case 8:*out=c.accessor->StyleIndexAt(a);break;
case 9:m.fnFolder(f->range.start,f->range.length,f->range.style,c.words,*c.accessor);break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
