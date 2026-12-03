#pragma once
#include <cstddef>
#include <cstdint>
#include <exception>
extern "C" {
int notex_lexer_metadata_mask(int,int) noexcept;
intptr_t notex_lexer_metadata_select(bool,intptr_t,intptr_t) noexcept;
char notex_lexer_metadata_delimiter(const char*,size_t) noexcept;
intptr_t notex_lexer_metadata_cpp(void*,unsigned,int,int,int,bool(*)(void*,unsigned,intptr_t*)noexcept)noexcept;
}
