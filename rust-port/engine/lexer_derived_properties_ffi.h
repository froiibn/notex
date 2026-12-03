#ifndef NOTEX_DERIVED_LEXER_PROPERTIES_FFI
#define NOTEX_DERIVED_LEXER_PROPERTIES_FFI
#include <cstddef>
#include <cstdint>
struct NotexDerivedLexerSlot{int key;unsigned lower;};
using NotexDerivedLexerCall=bool(*)(void*,unsigned,intptr_t*)noexcept;
extern "C" intptr_t notex_derived_lexer_words(void*,unsigned,int,const NotexDerivedLexerSlot*,size_t,const char*,NotexDerivedLexerCall)noexcept;
extern "C" intptr_t notex_derived_lexer_property(void*,unsigned,const char*,const char*,NotexDerivedLexerCall)noexcept;
#endif
