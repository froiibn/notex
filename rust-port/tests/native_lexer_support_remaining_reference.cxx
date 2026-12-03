#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <vector>
#include "CharacterCategory.h"
#undef CHARACTERCATEGORY_H
#define Lexilla NotexOriginalLexilla
#include "../../lexilla/lexlib/CharacterCategory.h"
#undef Lexilla
extern "C" int notex_compare_lexer_support_remaining_reference(){
 Lexilla::CharacterCategoryMap port;NotexOriginalLexilla::CharacterCategoryMap original;size_t cases=0;
 for(int count:{INT32_MIN,-1000,-1,0,1,255,256,257,1024,65535,1114112,1114113,INT32_MAX}){
 port.Optimize(count);original.Optimize(count);if(port.Size()!=original.Size())return 1;
 for(int ch=-1024;ch<0x110400;++ch){if(static_cast<int>(port.CategoryFor(ch))!=static_cast<int>(original.CategoryFor(ch))){std::printf("category mismatch count%d ch%d\n",count,ch);return 2;}++cases;}
 for(int ch:{INT32_MIN,INT32_MAX}){if(port.CategoryFor(ch)!=static_cast<int>(original.CategoryFor(ch)))return 3;}
 }
 std::printf("Lexilla category original-table/cache boundaries passed: %zu\n",cases);return 0;
}
#ifdef NOTEX_LEXER_SUPPORT_STANDALONE
extern "C" bool notex_compare_lexer_options_reference();
int main(){if(!notex_compare_lexer_options_reference())return 4;return notex_compare_lexer_support_remaining_reference();}
#endif
