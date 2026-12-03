struct Context{LexerCPP&owner;const char*key;const char*value;std::exception_ptr failure;}context{*this,notexKey,notexValue,{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,NotexLexerPolicyFrame*f,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.owner;try{switch(op){
case 0:*out=e.wordLists[a].Set(c.value);break;
case 1:notex_cpp_clear_macros(e.lexer);break;
case 2:*out=e.wordLists[a].Length();break;
case 3:f->text=e.wordLists[4].WordAt(static_cast<int>(a));break;
case 4:notex_cpp_add_macro(e.lexer,f->text,f->length);break;
case 5:*out=e.osCPP.PropertySet(&e.options,c.key,c.value);break;
case 6:e.hasIdentifierOptions=true;break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
