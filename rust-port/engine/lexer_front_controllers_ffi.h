#pragma once
#include <cstddef>
#include <string_view>
extern "C" bool notex_lexer_front_equal(int,int) noexcept;
extern "C" bool notex_lexer_front_both(bool,bool) noexcept;
extern "C" int notex_lexer_front_choose(bool,int,int) noexcept;
extern "C" int notex_lexer_front_first(const char*,size_t,int) noexcept;
extern "C" unsigned notex_lexer_front_d_flags(const unsigned*,int) noexcept;
extern "C" unsigned notex_lexer_front_html_flags(const unsigned*) noexcept;
extern "C" unsigned notex_lexer_front_baan_item(bool,bool) noexcept;
extern "C" unsigned notex_lexer_front_baan(const void*,void*,unsigned(*)(const void*,unsigned,void*)noexcept) noexcept;
extern "C" size_t notex_lexer_front_view_index(size_t) noexcept;
inline std::string_view notex_lexer_front_view(std::string_view value,std::string_view fallback)noexcept{const std::string_view values[]={value,fallback};return values[notex_lexer_front_view_index(value.size())];}

extern "C" int notex_lexer_front_mask(int,int)noexcept;
