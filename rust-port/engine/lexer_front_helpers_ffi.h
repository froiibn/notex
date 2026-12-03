#pragma once
#include <cstddef>
extern "C" bool notex_lexer_front_comment(void*,unsigned,ptrdiff_t,ptrdiff_t,bool(*)(void*,unsigned,ptrdiff_t,ptrdiff_t*)noexcept)noexcept;
extern "C" bool notex_lexer_front_metapost(const void*,int,int,const char*,bool(*)(const void*,int,const char*)noexcept)noexcept;
extern "C" bool notex_lexer_front_property_one(int)noexcept;
