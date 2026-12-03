struct Context{LexerSimple&lexer;const LexerModule*module;std::vector<const char*>descriptions;std::unique_ptr<char,decltype(&notex_lexer_drop_words)>words;std::exception_ptr failure;}context{*this,module,{}, {nullptr,notex_lexer_drop_words},{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t,NotexLexerBaseFrame*,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);try{switch(op){
case 40:*out=c.module->GetNumWordLists();break;
case 41:c.descriptions.push_back(c.module->GetWordListDescription(static_cast<int>(a)));break;
case 42:c.descriptions.push_back(nullptr);break;
case 43:c.words.reset(notex_lexer_join_words(c.descriptions.data()));break;
case 44:c.lexer.wordLists.assign(c.words.get());break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
