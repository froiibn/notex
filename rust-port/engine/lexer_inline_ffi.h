#ifndef NOTEX_LEXER_INLINE_FFI_H
#define NOTEX_LEXER_INLINE_FFI_H
#include <cstddef>
#include <cstdint>
#include <exception>
#include <type_traits>
struct NotexLexerInlineFrame{ptrdiff_t start,end,valid,styleStart;const unsigned char*buffer;const unsigned char*styles;int encoding;};
using NotexLexerInlineCallback=bool(*)(void*,unsigned int,ptrdiff_t,ptrdiff_t,NotexLexerInlineFrame*,ptrdiff_t*)noexcept;
extern "C" ptrdiff_t notex_lexer_inline(void*,unsigned int,ptrdiff_t,ptrdiff_t,ptrdiff_t,ptrdiff_t,NotexLexerInlineCallback,const NotexLexerInlineFrame*)noexcept;
extern "C" ptrdiff_t notex_lexer_inline_offset(size_t,ptrdiff_t)noexcept;
extern "C" ptrdiff_t notex_lexer_inline_difference(size_t,size_t)noexcept;
extern "C" bool notex_lexer_inline_context(unsigned int,size_t,size_t,int,int)noexcept;
extern "C" int notex_lexer_inline_fold(unsigned int,int,int)noexcept;
extern "C" bool notex_character_predicate(unsigned int,int,int)noexcept;
extern "C" long long notex_character_case_signed(long long,bool)noexcept;
extern "C" unsigned long long notex_character_case_unsigned(unsigned long long,bool)noexcept;
extern "C" bool notex_character_starts_with(const char*,size_t,char)noexcept;
#endif
