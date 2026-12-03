#ifndef NOTEX_LEXER_ACCESS_CONTROLLER_FFI_H
#define NOTEX_LEXER_ACCESS_CONTROLLER_FFI_H
#include <cstddef>
#include <exception>
struct NotexLexerAccessFrame{size_t position,limit,start;unsigned char*buffer;unsigned char*cache;unsigned char*output;size_t capacity;ptrdiff_t*cacheStart;ptrdiff_t*cacheEnd;ptrdiff_t*valid;size_t*segment;int state;};
using NotexLexerAccessCallback=bool(*)(void*,unsigned int,ptrdiff_t,ptrdiff_t,NotexLexerAccessFrame*,ptrdiff_t*)noexcept;
extern "C" void notex_lexer_access_controller(void*,unsigned int,ptrdiff_t,ptrdiff_t,NotexLexerAccessCallback)noexcept;
extern "C" ptrdiff_t notex_lexer_cache_origin()noexcept;
extern "C" size_t notex_lexer_relative_origin()noexcept;
extern "C" ptrdiff_t notex_lexer_initial_width()noexcept;
extern "C" void*notex_lexer_document_owner(void*,int)noexcept;
#endif
