struct Context{LexerSimple&lexer;Scintilla::IDocument*document;size_t start;ptrdiff_t length;int style;std::optional<Accessor>accessor;std::exception_ptr failure;}context{*this,document,start,length,style,{}, {}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t,ptrdiff_t,NotexLexerBaseFrame*,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.lexer;try{switch(op){
case 50:*out=e.props.GetInt("fold");break;
case 51:c.accessor.emplace(c.document,&e.props);break;
case 52:e.lexerModule->Lex(c.start,c.length,c.style,e.keyWordLists,*c.accessor);break;
case 53:e.lexerModule->Fold(c.start,c.length,c.style,e.keyWordLists,*c.accessor);break;
case 54:c.accessor->Flush();break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
