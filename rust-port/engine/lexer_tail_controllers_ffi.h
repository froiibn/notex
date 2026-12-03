#ifndef NOTEX_LEXER_TAIL_CONTROLLERS_ABI
#define NOTEX_LEXER_TAIL_CONTROLLERS_ABI
#include <cstddef>
extern "C" unsigned notex_lexer_tail_pack(const unsigned*,size_t) noexcept;
extern "C" bool notex_lexer_tail_truth(int) noexcept;
extern "C" bool notex_lexer_tail_nonzero_length(ptrdiff_t) noexcept;
extern "C" bool notex_lexer_tail_has_previous(ptrdiff_t) noexcept;
extern "C" size_t notex_lexer_tail_end(size_t,ptrdiff_t) noexcept;
extern "C" ptrdiff_t notex_lexer_tail_subtract(ptrdiff_t,ptrdiff_t) noexcept;
extern "C" size_t notex_lexer_tail_registry(size_t,ptrdiff_t,size_t) noexcept;
extern "C" ptrdiff_t notex_lexer_tail_previous(ptrdiff_t,unsigned) noexcept;
extern "C" int notex_lexer_tail_style(int,const int*,size_t,int) noexcept;
extern "C" bool notex_lexer_tail_style_in(int,const int*,size_t) noexcept;
extern "C" bool notex_lexer_tail_position_valid(ptrdiff_t,ptrdiff_t) noexcept;
extern "C" bool notex_lexer_tail_attribute(int) noexcept;
extern "C" bool notex_lexer_tail_at_start(size_t) noexcept;
extern "C" bool notex_lexer_tail_text_present(const char*) noexcept;
extern "C" bool notex_lexer_tail_parse_ok(int) noexcept;
extern "C" bool notex_lexer_tail_pointer(const void*) noexcept;
#endif
