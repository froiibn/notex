struct Context{LexerBase&lexer;const char*key;const char*value;std::exception_ptr failure;}context{*this,notexKey,notexValue,{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t,NotexLexerBaseFrame*,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.lexer;try{switch(op){
case 10:*out=e.numWordLists;break;
case 11:e.keyWordLists[a]=new WordList;break;
case 12:delete e.keyWordLists[a];break;
case 13:*out=e.props.Set(c.key,c.value);break;
case 14:*out=e.keyWordLists[a]->Set(c.value);break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
