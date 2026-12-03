#ifndef NOTEX_LEXER_BASE_CONTROLLER_FFI_H
#define NOTEX_LEXER_BASE_CONTROLLER_FFI_H
#include <cstddef>
#include <exception>
#include <optional>
struct NotexLexerBaseRange{size_t start;ptrdiff_t length;int style;};struct NotexLexerBaseFrame{NotexLexerBaseRange range;};
using NotexLexerBaseCallback=bool(*)(void*,unsigned int,ptrdiff_t,ptrdiff_t,NotexLexerBaseFrame*,ptrdiff_t*)noexcept;
extern "C" ptrdiff_t notex_lexer_base_controller(void*,unsigned int,ptrdiff_t,ptrdiff_t,ptrdiff_t,NotexLexerBaseCallback)noexcept;
#endif
