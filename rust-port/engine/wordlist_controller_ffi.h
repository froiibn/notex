#ifndef NOTEX_WORDLIST_CONTROLLER_FFI_H
#define NOTEX_WORDLIST_CONTROLLER_FFI_H
#include <cstddef>
extern "C" void notex_wordlist_adapter_clear(char***,char**,size_t*)noexcept;
extern "C" bool notex_wordlist_adapter_set(char***,char**,size_t*,int*,bool,const char*,bool)noexcept;
extern "C" int notex_wordlist_adapter_initial()noexcept;
extern "C" bool notex_wordlist_adapter_any(size_t)noexcept;
extern "C" bool notex_wordlist_adapter_different(const void*,const void*)noexcept;
#endif
