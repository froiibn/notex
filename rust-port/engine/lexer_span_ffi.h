#ifndef NOTEX_LEXER_SPAN_FFI_H
#define NOTEX_LEXER_SPAN_FFI_H
#include "notex_native_lexer_policy_ffi.h"
struct NotexLexerSpanFrame{unsigned char*text;unsigned char*styles;ptrdiff_t*width;ptrdiff_t length;size_t segment;int encoding;};
using NotexLexerSpanCallback=bool(*)(void*,unsigned int,ptrdiff_t,ptrdiff_t,NotexLexerSpanFrame*,ptrdiff_t*)noexcept;
extern "C" ptrdiff_t notex_lexer_span(void*,unsigned int,size_t,size_t,size_t,int,NotexLexerSpanCallback)noexcept;
extern "C" int notex_lexer_span_keyword(const char*,int,int,int,const void*,NotexKeywordLookup)noexcept;
struct NotexLexerSpanClamp{bool valid;size_t count;};
extern "C" void notex_lexer_span_clamp(size_t,ptrdiff_t,size_t,NotexLexerSpanClamp*)noexcept;
#endif
