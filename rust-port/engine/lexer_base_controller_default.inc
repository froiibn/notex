struct Context{DefaultLexer&lexer;const char*key;std::exception_ptr failure;}context{*this,notexKey,{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t,NotexLexerBaseFrame*,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.lexer;try{switch(op){
case 20:*out=e.osi!=nullptr;break;
case 21:switch(a){case 0:*out=reinterpret_cast<ptrdiff_t>(e.osi->PropertyNames());break;case 1:*out=e.osi->PropertyType(c.key);break;case 2:*out=reinterpret_cast<ptrdiff_t>(e.osi->DescribeProperty(c.key));break;case 3:*out=reinterpret_cast<ptrdiff_t>(e.osi->DescribeWordListSets());break;case 4:*out=reinterpret_cast<ptrdiff_t>(e.osi->PropertyGet(c.key));break;}break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
