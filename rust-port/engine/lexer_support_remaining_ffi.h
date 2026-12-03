#pragma once
#include <cstddef>
#include <cstdint>
#include <exception>
extern "C"{
struct NotexOptionFrame{int kind,number;bool valid;int current;const unsigned char*data;size_t length;const unsigned char*candidate;size_t candidateLength;};
bool notex_options_runtime_update(void*,bool(*)(void*,unsigned,NotexOptionFrame*)noexcept)noexcept;
void notex_options_member_copy(void*,const void*,size_t,size_t)noexcept;
size_t notex_lexilla_category_size(int)noexcept;
unsigned char notex_lexilla_category_lookup(const unsigned char*,size_t,int)noexcept;
}
