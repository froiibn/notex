#ifndef NOTEX_NATIVE_LEXER_POLICY_FFI_H
#define NOTEX_NATIVE_LEXER_POLICY_FFI_H
#include <cstddef>
#include <cstdint>
#include <exception>
struct NotexKeyword{int slot,style;};struct NotexKeywordResult{int style;unsigned char first;};
using NotexKeywordLookup=bool(*)(const void*,int,const char*)noexcept;
extern "C" bool notex_lexer_adapter_valid_range(size_t,ptrdiff_t,size_t,bool)noexcept;
extern "C" ptrdiff_t notex_lexer_colour_limit(ptrdiff_t,ptrdiff_t)noexcept;
extern "C" NotexKeywordResult notex_lexer_keywords(char*,const NotexKeyword*,size_t,int,bool,bool,const void*,NotexKeywordLookup)noexcept;
extern "C" unsigned int notex_lexer_word_bits(const char*,unsigned int,const void*,NotexKeywordLookup)noexcept;
extern "C" int notex_lexer_word_delta(const char*,int,int,const void*,NotexKeywordLookup)noexcept;
extern "C" int notex_dmis_word_policy(char*,bool*,const int*,const void*,NotexKeywordLookup)noexcept;
struct NotexLexerPolicyFrame{const char*text;size_t length;};
using NotexLexerPolicyCallback=bool(*)(void*,unsigned int,ptrdiff_t,NotexLexerPolicyFrame*,ptrdiff_t*)noexcept;
extern "C" ptrdiff_t notex_cpp_adapter_policy(void*,unsigned int,ptrdiff_t,const char*,NotexLexerPolicyCallback)noexcept;
extern "C" unsigned int notex_cpp_lex_flags(const unsigned int*)noexcept;
struct NotexCppFold{unsigned int flags;const char*start;const char*end;};
extern "C" void notex_cpp_fold_flags(const unsigned int*,const char*,size_t,const char*,size_t,NotexCppFold*)noexcept;
#endif
