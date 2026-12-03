#ifndef NOTEX_LEXER_GETTER_RESIDUAL_ABI
#define NOTEX_LEXER_GETTER_RESIDUAL_ABI
#include <cstddef>
extern "C" int notex_lexer_getter_range_next(size_t*,size_t,ptrdiff_t,ptrdiff_t) noexcept;
extern "C" int notex_lexer_getter_comment_next(size_t*,ptrdiff_t,int,unsigned) noexcept;
extern "C" unsigned notex_lexer_getter_property(const char*,const unsigned char*,size_t) noexcept;
extern "C" unsigned notex_lexer_getter_value(unsigned,bool,bool) noexcept;
extern "C" int notex_lexer_getter_mask(int,int) noexcept;
extern "C" int notex_lexer_getter_substyle(int,int,int) noexcept;
using NotexLexerGetterRead=int(*)(const void*,size_t) noexcept;
extern "C" int notex_lexer_getter_named(const void*,size_t,NotexLexerGetterRead) noexcept;
extern "C" size_t notex_lexer_getter_class(const void*,size_t,int,NotexLexerGetterRead) noexcept;
#endif
